# Windows: a Cloud Files adapter

The plan for a Windows client that shows My files in Explorer through the Windows
Cloud Files API (`cfapi`), the API OneDrive uses. The mounted-files service in
[`pdfs-vfs`](../../crates/pdfs-vfs) gets a second native adapter next to Linux FUSE. Background and
the reasons for this split are in [From one daemon to composed services](services.md).

Nothing here ships yet. This page records what is done, what each next step proves, and the
decisions still open.

## Where the code lives

The Windows client has its own repository,
[proton-drive-windows](https://github.com/narrrl/proton-drive-windows). It holds the Cloud Files
adapter (`pdfs-cfapi`), the Windows host and the installer: steps 6 to 8 below. The shared crates
stay here, so steps 1 to 5, which change them, land in this repository, and CI tests them on a
Windows runner.

| What | Name |
|---|---|
| Installer for Proton accounts | `proton-drive-windows` |
| Installer for Axion | `axion-drive-windows`, the same program built with the `axion` feature |

## Why Cloud Files and not WinFsp

| | Cloud Files | WinFsp |
|---|---|---|
| What the user sees | A sync root in Explorer's navigation pane, status icons, "Always keep on this device", "Free up space" | A drive letter or folder served by a user-mode filesystem |
| Who serves reads | The OS, from a local file once it is hydrated. The provider is called only to fetch missing ranges | The provider, on every read |
| Driver | Built into Windows 10 1709 and later | Third-party kernel driver to install |
| Offline | Hydrated files open with the daemon stopped | Nothing opens with the daemon stopped |
| Fit to `pdfs-vfs` | Needs "fetch these bytes of version V" and "what changed since anchor A", not per-call handles | Close to the FUSE handle model |

Cloud Files matches what a Windows user expects from a sync client, and a stopped daemon cannot
lock them out of files they kept offline. WinFsp stays possible later, through the same services.

## How it maps onto the services

A Cloud Files sync root is an ordinary NTFS folder. Each file and folder in it is a placeholder
that the provider creates and the OS fills on demand. The OS owns the handles, the page cache
and the sharing rules. The provider answers a small set of callbacks.

| Cloud Files | `pdfs-vfs` and the daemon |
|---|---|
| Sync root registration (`CfRegisterSyncRoot`), one per account | Host integration in a new `pdfs-cfapi` crate, in proton-drive-windows. The account id is the root's identity |
| Placeholder identity blob (up to 4 KiB per item) | The node's local id (`lid`) and its revision id. Never the name: identity stays stable across renames, as on Linux |
| `FETCH_PLACEHOLDERS`: list a folder | The tree's listing (`tree::State` and `ensure_children`, today in `pdfs-fuse/src/listing.rs`) |
| `FETCH_DATA`: bytes `[offset, offset+len)` of a file | A ranged read of one revision (`read_range`, today in `pdfs-fuse/src/reads.rs`), written back with `CfExecute(TRANSFER_DATA)` |
| `CANCEL_FETCH_DATA` | Cancel the read's fetch. The block cache keeps what arrived |
| `NOTIFY_DELETE`, `NOTIFY_RENAME` (and the `_COMPLETION` callbacks) | `namespace::Namespace` unlink, rmdir and rename, answered with `CfExecute(ACK_DELETE / ACK_RENAME)` |
| A local edit to a hydrated file (found by a directory watcher, as OneDrive does) | A new revision from a whole local file: the queue's upload path, with the conflict policy of synced folders |
| Remote changes from the event feed | `CfUpdatePlaceholder` (new revision, size or name), `CfSetInSyncState`, and dehydration of a file whose revision changed |
| Pin state (`CfSetPinState`): "Always keep on this device", "Free up space" | Pins (`pdfs pin`) and cache eviction |

The control socket becomes a named pipe on Windows. The keyring is the Windows Credential
Manager, which `proton-auth-rs` already supports.

## What `pdfs-vfs` still lacks

1. **A read path behind a port.** Ranged reads of a revision, the block cache and the stream
   ring still live in `pdfs-fuse` (`reads.rs`). Cloud Files calls the daemon only for ranges
   the OS does not have, so the read has to be reachable without a FUSE handle: "bytes
   `[a, b)` of revision R of node N". This is step 5 of [the 4.0 plan](services.md#the-plan-of-40), read side.
   **Done** (`reads::Reads` behind `reads::ReadsHost`). The service reports a failed read as
   `ReadError::Offline` (no link, no answer in time, or the system going to sleep) or
   `ReadError::Failed`, so Cloud Files can tell the OS the network is unavailable. FUSE maps
   both to `EIO`, as before. Reads through an open write handle and the gap fill of a closing
   file still live in `pdfs-fuse`. Cloud Files needs neither: a local edit is committed whole
   (gap 4), from a file Windows hydrated in full before the write.
2. **Listings and sizes behind a port.** `ensure_children` and `sizes.rs` are in `pdfs-fuse`.
   `FETCH_PLACEHOLDERS` needs the same listing, with exact plaintext sizes: a placeholder's size
   is what Explorer shows and what the OS asks the provider to fill.
   **Done** (`listings::Listings` behind `listings::ListingsHost`). `Listings::fetch_exact`
   returns a folder's children with the queue laid over and every file's exact size, and
   reports a lost link as `ListError::Offline` so the adapter can fall back on
   `Listings::known`. Interning into inodes, the per-folder single flight and the `stat`s
   parked on a size upgrade stay in `pdfs-fuse`; Cloud Files needs none of them.
3. **Changes as facts with a cursor.** The event feed today invalidates kernel caches. A
   Cloud Files adapter needs "binding removed", "binding added" and "content version changed"
   facts, and a cursor it can store, so it can catch up after a restart. If the cursor is lost,
   it rebuilds from a full listing. The Drive event cursor (`db.set_event_cursor`) is the base.
   **Done** (`changes::Changes` and `changes::Fact`). The feed names no name and no revision, so
   "binding added" and "content version changed" are one fact, `Fact::Bound`, after which the
   adapter reads the node again. `Fact::Unbound` covers a trash and a delete, and `Fact::Rebuild`
   a lost cursor, a cursor Drive no longer knows, and a change to shared access. The adapter
   acknowledges each event once applied, which stores the cursor.
4. **A revision from a whole local file.** FUSE writes arrive as ranges through a handle.
   Cloud Files sees only a file that changed on disk. The queue needs an entry point that
   takes a closed local file and the revision it was based on.
   **Done** (`files::Files::commit_whole_file` with a `files::LocalBase`). The file is copied
   (reflinked where the filesystem can) into a scratch file and committed as a handle that
   wrote every byte, through the same `FilesHost::commit` a FUSE close takes: no gap fill and
   no read from Drive. The base is the revision the local copy was hydrated from, so a file
   changed on Drive since then lands as a conflict copy; while an earlier edit is still queued,
   its baseline is inherited. A file a handle writes at that moment is refused with
   `FileError::Busy`.
5. **A name policy per platform.** Drive allows names that Windows refuses: `CON`, `NUL`,
   `COM1`, trailing dots or spaces, `<>:"/\|?*`, and two names that differ only by case. Each
   such remote item needs a defined outcome: shown under an escaped name that maps back to the
   same uid, or left out and reported. Never let an edit or delete reach the wrong uid through a
   name the platform could not represent.
   **Done** (`names::Platform` and `names::Listing`). Windows names use rclone's escape:
   `<>:"/\|?*` and control characters become their full-width or picture forms, a trailing dot
   or space becomes `．` or `␠`, a device name gets a leading `‛`, and `‛` quotes any of these
   characters already in a Drive name. In a case-only group the uid that sorts first keeps the
   name; the others get `‛~` and eight hex digits from their uid before the extension. A name
   that is still too long is left out and reported. NFC and NFD spellings stay two names, as
   neither NTFS nor ext4 normalizes.
6. **The upload queue and its drain.** `files::FilesHost::commit` and the namespace host hand
   their work to the queue, but the queue, the drain that uploads it and the retry rules still
   live in `pdfs-fuse`. Until they move into `pdfs-vfs` behind a port, the Cloud Files adapter
   is tested on `headless::LocalHost`, which records commits in the store and uploads nothing.
   This has to land before step 8.
   **Moved.** The drain runs in `pdfs-vfs`: the worker loop, the access deferral and the park
   sweep (`drain::queue`), and every op it sends (`drain::trash`, `rename`, `create`,
   `revision`). `drain::DrainHost` is the port: the link (`block_on_*`, `is_online`,
   `lost_link`), the pause and the stop, the activity log, views to tell of access changes and
   removed entries, write authority, thumbnails, the remote rename calls, gap fills, and
   recovery when the queue is idle. `pdfs-fuse` only builds a `Drain` over its `Core` and
   implements the port; a test keeps it from calling `Core` from the drain directly. What a
   view asks is queued there too (`drain::commit`, `drain::enqueue`). `standalone::DriveHost`
   is a host with no daemon: it queues every change and runs drain workers against a Drive
   whose link the caller sets, so the Cloud Files adapter's tests can upload to the fake
   Drive. The Cloud Files tests run on it
   ([proton-drive-windows#3](https://github.com/narrrl/proton-drive-windows/pull/3)). A new
   item's placeholder keeps the stand-in uid its create was queued under; once the create lands,
   the adapter finds the node through the store's row for that stand-in.

## Steps

Each step ends with tests that pass on Linux and on the Windows CI runner.

| Step | What | Proof |
|---|---|---|
| 1 (done) | `pdfs-core`, `pdfs-store`, `pdfs-drive` and `pdfs-vfs` build for Windows. Linux-only parts (kernel keyring, `flock`, reflink copy, Unix modes, control socket client) are gated with honest fallbacks | `cargo test -p pdfs-vfs` passes on `windows-2025` in CI; all tests pass under Wine locally |
| 2 (done) | Name policy in `pdfs-vfs::names`: a `Platform` with Linux and Windows rules, and a reversible escape for names Windows cannot hold | Fixtures for reserved names, trailing dot or space, case-only pairs, NFC/NFD pairs and the 255-unit limit. The escape round-trips to the same uid |
| 3 (done) | The read side into `pdfs-vfs`: a `Reads` service behind a port, used by the FUSE adapter unchanged | The FUSE simulation suite and acceptance cases stay green. A headless test reads ranges across block boundaries |
| 4 (done) | Listings and sizes into `pdfs-vfs` | Same as 3, plus a headless listing of a folder with a pending create |
| 5 (done) | Change facts with a cursor, consumed by FUSE as invalidations | Headless test: a stored cursor replays the same facts after restart; a lost cursor leads to a rebuild |
| 6 (done, [proton-drive-windows#1](https://github.com/narrrl/proton-drive-windows/pull/1)) | `pdfs-cfapi` prototype: register a sync root, serve `FETCH_PLACEHOLDERS` and `FETCH_DATA` from the fake Drive | A Windows integration test lists and hydrates a file. Cancel a fetch mid-way |
| 7 (done, [proton-drive-windows#2](https://github.com/narrrl/proton-drive-windows/pull/2)) | Deletes, renames and local edits through the namespace service and the queue | The conformance scenarios run through a Cloud Files adapter, with the differences Windows needs written down per scenario |
| 7½ (done, [proton-drive-windows#3](https://github.com/narrrl/proton-drive-windows/pull/3)) | The queue and drain into `pdfs-vfs` behind a port (gap 6) | The FUSE simulation suite stays green; the Cloud Files tests upload to the fake Drive instead of `LocalHost` |
| 8 | Daemon host on Windows: service lifecycle, named-pipe control, Credential Manager, installer | Sign in, browse, open, edit and go offline on a real Windows machine |

Step 8 lands in proton-drive-windows in these parts, each tested on the `windows-2025` runner
against the fake Drive before the next:

| Part | What | Proof |
|---|---|---|
| 8a (done, [proton-drive-windows#4](https://github.com/narrrl/proton-drive-windows/pull/4)) | Remote changes into placeholders: the change facts (`changes::Changes`) become new placeholders, `CfUpdatePlaceholder` for a new name, place or revision, dehydration of a file whose revision changed, and removal of trashed items. A placeholder still on a stand-in identity gets the landed node's. Our own uploads come back as events and change nothing | A file made, edited, renamed, moved and trashed on the fake Drive shows in the sync root as Explorer would see it. An edit made in the root and uploaded is not dehydrated by its own echo |
| 8b (done, [proton-drive-windows#5](https://github.com/narrrl/proton-drive-windows/pull/5)) | Pin state: "Always keep on this device" hydrates and pins, "Free up space" dehydrates and unpins, through `CfSetPinState` and the cache's pins | Pin and unpin from another process; the file is hydrated and freed as asked |
| 8c (done, [proton-drive-windows#6](https://github.com/narrrl/proton-drive-windows/pull/6), [#262](https://github.com/narrrl/proton-drive-linux/pull/262)) | The host process `pdfs-host`: one per signed-in user, a single instance, logs under `%LOCALAPPDATA%`. Sign-in through `proton-auth-rs` with the session in the Credential Manager, the real Drive client, link state that goes offline and back | Starts in CI and asks for a sign-in when no session is stored; the single-instance claim is tested. Starting at sign-in moves to 8e. Not yet tested: a lost link that pauses the drain, and sign-in with a real account (8f) |
| 8d (done, [#263](https://github.com/narrrl/proton-drive-linux/pull/263), [proton-drive-windows#7](https://github.com/narrrl/proton-drive-windows/pull/7)) | Control over a named pipe: the control protocol of `pdfs-core` over a pipe in place of the Unix socket. `pdfs-host status`, `pin`, `unpin`, `pins` and `logout`. The host answers any other request with an error. Porting the full `pdfs` CLI waits until `pdfs-cli` no longer needs `pdfs-fuse` and `pdfs-daemon` | A Windows test pins and unpins through the pipe, and checks the status and the pin list |
| 8e (done, [proton-drive-windows#8](https://github.com/narrrl/proton-drive-windows/pull/8)) | Installer: a per-user MSI built with WiX, unsigned, under `%LOCALAPPDATA%\Programs`. `pdfs-hostw.exe` (no window) starts at sign-in through the HKCU `Run` key. The Start menu has the host and the sign-in. An uninstall stops the host (`pdfs-host stop`) and unregisters the sync root (`pdfs-host unregister`). Explorer's navigation pane entry needs package identity, so it waits for a signed sparse package | The CI `msi` job builds, installs, checks and uninstalls the MSI, and keeps it as an artifact. Unregistering a root that was really in use is checked in 8f |
| 8f | Acceptance on a real machine, and the open NTFS question under Findings | Sign in, browse, open, edit and go offline on a real Windows machine |

## Findings so far

- **Directory fsync does not exist on Windows.** `std::fs::File::open` on a folder fails there,
  so every durability barrier that synced a directory after a rename failed with `EIO`.
  `pdfs-store` now syncs files and folders through `sync_file` and `sync_dir`. On Windows,
  `sync_dir` does nothing, because NTFS records a rename in its metadata journal. **Still to
  check on a real volume:** whether a rename is durable when it returns, or whether the
  sidecar rename needs `MoveFileExW(MOVEFILE_WRITE_THROUGH)`.
- **Windows flushes only through a writable handle.** `FlushFileBuffers` needs write access, so
  `sync_file` opens the file for writing there.
- **Windows cannot remove an open file.** A test fixture whose database is still open when its
  folder is removed leaves the folder behind, and process ids repeat. The fixtures clear any
  old folder before they start.
- **`PathBuf` is 32 bytes on Windows, not 24.** That pushed `PreserveWriteError` over Clippy's
  `result_large_err` limit. Its error is boxed now.
- **The config and database locks use `File::try_lock`.** On Linux it is the same `flock` call
  as before, so an old daemon and a new one still exclude each other.
- **The GitHub `windows-2025` runner has the Cloud Files driver.** A test there registers a
  sync root, connects its callbacks, lists, hydrates and cancels, so step 6 and later run in CI.
- **Windows sends no callback for I/O by the process that connected the root.** Its own
  `read_dir` of a new root lists nothing and its own reads see placeholders as they are. The
  sync root test lists and copies through a child `cmd`, as Explorer would from outside.
- **The registered folder is already a placeholder.** `CfConvertToPlaceholder` on the sync root
  fails with `ERROR_CLOUD_FILE_INVALID_REQUEST`; with the full population policy, Windows asks
  for its children on the first listing without it.
- **Hydration asks for small ranges first.** A `copy` of a 3 MiB file asked for 4 KiB, then 4 KiB,
  then the rest of the first MiB, then one MiB at a time. The adapter answers in units of 4 KiB
  up to the end of the file, as Cloud Files requires.
- **Wine is not Windows.** Wine passes Unix paths such as `/dev/full` through to the host, so a
  test that passed under Wine failed on the Windows runner. The CI job on `windows-2025` is the
  reference.
- **Windows reports no write.** A provider hears of a delete or rename before it happens
  (`NOTIFY_DELETE`, `NOTIFY_RENAME`) and can refuse it, but an edit of a hydrated file or a new
  item only shows on disk. `pdfs-cfapi` watches the root with `ReadDirectoryChangesW` and
  settles each path once it has been quiet for 500 ms: a write takes a placeholder out of
  sync, and a new item is no placeholder at all. A file its writer still holds fails to open
  with a sharing violation and is tried again later.
- **Change records name paths as the folder was opened.** The runner's temp folder is
  `C:\Users\RUNNER~1\...`; joining change records to that short name put every path outside the
  canonical root. The watch joins them to the canonical path.
- **Where Windows answers the conformance scenarios differently.** All ten scenarios run
  through a sync root. Seven pass as on FUSE, the unlinked open file included. Three differ
  only in the error, because Win32 has no code for it: `mkdir` below a file gives
  `ERROR_PATH_NOT_FOUND` (FUSE: `ENOTDIR`), a folder moved into itself and `DeleteFile` on a
  folder give `ERROR_ACCESS_DENIED` (FUSE: `EINVAL`, `EISDIR`).
- **`FETCH_DATA` offers an optional range.** Windows names the range a reader waits for and a
  larger one it would take, often up to the end of the file. Serving up to 8 MiB of it after
  the required range saves a sequential reader most of its callbacks.
- **After a restart the tree is empty.** With full population Windows does not list a folder
  again, so the adapter knows no placeholder and refuses every change as unknown. Step 8 has to
  rebuild the tree from the database before it connects.
