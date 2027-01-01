# Architecture

How the Proton Drive Linux client is built: the crates, the local tree behind the mount, the read
and write paths, the queue that sends changes to Drive, the sync engine for synced folders, the
control protocol, the threads, and what the client writes to disk in plaintext. It is written for
contributors and for anyone auditing the client. User documentation starts at
[docs/README.md](README.md).

Numbers quoted here (thread counts, timeouts, limits) are constants in the source. When they
disagree, the source is right.

- [1. Crates and processes](#1-crates-and-processes)
- [2. The local tree](#2-the-local-tree)
- [3. Read path](#3-read-path)
- [4. Write path](#4-write-path)
- [5. The queue and the drain](#5-the-queue-and-the-drain)
- [6. Remote changes](#6-remote-changes)
- [7. Synced folders](#7-synced-folders)
- [8. Control protocol](#8-control-protocol)
- [9. Threads](#9-threads)
- [10. Threat model: what this client writes to disk in plaintext](#10-threat-model-what-this-client-writes-to-disk-in-plaintext)
- [11. Sign-in and CAPTCHA](#11-sign-in-and-captcha)
- [12. Feature notes](#12-feature-notes)
- [13. Where it is going](#13-where-it-is-going)

---

## 1. Crates and processes

```mermaid
graph TD
    CLI["pdfs-cli: pdfs, pdfs daemon"]
    GUI["pdfs-gui: pdfs-app, pdfs-tray, pdfs-prompt"]
    DAEMON["pdfs-daemon: run loop"]
    FUSE["pdfs-fuse: mounts, photos, control server"]
    VFS["pdfs-vfs: mounted files"]
    SYNC["pdfs-sync: synced folders"]
    SCHED["pdfs-sched: admission"]
    DRIVE["pdfs-drive: DriveApi, FakeDrive"]
    STORE["pdfs-store: database, content cache"]
    CORE["pdfs-core: config, control protocol, sign-in"]
    SHARED["proton-gallery-*, proton-media-rs: shared with the other apps"]
    SDK["proton-drive-rs, proton-sdk: Drive API and cryptography"]

    CLI --> DAEMON --> FUSE
    GUI --> CORE
    FUSE --> VFS & SYNC & SHARED
    SYNC --> SCHED
    VFS --> DRIVE & STORE
    SYNC --> DRIVE & STORE
    STORE --> CORE
    DRIVE --> CORE
    SHARED --> SDK
    CORE --> SDK
    CLI -.->|control socket| FUSE
    GUI -.->|control socket| FUSE
```

An arrow means "depends on". Where a crate also depends on one further down, the arrow is left out.
`pdfs-acceptance`, which runs the client against a real account, is not shown.

| Crate | Holds |
|---|---|
| [`pdfs-core`](../crates/pdfs-core) | Authentication and keyring (`auth`), configuration and directories (`config`), the control protocol (`control`), search scoring, ignore rules, Google Takeout parsing, the machine profile, the transfer registry (`transfers`) and the shutdown signal (`shutdown`) |
| [`pdfs-store`](../crates/pdfs-store) | The SQLite schema and queries (`db/`), the content cache (`cache`) |
| [`pdfs-drive`](../crates/pdfs-drive) | The `DriveApi` seam over the SDK, the call counter (`counted`), and `FakeDrive` for the simulations |
| [`pdfs-sync`](../crates/pdfs-sync) | The mirror engine: its passes (`mirror`), split into the walks (`mirror::walk`), applying a plan (`mirror::apply`) and the push pass (`mirror::push`), its engine thread (`mirror::engine`), its reads and writes of the local disk in one module (`mirror::local`), and the parts with no I/O: planner, what each walk proves about a path (`evidence`), pass model and pass trace. It owns its state (`SyncParts`), reads and writes its tables only through `SyncStore`, and reaches the daemon only through `SyncHost` |
| [`pdfs-sched`](../crates/pdfs-sched) | The admission port: a service describes each step of background work it is about to run (`Step`: its class and its root) and waits for a `Permit` from an `Admission`. `Bounded` admits a fixed number at once. The mirror engine admits every upload, download and folder creation of a pass through it |
| [`pdfs-vfs`](../crates/pdfs-vfs) | The mounted-files service, with no kernel adapter: the tree (`tree`: nodes, stable inodes, per-mount roots), the reserved inodes (`ids`), the open files (`open`: write handles and their authored ranges, released writes waiting for upload, directory handles, `fallocate` rules), the open-file service (`files`: open, write, resize, fsync and close, behind the `FilesHost` port), the namespace service (`namespace`: create, mkdir, unlink, rmdir and rename behind the `NamespaceHost` port, and the settling of a cut-off replacing rename), the Drive trash (`trash`), a file's versions (`revisions`), sharing (`sharing`) and search (`search`), a headless adapter that serves both by path (`headless`) and the scenarios every adapter has to pass (`conformance`), and what the mount accepted but has not sent yet (`writes`: queued revisions, nodes removed here, echoes of our own changes). Errors are typed; the FUSE adapter maps them to errno |
| [`pdfs-fuse`](../crates/pdfs-fuse) | The daemon: FUSE handlers (`filesystem`), finding nodes (`resolve`), folder listings and file sizes (`listing`, `sizes`), reads (`reads`), queueing and the drain (`enqueue`, `queue`, `drain`, `upload`), calls sent straight to Drive (`remote`), requests by path (`requests`), startup recovery (`recovery`), pins, search, trash, the shared tree (`shared`), the link state (`link`), remote events (`background`), the daemon's side of the sync engine (`sync`, which implements `SyncHost`), moves between locations (`relocate`), control handlers (`control`), push events (`events`), photos, sharing, devices, the supervisor, and the simulation tests (`sim/`) |
| [`pdfs-daemon`](../crates/pdfs-daemon) | The daemon's composition root: waits for a session, opens the database and the content cache, resumes the session and mounts, then remounts or retries with a backoff and records each failure |
| [`pdfs-cli`](../crates/pdfs-cli) | The `pdfs` binary. `pdfs daemon` runs `pdfs_daemon::run` in-process; every other command is a control-socket client |
| [`pdfs-gui`](../crates/pdfs-gui) | `pdfs-app`, `pdfs-tray` and `pdfs-prompt`. Pages in `src/app/pages/`, widgets in `src/app/widgets/`, CSS and icons in `resources/` |

The daemon runs as the systemd user unit `proton-drive.service`. Only the daemon holds the
database, the caches and the API client. Every other program is a client of its control socket
(§8) and never opens the database or calls Drive itself.

---

## 2. The local tree

### Nodes and local ids

Every node the daemon knows is a row in the `nodes` table of `cache.db`. Each row has a **local
id** (`lid`), given when the row is made and never changed. Rows link to their parent by
`parent_lid`, so a folder's children, its subtree and its ancestors are found by local id.

- **Inode = local id.** A node's inode is `lid + 1` (`lid_ino` in `state.rs`). It is the same in
  every mount and after a restart, so the kernel's cached entries never point at an inode the
  daemon has forgotten.
- **Nodes made here.** A node created on this machine has no Drive uid until its create lands. It
  goes by the stand-in `local~<lid>` (`db::local_uid`), a function of its row. When the create
  lands, the row gets the real uid in the same transaction.
- **One tree for every mount.** The daemon holds one in-memory `State`, a cache of the `nodes`
  table. `~/ProtonDrive` and each online-only synced folder are FUSE sessions rooted at different
  nodes of that tree; each session calls its own root inode 1 and translates at the kernel
  boundary.
- **Finding a child by name.** `State::child` answers a lookup. A folder with 64 children or more
  gets an index from the hash of the name to its inodes on the first lookup (`tree/kids.rs`). The
  tree notes each inode whose node changed, and the index catches up from those notes before the
  next lookup, so no code that changes a node has to think of it. Debug builds use the index for
  every folder and compare each answer with a search through all children.

### Listings on demand

A folder is listed from Drive the first time it is opened. `ensure_children` checks the folder's
`listed` flag. If it is set, the children come from the database. If not, the daemon enumerates
the folder from Drive, writes the children to the database, sets the flag, and interns them.

### Access

Every entry carries an `Access` (`Owner`, `Editor`, `Viewer` or `Unknown`). It is inherited from
the parent when the entry is interned. A share root takes its access from the persisted
`share_access` table, which also keeps the classification right offline. Two rules cover what
inheritance cannot:

- **Not under a share, no role: `Owner`.** My files and device folders are the user's own.
- **Under a share, no usable role: `Viewer`.** An unknown permission mask is never guessed upward.

A node whose parent is not resident resolves as `Db::effective_node_access` does: a recorded share
above it wins; otherwise it is writable on the mount's own volume and read-only on a foreign one
(`docs/BUGS.md` B79).

Writes are refused in three layers:

1. **Mode bits.** A non-writable entry reports `0o555` or `0o444`, and every mount sets
   `DefaultPermissions`, so the kernel refuses writes from any non-root process.
2. **Handler checks.** `create`, `mkdir`, `unlink`, `rmdir`, `rename` (both parents), and opens
   for writing, `write`, `setattr` and `fallocate` answer `EACCES`. This covers root and stale
   attribute caches.
3. **Queue guard.** `Core::require_uid_writable` admits a change only when the database and the
   live tree both agree the node is writable. Nothing reaches the queue otherwise, so a refused
   write cannot become an op that fails forever (`docs/BUGS.md` B34).

`EACCES`, not `EROFS`: a read-only subtree inside a read-write mount is not a read-only
filesystem, and `EROFS` misleads `cp`, `rsync` and `git`.

### Locations

The `mount` table has one row per local place the daemon occupies: My files and each synced
folder, in either mode. It serves `pdfs locations` and the app. A mirrored folder is an ordinary
directory with no FUSE session, which is why the table speaks of locations, not mounts. The My
files mountpoint stays in `config.json`; its row is written at start as a copy of it.

---

## 3. Read path

`Core::read_range` serves a read from the revision's content blocks. It looks in three places
before the network:

1. **Whole-file blob.** A file kept available offline is downloaded completely into the content
   cache and read from there. The 32 copies read last stay open (`MAX_OPEN_COPIES`), so a read
   checks a copy's file only once. A copy that is replaced or evicted is closed at once, which
   gives its disk space back. Windows opens the copy for each read, as an open file there cannot
   be replaced.
2. **Stream ring.** An in-memory ring of recently decrypted blocks (`RING_BYTES`, 128 MiB). The
   kernel reads in pieces far smaller than a block.
3. **Block cache.** Blocks on disk under `content/blocks/`. They count against `cache_budget` and
   are evicted least recently used first.

On a miss, only the blocks that overlap the request are fetched, through a `RevisionReader` kept
open per revision (`MAX_OPEN_READERS = 64`). A fetch that cannot finish within
`READ_FETCH_TIMEOUT` (120 s) fails the read with `EIO`.

- **Block geometry.** The first read of a file plans on uniform 4 MiB blocks (`BLOCK_SIZE`). Once
  a reader is open, the real block sizes are stored (`store_block_geometry`) and later reads plan
  on them. Proton does not guarantee 4 MiB blocks (`docs/BUGS.md` B85, B87).
- **Read-ahead.** A sequential reader gets 2 to 8 blocks of prefetch (`PREFETCH_MIN`,
  `PREFETCH_MAX`). Prefetch takes a permit from a budget of 8 (`PREFETCH_BUDGET`) and gives up
  instead of waiting, so it never delays a read someone asked for.
- **Large videos.** An unpinned video of 256 MiB or more (`STREAM_BYPASS_MIN`) streams without
  storing its blocks, so watching a film does not evict the rest of the cache.

A file open for writing is read from its handle: written bytes from the scratch file, the rest
from its base.

---

## 4. Write path

Since 3.0.0 the mount is **local-first**. A syscall changes the local tree and the queue, and
returns. It does not wait for Drive, except to read content that is not cached. Being offline
only means more work is queued.

### Namespace changes

`mkdir`, `create`, `rename`, `unlink` and `rmdir` through the mount:

| Call | What happens locally | Queued op |
|---|---|---|
| `mkdir`, `create` | A new row under `local~<lid>` (`queue_local_node`) | `mkdir` or `create` |
| `rename` | The node moves in the tree at once (`queue_rename`) | `rename`, holding the end state and the node's original parent and name |
| `unlink`, `rmdir` | The node leaves the tree; ops queued for it are dropped (`queue_trash`) | `trash`, or nothing for a node Drive never saw |

A rename or move asked for over the control socket (`pdfs rename`, `pdfs move`, the app) is queued
the same way, so it cannot overtake a change the node already has queued (`docs/BUGS.md` B149).

### Content

1. **Open for writing.** A `WriteHandle` with a scratch file under `content/scratch/`. An interval
   set records which bytes were written; reads of the rest go to the base.
2. **Release** (`close(2)` of the last handle). Gaps the program did not write are filled from the
   base, from the cache when it has them. The scratch file and its metadata are published into
   `content/staging/` (fsync, atomic rename, directory fsync), and a `revision` op is queued in
   the same transaction that supersedes an older one. A new file's bytes ride on its `create` op
   instead.
3. **Debounce.** A `revision` op waits `DRAIN_REVISION_DEBOUNCE` (2 s) before it is sent, so a
   quick follow-up write replaces it in the queue. Once a file has been uploaded, the wait widens
   toward how long that upload took, up to `DRAIN_REVISION_DEBOUNCE_MAX` (60 s)
   (`Core::revision_debounce`).
4. **Cancel.** Before the queue is touched, `Core::cancel_upload` stops an upload already reading
   the blob that is being replaced.

`fsync` means "durable locally". Writes that were fsynced but not yet released when the daemon
died are found at the next start (`recover_fsynced_writes`), kept in `content/recovery/`, and
queued.

### Transient names

A file under a scratch name, such as a browser's `.crdownload` or `.part`, or an editor's `.swp`,
is created locally and its op is **parked** (`PARK_UNTIL`). The rename to the finished name
releases it, so only the finished file reaches Drive (`docs/BUGS.md` B70). A park still standing
after an hour (`PARK_EXPIRY_MS`) is released anyway: bytes the user can see are bytes the user
expects on Drive.

---

## 5. The queue and the drain

### Ops

The queue is the `pending_op` table. An op is a change accepted locally that Drive has not seen
yet.

| Kind | Does | Carries |
|---|---|---|
| `create` | Makes a file | Parent and name; the staged bytes |
| `mkdir` | Makes a folder | Parent and name |
| `revision` | Uploads new content | The staged blob and the revision it was based on |
| `rename` | Moves and renames | The end state (parent, name), and the original parent and name |
| `trash` | Trashes a node | Its name |

Each op names its node and parent by local id (`lid`, `parent_lid`) as well as by uid.
`revision`, `rename` and `trash` describe an end state, so a newer one replaces an older one for
the same node (`op_supersedes`). `create` and `mkdir` are never replaced.

### Two invariants

From `drain.rs`:

1. **A staged blob is the only copy of the user's bytes.** It is deleted only after its op has
   provably landed, never on a path that may be retried.
2. **A failure never stops the queue.** A failed op gets a later `next_attempt_at` (exponential
   backoff), so one stuck file cannot hold up the others.

### The drain

`DRAIN_WORKERS = 16` threads share the queue. A worker takes work with
`Db::claim_next_due_op`, which selects and marks an op in one transaction. It skips an op when:

- it is not due yet (debounce, backoff, or parked);
- another worker holds an op for the same node, so each node's ops land in the order they were
  made;
- its parent is still a `local~` stand-in, so a child's create waits for its folder's create.

A worker that lands an op wakes the idle ones, because the landing may make other ops claimable.
Claims are process-local: the database is single-writer (a `flock`), so a claim found at start
belongs to a crashed run and `Db::clear_op_claims` drops it.

A landing create records the real uid on the node's row. Ops inside a landed folder need no
rewrite: they find the parent's uid through `parent_lid`.

### Conflicts

A `revision` op stores the revision it was based on. If Drive's current revision differs and is
not one this daemon sealed itself (`own_sealed_rev` table) or sent without hearing that it landed
(`sent_upload`, the SHA-1 noted before each upload), the queued bytes are kept as a
conflict copy (`Core::revision_conflict`) next to the remote version. A name taken on Drive by a
node this machine has not seen lands under a conflict name too. Both go to the activity log.

Conflict copies are named `{stem} (sync-conflict {host} {unix_secs}).{ext}`, where `{host}` is the
hostname cut down to one token (`conflict_label`). `conflict_base_name` also reads the older form
without a host.

### Failures and sync issues

An op that has failed `FAILING_ATTEMPTS` (6) times counts as failing. An op that Drive refused
gets a **sync issue** at once, stored on the op:

| Issue | Meaning |
|---|---|
| `quota` | The account's storage is full |
| `access` | The account may no longer change the node, for example a revoked share |
| `missing` | The node or its folder is gone from Drive |
| `limit` | Too many items in the folder, or nested too deep |
| `rejected` | Drive refused the change, for example a name it does not accept |

The op stays queued and keeps retrying; nothing is deleted. The user sees the issue in
`pdfs sync issues`, the tray, **Sync → Overview**, and as a badge on the node in the file browser.
They can save the content (`pdfs sync export`) or drop the change and undo it locally
(`pdfs sync discard`). Only a discard the user asks for removes an op.

### Link state

`link.rs` tracks whether Drive is reachable. A network error marks the daemon offline, and a probe
thread (`pdfs-online-probe`) backs off until a request succeeds. Remote calls a caller waits on
have a deadline (`INTERACTIVE_CALL_TIMEOUT`, 20 s); uploads get one that grows with their size
(`link::upload_deadline`).

---

## 6. Remote changes

`run_event_sync` follows Proton's event stream for the Drive volume through
`pdfs_vfs::changes::Changes`. Each event updates the database and the tree, and the kernel is told
about entries that changed. The cursor is stored as
events are applied, so changes made while the daemon was stopped arrive at the next start. An
event for a revision in `own_sealed_rev` is our own echo, not a change from elsewhere.

`run_photos_event_sync` follows the photos volume with its own cursor. Photos are not in the mount,
so it only drops gallery rows or marks the timeline stale (`TIMELINE_TTL`, 60 s).

A feed that Drive closes to the account ends in `ScopeAccessLost`. It is applied once, and the feed is
then asked once an hour.

`run_account_sync` (`account.rs`) follows the account's own feed, which says that something was shared
with the account or taken back. While it is read, the list under `Shared with me` is trusted for
15 minutes instead of one. What is inside a shared folder lies on its owner's volume, which has no feed
for us, so those listings stay at one minute (`SHARED_LISTING_TTL`). An account whose session may not read
the feed falls back to one minute for both.

The volume feeds also name shares with external invitees who have a Proton account now. They are stored
under `convertible_invitations` before the cursor moves, and the same task turns each invitation into one
for the account.

```mermaid
flowchart LR
    F["My files feed"] --> E["run_event_sync"]
    P["Photos feed"] --> H["run_photos_event_sync"]
    A["Account feed"] --> S["run_account_sync"]
    E --> T["Tree, database, kernel"]
    H --> G["Gallery rows, timeline"]
    S --> L["Shared with me list"]
    E -->|registered invitees| C["convertible_invitations"]
    H -->|registered invitees| C
    C --> S
```

`pdfs refresh` drops a cached listing so the next read fetches it again.

---

## 7. Synced folders

A synced folder in **mirror** mode is a plain local directory kept in step with a folder under
this computer's device in Drive. It has its own engine (`pdfs-sync`'s `mirror`); it does not use the
queue of §5 yet (§13). A folder in **online-only** mode is a FUSE session on the tree (§2), and
its changes go through the queue like My files.

### A sync pass

Three things start a debounced pass (2 s, at most 30 s): the filesystem watcher (`notify`), a change
the event feed reports in the folder (§6), and a poll every 120 s. Passes are serialized per daemon. A pass:

1. **Walks the local tree.** A path the user may not read, an entry that vanishes mid-scan and a
   name that is not UTF-8 are left out, and the pass drops everything under them, as it drops
   ignored paths, so a left-out path is never read as deleted. An unreadable root and any other
   I/O error fail the pass. Between full walks, at most an hour apart, it reads again only what the
   watcher marked dirty.
2. **Walks the remote tree.** Between full walks, a day apart, it lists only the folders the event
   feed marked dirty, as long as the feed is being read.
3. **Loads the baseline**, the `sync_entry` rows: both sides as of the last successful pass.
4. **Classifies each path** by comparing local, remote and baseline, with `(mtime, size)` as the
   change signal:

   | Local | Remote | Action |
   |---|---|---|
   | changed | unchanged | upload |
   | unchanged | changed | download |
   | changed | changed | conflict: the local file becomes a conflict copy, the remote one is downloaded |
   | deleted | unchanged | trash on Drive |
   | unchanged | deleted | delete locally |
   | new | — | upload as new |
   | — | new | download as new |

   A path that is a file on one side and a folder on the other, or not what it was at the last pass,
   is taken apart before that (`pdfs_sync::kinds`). The side that did not change gives way: this
   pass deletes the old one, and one that follows at once syncs the new one. When both changed,
   the one here becomes a conflict copy, a folder with all that is in it.
5. **Applies** the actions, folders before their contents, a few at a time.
6. **Settles.** The baseline is updated from what actually happened. A failed local delete or
   conflict copy keeps the old baseline.

Safety rules:

- **Absence is a typed fact** (`pdfs_sync::evidence`). For each path and side, a pass knows
  that it is there (`Present`), that the walk read the folder it would be in completely and it
  was not there (`Absent`), that the ignore rules exclude it (`Excluded`), or that the walk could
  not tell, and why (`Unknown`: unreadable or vanished here; unread, under a short listing or
  under a failed listing on Drive). Only a path known on both sides is classified, and only
  `Absent` backs a deletion. Every deletion a pass plans is checked against the evidence once
  more, and one it does not back is not made: the pass logs it, counts it as `unproven
  deletions` in its trace and fails the step, and the next pass plans it again. The count
  should stay at zero.
- **Wipe guard.** A pass in which every previously synced file has vanished locally is refused
  instead of trashing the whole folder on Drive. It applies to any non-empty baseline.
- **Deletion window.** The wipe guard sees one pass. A tree lost a little at a time passes it once
  per pass, so each folder also counts the deletions it made in the last day, on either side, in
  `sync_delete_window` (schema 50). A mirror pass whose deletions would bring that count to nine
  tenths of what the folder tracked is refused (`guard_delete_window`). A user emptying one large
  subfolder of a healthy tree stays under it. A pass records its plan before it deletes and what
  it actually deleted once it ends. Changing or removing the folder drops the window.
- **A confirmed deletion.** A pass that one of these guards stops keeps the paths it would have deleted
  (`pdfs-sync/src/held.rs`), and the folder reports how many as `held_deletions`. `ConfirmSyncDeletions`
  names the numbers the user saw and lets the next pass delete those paths and no others. It is kept in
  memory: after a restart the pass stops and asks again. A confirmed deletion starts a new window.
- **Open for writing.** Files that some process holds open for writing (`/proc/*/fd`,
  `open_for_write_set`) are left out of the pass and picked up after they are closed.
- **Ignore rules.** `.pdfsignore` (or `.protonignore`) at the folder root plus `ignore_patterns`
  from `config.json`, in gitignore syntax. Ignoring never deletes.

Another client may write the same folder, such as a second computer syncing into the device. The
baseline therefore also records the active revision id each file was synced at (schema 44):

- **A new revision is a remote change** even when the link's modification time and the size come
  out the same.
- **An upload checks first.** `upload_revision` reads the node and leaves a file whose revision
  moved since the walk for the next pass, which classifies it as a conflict. A revision committed
  between that check and the SDK's own revision draft is not caught.
- **A deletion checks first.** Before it trashes a file on Drive, the pass reads its revision, and
  before a folder, it lists what is left in it. What changed since the walk stays.
- **The baseline records what was transferred.** A download records the revision the pass
  planned to fetch, not a read-back that may already show a newer one. An upload records the
  read-back only when its SHA-1 is the one sent.
- **A first sync compares content.** A path present on both sides without a baseline is adopted
  only when the local SHA-1 matches Drive's digest; otherwise it is a conflict.

A remote change reaches a mirror within a poll of the event feed (10 s). The 120 s poll stays as a
safety net. [SYNC_ENGINE.md](SYNC_ENGINE.md) describes the dirty sets.

### Moves between locations

My files and each online-only folder are separate FUSE sessions, and a mirrored folder has none,
so the kernel answers `rename(2)` between them with `EXDEV` and `mv` copies and deletes. On Drive
the same move is one `move_node`. `Request::Move` with two absolute paths (`pdfs move`, the app)
is resolved against every location by `Core::move_between` (`relocate.rs`):

- **Nothing that exists only on this disk may be lost.** A mounted source is refused while it or
  anything under it is queued or open for writing. A mirrored source is refused unless every file
  under it matches its baseline (`mirror_subtree_unsynced`); ignored files and symlinks count as
  unsynced.
- **Mirror to mirror** renames the local copy with `RENAME_NOREPLACE` and moves its baseline rows
  (`sync_entries_move`), so neither folder's next pass has work. A failed `move_node` undoes the
  rename.
- **Passes are held off.** Every mirrored folder involved is locked by ascending id, for at most
  five seconds.
- **No downloads for what is cached.** A mirrored destination that has to download the node first
  copies cached blocks into place (`ContentCache::copy_cached_to`).

### Devices and the machine profile

Synced folders live under a **device**, a per-computer root in Drive. `Core::ensure_device` picks
this machine's device: the adopted `device_uid` from `config.json` when set, else a Linux device
named like the hostname, else a new one. An adopted uid that no longer exists is reported, never
replaced silently.

The local database does not survive a lost machine, so the daemon backs up its arrangement to
`<device root>/.proton-drive-linux/profile-<machine id>.json` (`pdfs_core::profile`): each synced folder's
remote uid, local path and mode, the pins, and the ignore patterns. It is uploaded like any other
file, so it is end-to-end encrypted. `Core::touch_profile` coalesces bursts of changes into one
upload. `PROFILE_VERSION` guards the format: a profile from a newer client is refused, not applied
in part.

The machine id is random and lives in `machine-id` next to `config.json`. Each machine has its
own file because several computers may sync into one device: `pdfs devices join` and **Sync With
This Computer…** adopt another computer's device without taking it over. Restore reads every
profile there, the legacy shared `profile.json` included, and prefers the one with this hostname,
then the newest (`profile::saved_folder`).

Restore lists the device's folders, proposes a local path from the profile, and on confirmation
adds a synced folder bound to the remote uid. The download is an ordinary pass against an empty
baseline. The user side is in [RECOVERY.md](RECOVERY.md).

`Core::migrate_device` moves another device's top-level folders under this machine's device root.
Device roots are separate shares on the main volume, so each folder is one server-side move that
keeps its uid. A name already taken here gets the other device's name as a suffix. A synced folder
that already tracked one of them keeps its `remote_uid` and only has its `remote_share_id`
re-pointed. The moved folders are then offered by the ordinary restore.

---

## 8. Control protocol

Front ends talk to the daemon over a Unix socket, `control.sock` in the state directory
(`pdfs_core::control`).

- **Framing.** One JSON `Request` per line, one JSON `Response` per line.
- **Limits.** A request is at most 1 MiB, must end with a newline, and must arrive within 10 s. At
  most 64 handlers run at once.
- **Client timeouts.** 2 s to write a request; 120 s to read the answer; 5 s for a status poll,
  which is what the app shows as "Not responding". A request that moves a whole file has no
  fixed limit: every 120 s the client asks whether the daemon still answers, and waits on while it does.
- **Errors.** `Response::Error { message, kind }`. The `kind` is machine-readable, and
  `pdfs --json` passes it through.
- **Compatibility.** After an upgrade the old daemon runs until the service restarts, so a front
  end must cope with a daemon that does not know a newer request. The daemon answers such a
  request with an error instead of closing the connection. New fields get `#[serde(default)]`;
  new behaviour gets a new request rather than an optional field an old daemon would ignore.

### Push events

The app and the tray send `Request::Subscribe` once and keep the connection open. The daemon then
streams one `Event` per line:

| Event | Sent when |
|---|---|
| `Status` | On subscribe, and whenever a status field changes |
| `Transfers` | On subscribe, and whenever the transfer list changes |
| `Changed { topics }` | Something a page shows changed. Topics: `files`, `photos`, `trash`, `shares`, `devices`, `locations`, `queue`, `conflicts`, `activity` |
| `Heartbeat` | After 10 s of silence |

Code that changes state publishes topics to the `EventHub` (`events.rs`); the control handler
lists the topics each mutating request touches. Changes within 150 ms are coalesced. A new
subscriber is told every topic changed. At most 8 subscriptions are served at once.

`pdfs_core::control::follow` reconnects across daemon restarts with backoff and treats 25 s
without a line as a stuck daemon.

### Search

`SearchV2` carries the query, a limit, the sources (`Drive`, `Local`) and a content kind. The
daemon searches Drive metadata and its index of the home directory (`pdfs-localindex`), and scores
both with `pdfs_core::search::relevance_score`, so the prompt can merge them into one list.

---

## 9. Threads

| Thread | Does |
|---|---|
| FUSE dispatch loop, one per session | Reads kernel requests. Cheap ones are answered inline; the rest go to the worker pool |
| FUSE workers (`FUSE_WORKERS = 11`) | Handlers that may touch the network. 3 serve metadata only (`lookup`, `readdir`, namespace changes), so a listing never waits behind block downloads; 8 prefer transfers and help with metadata when idle |
| `pdfs-drain-0` … `pdfs-drain-15` | The drain (§5). Worker 0 also runs the queue's idle chores |
| `pdfs-control` | Accepts control connections; at most 64 handlers |
| `pdfs-events` | Publishes status, transfer and topic changes to subscribers |
| `pdfs-sync`, `pdfs-sync-poll` | Mirror passes and the remote poll (§7) |
| `pdfs-event-sync`, `pdfs-photo-events`, `pdfs-account-events` | Async tasks on the Tokio runtime that follow the Drive, photos and account event streams (§6) |
| `pdfs-gallery` | Async task. Refreshes the gallery's visibility when the photo event feed reports a change, at most once a minute, and otherwise every 10 minutes; listings check it themselves once it is a minute old |
| Tokio runtime | Remote calls |
| `pdfs-online-probe` | Probes Drive while offline |
| `pdfs-pin-keeper` | Checks pins once a second for work: every pin at startup, when the link returns and after the event feed loses continuity, and the pins a batch of remote events changed. Downloads files kept offline that are missing or stale; failures retry with a backoff of 30 s to 30 min (`docs/BUGS.md` B282) |
| `pdfs-supervisor` | Logs workers that hold one job for minutes, a queue that stops draining, and control requests that never return; samples memory; pings the systemd watchdog only after a round trip over the control socket succeeds (`WatchdogSec=120`) |
| `pdfs-conflict-sweep` | Optional. After 30 s, then every 5 minutes, finds `(sync-conflict …)` copies identical (size and SHA-1) to their original. `conflict_sweep` decides: `off`, `report` (default) or `enforce`, which trashes them after re-checking each one and its original |
| Smaller helpers | `pdfs-localindex` (home index for search), `pdfs-pause` (ends a timed pause), `pdfs-similar` (similar photos, on request), `pdfs-diagnostics` |

Long-running loops wait on one shared `Shutdown` signal instead of sleeping, so a stop joins them
instead of leaving them behind (`docs/BUGS.md` B44). Each long-lived thread is a
`pdfs_core::lifecycle::Service`, defined in `pdfs-fuse/src/services.rs`. A service says what its
thread is called, whether the mount can run without it, and, if it blocks where the signal does
not reach, the call that wakes it: the drain's condvar, the sync engine's `Stop` message, a
connection to the control socket. The mount builds the list and starts it through
`Services::start`. A required service that cannot start fails the mount attempt, which is retried;
an optional one (the sync engine, the event sampler, the supervisor, the inhibitor, the sleep watch) is logged and
skipped. A stop signals, wakes and joins them in reverse start
order, up to one 10-second deadline, and names any that are still running at the end. A
service can also be an async task on the runtime (`Services::spawn_task`): the event streams and
the gallery refresh. A stop aborts such a task at its next `.await` and waits for it to end. These
tasks used to run until the runtime went away, which on a stop is when the process exits.
The sims fail a run whose stops leave a service running.
`pdfs diagnostics` reports what each worker is doing and which services are still running. The
supervisor warns once about a service that ended while the mount runs.

Work a request starts and does not wait for (a cache check, `VACUUM`, an import, a folder pin, a
re-date, a profile backup, a size upgrade) runs as a one-shot job:
`ServiceBoard::spawn_job` starts it on a named thread and lists it until it ends. `pdfs
diagnostics` shows the jobs running and how long each has run. Async work of the same kind (the
trash, timeline and album refreshes a listing starts) goes through `ServiceBoard::spawn_task_job`
and is listed the same way. Each control connection is a job too. A stop closes the board to new
jobs, aborts the async ones and joins the thread jobs before the services, up to the same
deadline. A long job checks the `Shutdown` signal between steps. Jobs used to be left running, and
one still waiting on Drive when the runtime went away panicked on its next timer.

---

## 10. Threat model: what this client writes to disk in plaintext

Proton Drive is end-to-end encrypted: the server never holds the keys to your content. That
property ends at this daemon. Serving a file through a POSIX filesystem means producing
plaintext, and serving it quickly means keeping some of it. This section states exactly what lands
on disk.

**The short version: the cache and state directories hold decrypted content and decrypted
metadata. This client assumes the disk under them is encrypted (LUKS, or an encrypted home).** On
an unencrypted disk, someone with the powered-off machine can read cached files and the names and
structure of your whole Drive without your password.

### 10.1 Decrypted content

Everything under `$XDG_CACHE_HOME/proton-drive-linux/content/` is plaintext:

| Path | Holds | Kept until |
|---|---|---|
| top level | Whole files: available offline, or opened whole | Evicted, or unpinned |
| `blocks/` | Blocks of partly read files | Evicted |
| `thumbs/` | Thumbnails and previews | Evicted |
| `scratch/` | Files open for writing | Released, or rescued at the next start |
| `staging/` | Released writes waiting to upload | **The upload lands** |
| `recovery/` | Fsynced writes rescued after an unclean stop | **Queued into `staging/`** |

`staging/` and `recovery/` are not copies of something Drive has. They hold content that may exist
nowhere else yet, so they are never cleared at start or by a cache purge. They are both the most
sensitive data on disk and the data that must not be deleted to free space.

### 10.2 Decrypted metadata

`$XDG_STATE_HOME/proton-drive-linux/cache.db` is a plain SQLite database. It holds decrypted node
names, the folder tree, sizes, timestamps, a trigram index over names, the activity log, the
photos timeline and the queue. It is not evicted and not budgeted. Clearing the cache does not
touch it.

`sdk_cache.db` holds the SDK's decrypted node metadata, encrypted at rest with a key from the
mailbox password (§12).

### 10.3 What is not written in plaintext

Credentials. The session (access and refresh tokens and the key material needed to resume) is
stored only in the system keyring through the Secret Service (`auth.rs`). `config.json` holds
settings and uids, no secrets.

The control socket is a credential of another kind: anything that can connect to `control.sock`
can drive the daemon (list and read, upload, trash, create public links) without the keyring. See
§10.5.

### 10.4 Memory, swap and the page cache

Two exposures this client does not mitigate:

- **Swap.** Keys and decrypted buffers live in ordinary heap memory. Nothing calls `mlock(2)`, so
  they can be paged out. Use encrypted swap.
- **Kernel page cache.** Plaintext returned through FUSE is cached by the kernel like any file
  data, and can be swapped. Avoiding that would mean `direct_io` on every read and losing the
  kernel's read-ahead and caching. The client takes the performance.

### 10.5 Ownership and file modes

At every start, `AppDirs::ensure` checks that the config, state and cache directories are real
directories owned by the user, refuses symlinks and other owners, and sets mode `0700`. The control
socket is set to `0600` right after it is bound (`restrict_socket`); if that fails, the daemon
does not serve.

| Artifact | Why it is restricted |
|---|---|
| `content/` | Another local user could read cached file content |
| `cache.db` | Another local user could read the names and structure of your Drive |
| `control.sock` | **Another local user could drive the daemon** with your session |

`config.json` is written to a restricted temporary file, synced, renamed into place, and the
directory synced. A config file that cannot be parsed is reported and left alone, never replaced
with defaults.

### 10.6 What follows

- Treat the cache and state directories as being as sensitive as your Drive.
- Restored or copied state must stay owned by the user, or the daemon refuses to start.
- `pdfs cache clear` removes cached content, not `cache.db`, and never removes unsent `staging/`
  or `recovery/` content.

[RECOVERY.md](RECOVERY.md) covers what a lost machine means for this data and what to revoke.

---

## 11. Sign-in and CAPTCHA

Proton may answer a sign-in from an unfamiliar network or a VPN with a human verification
challenge (API error 9001).

```mermaid
sequenceDiagram
    actor User
    participant UI as pdfs-app
    participant Auth as pdfs-core auth
    participant Web as pdfs-app --human-verification
    participant API as Proton API

    User->>UI: email and password
    UI->>Auth: login_interactive()
    Auth->>API: SRP handshake
    API-->>Auth: 9001, challenge URL
    Auth-->>UI: HumanVerificationRequired
    UI->>Web: challenge URL (stdin)
    User->>Web: solve it
    Web-->>UI: token (stdout)
    UI->>Auth: login_verified(token)
    Auth->>API: new SRP handshake with the token
    API-->>Auth: session
```

- The challenge used up the first SRP handshake, so the retry starts a new one with the token
  attached.
- The page may post the token as an object or as a JSON string; both are accepted.
- The page runs in a WebKitGTK view inside a child `pdfs-app`. WebKit aborts its process when its
  sandbox cannot start, as on hardened systems such as secureblue (B195). In the child, that ends
  the web view, not the app.
- When the child fails, the app offers the page in the user's own browser instead, as Proton Mail
  Bridge does. A browser tab cannot post the token back, so the user says when they are done, and
  the retry carries the challenge token itself, which the solved page made good. Its type header
  lists every offered method (`auth::browser_verified`).
- The CLI has no web view, so it always takes the browser path: it prints the page's URL and waits
  for Enter.

---

## 12. Feature notes

Features whose code is shaped by a constraint that the code alone does not explain.

### Version history

`revisions.rs`, `versions_dialog.rs`. `ListRevisions`, `RestoreRevision`, `DeleteRevision` and
`SaveRevisionAs`, each with a `…ByUid` twin for nodes no mount can name.

- **A restore runs on the server, later.** Drive answers 202 and swaps the active revision in the
  background. No content is sent and nothing is queued; the daemon evicts the file's cached
  blocks and readers, and the app promises the request, not the result.
- **The active revision cannot be deleted.** Checked locally, so the user gets a sentence instead
  of an API code.
- **Saving a version never overwrites.** An existing destination is refused, and a partial file is
  removed when the download fails.

### Photos

`pdfs-fuse/src/photos.rs`, `pdfs-store/src/db/photos.rs`, `pdfs-gui/src/app/pages/photos.rs`.

- **Favorites** use the SDK's photo tags. Favoriting a photo that is not on the account's own
  photos volume (shared, or only in an album) is refused: it would need re-encryption the SDK does
  not offer.
- **RAW + JPEG** pairs share a `group_key`. The server's relation (`main_photo_uid`,
  `related_photo_uids`) comes first; otherwise the same capture day and name stem with one member
  raw. The tile shows the non-raw member. Trashing a tile trashes the whole group. Albums are
  never grouped.
- **The gallery** lays each day out in justified rows (`justify_rows`), so every tile has its
  photo's shape.
- **Delete** is by uid (`Request::TrashNodes`), because the photos volume is not in the mount. The
  rows are dropped at once, and the app offers Undo.

### SDK entity cache

`sdkcache.rs`. The SDK's cache of decrypted node metadata is stored in `sdk_cache.db`, so a restart
does not fetch and decrypt the tree again.

- **Its own file**, not `cache.db`: the traffic is frequent, small and can be rebuilt, and it needs
  no migrations. It may be deleted while the daemon is stopped.
- **Encrypted at rest** with the SDK's `EncryptedCacheRepository`, keyed by the mailbox password.
  After a password change it reads as empty.
- **Staleness** is handled by the event stream (§6). When the cursor has to be seeded (first
  mount, or a lost cursor), the store is cleared. Signing out deletes it.

### Batched calls

`batch.rs`. `trash_nodes`, `restore_nodes` and `delete_nodes` report one outcome per node;
`batch::into_unit` turns a single-node call back into a `Result`. A restore first adds every
trashed ancestor and descendant of what was asked for, from the trash listing (`expand_restore`),
and sends them shallowest first, because Drive cannot restore a node into a parent that is still
trashed. Restore and permanent delete from the Trash page use the streaming variants and update
local state per node as each batch lands.

---

## 13. Where it is going

3.0.0 made the mount local-first. What is still split:

- **Remote changes** are applied by the event code and by several invalidation helpers. One
  applier for everything that comes from Drive is the next step.
- **Mirrored folders** still have their own engine (§7). They move onto the local tree and the
  queue after that.

### 4.0: from one daemon to composed services

The daemon grew one feature at a time inside `pdfs-fuse`, which now holds the FUSE handlers, the
drain, the sync engine, photos, thumbnails, takeout, devices, the control server, the supervisor
and diagnostics. Everything shares one `Core` struct (`lib.rs`), with over seventy fields then and about 35 now, so any
code can take any lock in any order, and a new feature can deadlock an old one (`docs/BUGS.md`
B110, the cold size upgrade, the diagnostics threads stuck behind the database writer). Over
forty threads are spawned ad hoc, each with its own stop and join rules. The only real seam is
`DriveApi` (`drive.rs`), which is what lets the simulation tests run against a fake Drive.

4.0 splits the daemon into services that each own their state and threads, behind ports that can
be swapped and tested alone. Dependencies point inward; inner crates never see GTK, `fuser`,
`libc` error numbers or SDK node types.

```
apps       pdfs-cli, pdfs-gui                     talk to the daemon over the control socket only
daemon     pdfs-daemon                            builds the services, supervisor, diagnostics, control server
adapters   pdfs-fuse (Linux FUSE), pdfs-local (watch, scan, place), pdfs-drive (SDK adapter, fake Drive)
services   pdfs-sync (mirrors), pdfs-vfs (mounted files: objects, handles, generations), photos, ...
           pdfs-sched (admission: which step of background work may start)
base       pdfs-store (SQLite, migrations), pdfs-core (config, protocol, ids, errors)
```

Six rules hold that shape:

1. **Ownership.** Each service owns its state and its threads. Services talk through typed ports
   or messages, never through another service's lock.
2. **Lifecycle.** Each service starts from its dependencies and returns a handle with `stop`, a
   bounded `join` and a health snapshot. The supervisor starts the services in dependency order
   and stops them in reverse. No thread is left detached.
3. **No lock across a boundary.** No lock is held across an SDK call, a FUSE reply or kernel
   notification, a blocking send or a join. Debug builds check the order of the nested locks
   that remain.
4. **Short transactions.** A read never falls back to the writer connection. Diagnostics use
   their own connection and report "busy" instead of waiting.
5. **Absence is a fact, not a gap.** A locked, unreadable, partly listed or ignored path is never
   read as deleted, whether in sync, in the mount or behind a locked store.
6. **Headless tests.** Each service runs in tests without a mount, a desktop or a Proton account:
   sync against the fake Drive and a temporary directory, the mounted-files service against a
   fake store.

The work goes in steps. Each ships the same behaviour with the simulation tests green:

| Step | What |
|---|---|
| 0 | Finish what is open: the resumable walk of Drive's changed folders (B294), the ignored `set_len` error on a resize (B295), a reopen after close that depends on the single dispatch thread, and no conflict copy when a lost reply left the same content on Drive |
| 1 | Seams and measurement: a `DriveApi` decorator that counts calls and their time, diagnostics that cannot hang (B296), lock-order checks, a live one-edit benchmark |
| 2 | Move code into `pdfs-store`, `pdfs-drive` and `pdfs-sync` without changing it |
| 3 | Split `Core` into services with a lifecycle, under a supervisor in `pdfs-daemon` |
| 4 | Sync on evidence: a local dirty set, typed absence, a delete guard over the whole walk, and a durable intent for each effect, first in shadow mode |
| 5 | `pdfs-vfs`: open files, then directories and renames, behind the FUSE adapter |
| 6 | One admission policy for mirrors, reads and writeback |

Step 3 so far: the daemon's long-lived threads and async loops start and stop through one
`Services` set (§9).
`Core`'s fields are grouped by owner, each group a struct in the module that owns it:
`photos::PhotoJobs`, `drain::DrainState`, `reads::ReadState`, `sizes::SizeState`,
`trash::TrashState`, `shared::SharedState`, `quota::QuotaCache`, `pause::SyncPause` and
`sweep::SweepState`.
`Core`'s methods are split by area out of `lib.rs` into their own modules. The daemon's run loop
moved out of `pdfs-cli` into `pdfs-daemon`, which is where the services will be built.

State that several owners share sits behind a narrow interface of its own:

- `writes::WriteState` holds the write-back's queued writes, the nodes removed here and the echoes
  the event feed owes. The queue, the drain and recovery own it. The read path, listings, the pin
  keeper and the event feed ask it whether a node has a queued write, what size it gives the file,
  and which nodes to leave out. They do not take its locks.
- `session::SessionCells` holds what belongs to one mount's FUSE session: whether it is the
  primary mount, its root inode, its kernel channel and whether it is up. An on-demand fork gets
  fresh cells from `SessionCells::fork`, and shares the rest of `Core`.
- `link::Link` holds whether Drive answers, next to when the link went down, and is the only
  code that changes it: it flips the flag, logs the outage and wakes whoever waits. Code reads it
  through `Core::is_online`.

Some areas are services of their own rather than methods on `Core`. `sharing::Sharing`, in
`pdfs-vfs`, holds
only the handles it calls (the client, Drive, the content cache, the transfer list and a read of
the tree), and every one of its methods takes a node already resolved to its uid. Like the sync
engine's `Syncer`, it can be built and tested without the rest of the daemon.

`photos::Photos` is the timeline, albums, thumbnails, the Google Photos import and the redate
job. It holds the handles it calls and the `PhotoJobs` state, and reaches the filesystem through a
`PhotosHost` port with three methods: list a folder, for the recursive thumbnail build; note a
change made here, so its echo in the event feed is not taken for a remote edit; and add an entry
to the activity log. `Core::photos` builds one on demand with the daemon as its
host, as `Core::syncer` does for the sync engine. Trashing photos stays on `Core`, because it
checks write authority against the tree and drops open readers.

`trash::Trash` lists the Drive trash, refreshes that listing, and restores or deletes from it. It
lives in `pdfs-vfs`, so a daemon without FUSE can offer it too. Its `TrashHost` port has three
methods: re-enumerate the folders a restored node comes back into, forget nodes the server no
longer has, and tell whoever shows the listing that it changed. `Core::trash` builds it on demand,
and `standalone::DriveHost::trash` does the same without a daemon.

`revisions::Revisions`, also in `pdfs-vfs`, lists, restores, deletes and saves a file's earlier
revisions. Like `Sharing`, it only takes a node already resolved to its uid. Its `RevisionsHost` port checks that
the node may be written, drops what describes the old content (cached blocks and open readers)
and fetches it again if it is kept offline, and adds an activity entry.

`devices::Devices` holds the account's devices on Drive: listing, renaming, deleting, adopting
and migrating them, and registering this computer. Its `DevicesHost` port moves a folder, runs a
sync pass and re-enumerates a folder, which is what migrating a device's folders needs. Synced
folders and on-demand mounts are still methods on `Core`.

`profile::ProfileBackup` writes this machine's profile to its device and reads the profiles other
machines wrote, to offer their folders for restore. It needs nothing from the filesystem, so it
has no host. Turning the offered folders into synced folders stays on `Core`.

`maintenance::Maintenance` runs `VACUUM` and the deep integrity check as jobs, one at a time, and
keeps the last check's findings.

`search::Search`, also in `pdfs-vfs`, answers searches over the node and home indexes. It holds
the database, the content cache, a way to ask which on-demand folders are mounted and the home
indexer's busy flag.

`recovery::Recovery` rebuilds the queue after a restart: the pending map, the staging area and
writes fsynced before the stop. Its `RecoveryHost` port queues a recovered write. Rebuilding the
tree stays on `Core`.

The mount's background loops are services of their own too, each started from the list in
`services.rs`:

- `link::OnlineProbe` probes the link back while it is down. Its `LinkHost` port stores the root
  Drive answered with, lets what waited on the link go (relisting, retrying backed-off ops,
  waking the drain, rechecking pins), reports a refused session and repairs the root's share id.
- `sweep::Sweeper` is the conflict sweep. Its `SweepHost` port asks whether a node is the
  account's own, whether the mount is online, whether a node is busy in any mount and whether
  the conflict listing can show a copy; it unhooks a trashed copy from every mount and adds
  activity entries.
- `keeper::PinKeeper` keeps pinned files current. Its `KeeperHost` port finds a node in the tree,
  lists kept folders, describes a file as a pin keeps it and downloads it.
- The inhibitor takes only the database and the stop signal.
- The sleep watch (`sleep.rs`, B311) holds a logind delay lock for sleep. When the system is
  about to sleep, it closes a process-wide gate that ends every wait in `link::bounded_by` and
  every read fetch, then lets the lock go. It takes a `Core` for the mount's link and the
  worker pool's busy count.

The drain workers, the control listener, the event sampler and the supervisor still take a whole
`Core`. The drain is the write-back, which is part of the mounted-files service (step 5); the
other three answer front ends with reports drawn from every area.

The control socket answers each area's requests in a module of its own under `control/`:
sharing, Photos, synced folders and devices, revisions, and the trash and cache. Each module
exports a pattern macro naming its requests, and the main match hands them over in one arm, so
the compiler still checks that every request has an answer. A module turns a path or a uid into a
node once, then asks the service.

What is left in `Core` is the mounted-files side: the tree and its per-mount state, reads,
queued writes and the drain, listings and sizes, path requests, and the registry of on-demand
mounts. Step 5 turns that into the `pdfs-vfs` service; reads and the Drive side of listings have moved already. `Core` also implements the services'
host ports and builds each service on demand, which moves to `pdfs-daemon` once the services no
longer need the tree.

Step 5 has started. `pdfs-vfs` holds the tree (`tree::State`: every node a mount shows, its
stable inode, the roots of each session) and the open files (`open::OpenFiles`: write handles by
inode and by handle number, the inodes being released, and directory handles with their frozen
listings). A write goes through `stage_write`, which reports a full disk as a typed error; the
tree refuses a write to a read-only node with `NodeError`; the FUSE adapter maps both to errno.
The crate depends on no kernel or GUI crate; `cargo tree -p pdfs-vfs` shows neither.

The open-file service, `files::Files`, serves a file from open to close: the write open and its
base, writes, resizes and `fallocate`, flush, the fsync barrier and the release. Each write
handle counts its changes in a generation, and an fsync holds the handle's barrier from reading
it to writing its sidecar, so overlapping fsyncs record in order (B301). What the service needs
from Drive and the upload queue goes through `files::FilesHost`, which `Core` implements; the
FUSE callbacks keep the inode translation, the choice of thread and the reply.

The read service, `reads::Reads`, serves bytes `[a, b)` of one revision of a file: from a
queued write, the whole-file blob of a pinned file, the in-memory block ring, the on-disk block
cache, and Drive last, fetching only the blocks the range overlaps. It keeps open revision
readers, decrypted blocks, block fetches in flight, whole-file repairs and the read-ahead
detector in `reads::ReadState`, which every mount of the daemon shares. Whether Drive answers,
whether the system is going to sleep and where a created file landed go through
`reads::ReadsHost`, which `Core` implements. Reads through an open write handle, and filling a
closing file's gaps from its base, stay in `pdfs-fuse` and call the service. A Cloud Files
adapter needs only the service: it asks for ranges the OS has not hydrated, with no handle.

The listing service, `listings::Listings`, answers what is in a folder: Drive's children from the
cheap enumeration, with what the queue made, moved in or moved away laid over for a folder of
the account's own (B132, B166), the optimistic size of a queued write (B11), and without the
trashed, the hidden and names no local file system can hold. `Listings::sizes` fetches exact
plaintext sizes for files the cheap enumeration left provisional, and `Listings::fetch_exact`
does both, which is what a Cloud Files placeholder needs. The link state, the daemon's admission
of cold listings and the bound on a remote call go through `listings::ListingsHost`. The FUSE
adapter keeps what is about inodes and the kernel: interning a listing into the tree, the single
flight per folder, the publication of a shared folder's listing, and the `stat`s parked on a
size upgrade.

The change feed, `changes::Changes`, follows Drive's event stream from the cursor in the DB. Each
event reports one `changes::Fact`: a node bound under a folder (created, edited, renamed or moved
in), a node unbound from its folder (trashed or deleted), or a rebuild, when changes went by
unseen. The adapter applies an event and then acknowledges it, and stores the cursor with
`Changes::save` once a whole batch's listings are dropped (B361). `Changes::is_repeat` skips a node
update applied lately (B123). The FUSE adapter turns facts into
kernel invalidations in `apply_event`; Cloud Files will turn them into placeholder updates.

The namespace service, `namespace::Namespace`, serves create, mkdir, unlink, rmdir and rename: whether a
new node is made on Drive at once or queued, the parked create of a transient name, the POSIX
checks on what `unlink`, `rmdir` and a replacing rename may remove, the order of a trash (Drive
first, then the tree), and the replace journal written before a rename removes its destination. Drive calls, the queue and the access rules go through `namespace::NamespaceHost`, which
`Core` implements. The module also holds the rules that settle a replacing rename a stop cut off
(B302). What still sits in `pdfs-fuse` around the tree is the code that fills it (listings,
sizes, the drain) and the read path.

A second adapter, `headless::Headless`, serves both services by path, with no kernel and no
Drive: its host queues every create in the store as the daemon does offline. It does itself what
the kernel does before it calls the FUSE adapter: it resolves a path one name at a time, refuses
a name that is taken, and opens a file it is asked to create when one exists. The scenarios in
`pdfs_vfs::conformance` (written, resized, synced, closed and reopened files; folders; renames
and removals with their POSIX refusals; an unlinked open file) run through it in `pdfs-vfs` and
through a FUSE mount, online and offline, in `pdfs-fuse`'s simulations, and both see the same
outcomes. `cargo tree -p pdfs-vfs` still shows no kernel or GUI crate.

Step 6 has started. `pdfs-sched` holds the admission port: an `Admission` decides when a `Step`
may start, and its `Permit` gives the capacity back when dropped. The mirror engine asks it
before every upload, download and folder creation of a pass, through `SyncParts::admission`,
instead of a semaphore of its own. The daemon supplies `Bounded` with the engine's old limit of
8 (`SYNC_CONCURRENCY`); passes run one at a time, so the behaviour is the one from before. An
account-wide controller that weighs mirror steps against mounted reads and the drain plugs in
behind the same trait.

An admission also reports its load (`Admission::load`): per class of step, how many run, how
many wait, how long the oldest has waited, and the total and longest wait so far. `pdfs
diagnostics` prints it, and each pass trace counts the time its steps spent in line
(`admission wait`) apart from the time they spent on the network. This is the first item of the
scheduler's delivery order: measure before any policy changes.

The second item moves one cold path behind admission: a folder the mount has not listed yet. The
daemon's admission is now `Classes`, a limit of its own per class of step, so mirror steps (8) and
cold listings (32, above what the mount lists at once today) never wait for each other. Callers
that find the same folder unlisted at once share one listing through a single flight
(`pdfs_sched::flights`): the first lists it, the others wait and take what it published, and a
follower whose leader failed lists the folder itself, so each caller still gets its own answer.
A shared folder's refresh stays out of the flight, since its generation check settles races of
its own.

Step 4 has started, inside `pdfs-sync`:

- **Typed absence.** `evidence` says, for each path a walk touched, what the walk proved about it:
  present, absent, excluded by the ignore rules, or unknown, with the reason: a folder that could
  not be read, a path that vanished during the scan, or a Drive listing that failed or came back
  short. The mirror pass and the push pass both ask it, and a deletion without
  proof that the path is gone is not made: it is logged and counted, and the next pass plans it
  again.
- **A delete guard over time.** Each mirror folder counts its deletions over the last day
  (`sync_delete_window`), on either side. A pass that would bring the count to nine in ten of
  what the folder held is refused, so a wipe spread over several passes is caught as one.
- **The local dirty set.** `local_dirty::LocalDirty` holds where each folder changed on disk since
  a pass last looked, as the watcher reports it, and whether the watch was live throughout. A pass
  still walks the whole folder and counts the changes the set did not cover.
- **The root reducer.** `root::Roots` holds one state machine per folder (discovering, following,
  auditing, suspended, draining, handed off) that says how far the engine can trust what it has
  seen. Its transitions are logged; nothing acts on them yet.

Where step 3 stopped: `Core` no longer holds raw state, only the handles of the parts that own it,
and the areas that are services of their own build from those handles. Taking `Core` apart
further would change how hundreds of call sites reach the tree without changing who owns what, so
the mounted-files side stays in `Core` until step 5 moves it out. The inner crates still see the
SDK's id and node types (`NodeUid`, `Node`), which come with the whole `proton-sdk` crate; a
crate in the SDK with only those types is the way out, and comes with an SDK release.

Steps 0 to 3 are 4.0.0. Steps 4 to 6 follow in 4.x, one service at a time. Out of scope for
now: an encrypted local vault (full-disk encryption covers a copied disk today), Windows and
macOS adapters, and a separate repository for the sync engine.

[ROADMAP.md](ROADMAP.md) tracks these and the rest of the planned work.
