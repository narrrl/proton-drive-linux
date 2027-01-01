# From one daemon to composed services

How the daemon is being split up since 4.0, what has moved, and what is left. How it works today is in
[Architecture](architecture.md).

3.0.0 made the mount local-first. What is still split:

- **Remote changes** are applied by the event code and by several invalidation helpers. One
  applier for everything that comes from Drive is the next step.
- **Mirrored folders** still have their own engine ([Architecture §7](architecture.md#7-synced-folders)). They move onto the local tree and the
  queue after that.

## The plan of 4.0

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
`Services` set ([Architecture §9](architecture.md#9-threads)).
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

[Roadmap](roadmap.md) tracks these and the rest of the planned work.
