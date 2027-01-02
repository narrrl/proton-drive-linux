# Testing

Three layers check the client, from fast and offline to slow and against a real account:

| Layer | Needs | Runs in CI |
|---|---|---|
| [Unit tests](#unit-tests) | Nothing | Every push and pull request |
| [Simulation runs](#simulation-runs) | `/dev/fuse` | Every push to `main` and every pull request |
| [Acceptance suite](#acceptance-suite) | Nothing for the reference run; one or two test accounts for the rest | The reference run only |

## Unit tests

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Tests sit in `#[cfg(test)]` modules next to the code. Database tests are in
`crates/pdfs-store/src/db/tests.rs`; a schema change adds one that migrates from the previous
version.

To check the migrations against a real database, point `PDFS_MIGRATE_DB` at it and run the
ignored test. It migrates a copy taken with `VACUUM INTO` and never writes the database named:

```bash
PDFS_MIGRATE_DB=~/.local/state/proton-drive-linux/cache.db \
  cargo test -p pdfs-store a_copy_of_a_real_database -- --ignored
```

## Simulation runs

The simulation runs (`crates/pdfs-fuse/src/sim/`) start real daemons with real FUSE mounts against
an in-memory Drive, `FakeDrive`. The daemon runs as in production (drain workers, sync engine,
event feed, online probe, control socket); only its Drive is fake. `FakeDrive` has the faults the
real one has: listings that lag a create, renames refused for a stale name hash, no atomic
replace, delayed and reordered events, requests that stall or lose their answer, per-request
latency, and blocks of uneven size.

A run draws a sequence of steps from a seed: syscalls through a client's mount, the link going
down and up, restarts, settles (every queue must drain within a budget), and files deleted while
the drain holds a write to them. Every syscall is checked against an in-memory model of the
filesystem as it happens. At the end every link comes up and the run checks:

1. **No loss and POSIX.** Drive's copy of each client's folder is what its model says.
2. **No false conflicts.** No conflict copy anywhere; each file has one writer.
3. **Convergence.** Each mount shows Drive's tree.
4. **Liveness.** No syscall took longer than its budget, and every queue drained once the links
   were up. A call that never returns is caught by a watchdog that writes every thread's stack to
   `stacks.txt` in the run's state directory.

| Test | Seeds |
|---|---|
| `one_client_on_a_good_link` | 12 |
| `one_client_deleting_files_as_they_upload` | 3 |
| `one_client_with_stale_hashes_and_reordered_echoes` | 6 |
| `one_client_on_a_flaky_link` | 4 |
| `one_client_on_a_slow_link` | 4 |
| `three_clients_one_writer_each` | 3 |

`sim/daemon.rs` holds scenario tests for single bugs, run the same way.

### Kill runs

The runs above stop a daemon in order. The kill runs (`sim/kill.rs`) end it with `SIGKILL`, as a crash or
the kernel's out-of-memory killer does. Their daemon is a process of its own, and their Drive is kept in a
journal on disk, so it outlives the daemon. One half of the kills comes at a random time. The other half
comes right after the nth change Drive made, before the daemon hears its answer.

Every write is synced, so a call that returned is done for good. After each kill the next daemon must show
exactly what the client's model holds. Only the call the kill interrupted may have happened or not. At the
end the queue must drain, Drive must hold the model with no conflict copy, and no staged bytes may be left.

| Test | Seeds | Kills per seed |
|---|---|---|
| `a_killed_daemon_loses_nothing_on_a_good_link` | 4 | 4 |
| `a_killed_daemon_loses_nothing_on_a_slow_link` | 2 | 3 |
| `a_daemon_killed_as_drive_makes_a_change_loses_nothing` | 40 | 1 |

The last one runs eight seeds side by side, on a slow link, and kills only on a change of Drive's. Most faults
of this kind need a lost answer and a kill close together, and a slower machine makes both more likely. For a
search, give it hundreds of seeds: 360 of them take about six minutes and found B403 to B407.

A kill can also leave the mount hung, with the interrupted call waiting on it (B393). The run then does what
the next start does about it, and notes `the mount hung until it was cleared` in its steps.

`SIGKILL` leaves what was written in the page cache, so these runs do not show what a power loss does.

```bash
PDFS_SIM_SEEDS=30 cargo test -p pdfs-fuse --lib sim::kill -- --ignored --test-threads=1
```

### Mirror runs

A folder synced in mirror mode is a plain folder, so programs change it without the daemon knowing. The
mirror runs (`sim/mirror.rs`) change the folder on disk and its copy on Drive at the same time, in rounds.
In some rounds the link is down or the daemon stopped. After each round both sides must agree, and:

- `mine/`, which only programs here write, is what the model says, and `theirs/` is what the other device made.
- In `shared/`, where both write the same files, nothing written is lost. When both wrote a file, one version
  is a conflict copy. When one side wrote and the other deleted, what was written stays.

| Test | Seeds | Rounds | Outages |
|---|---|---|---|
| `a_mirror_and_another_device_agree` | 3 | 3 | no |
| `a_mirror_catches_up_after_an_outage` | 3 | 4 | yes |

### Two computers

In the mirror runs the other device follows a script and never reacts to this daemon. These runs
(`sim/pair.rs`) have a daemon on both sides, each with a folder, database and link of its own, as after
`pdfs devices join`. Programs change both folders in rounds. In some rounds one daemon is stopped or has no
link. After each round both folders and Drive must be the same, and:

- `one/` and `two/`, which only one computer writes, are what the model says, with no conflict copy.
- In `shared/`, nothing written is lost when both computers write the same file, or one writes it while the
  other renames or deletes it.

| Test | Seeds | Rounds | Outages |
|---|---|---|---|
| `two_computers_agree` | 3 | 3 | no |
| `two_computers_agree_after_an_outage` | 3 | 4 | yes |

The tests mount FUSE, so they are ignored by default:

```bash
cargo test -p pdfs-fuse --lib sim:: -- --ignored --test-threads=1   # what CI runs, in two jobs
PDFS_SIM_SEEDS=50 cargo test -p pdfs-fuse --lib sim::run -- --ignored --test-threads=1
PDFS_SIM_SEED=7 RUST_LOG=pdfs_fuse=debug cargo test -p pdfs-fuse --lib \
  sim::run::tests::one_client_on_a_flaky_link -- --ignored --exact --nocapture
```

| Variable | Effect |
|---|---|
| `PDFS_SIM_SEEDS` | How many seeds each test runs, from 1 |
| `PDFS_SIM_SEED` | Replay one seed. A failing run prints the seed, the last steps, and where it kept its state |
| `PDFS_SIM_MEASURE` | Run `a_thousand_files_drain_as_fast_on_wifi_as_on_lan`, which times 1,000 files in 100 folders on a LAN and a Wi-Fi profile and prints the times |

A failure is a seed that can be replayed, but the daemon uses real threads, so a race may need
several replays. In CI, the `simulation` jobs upload the failed seed's steps, Drive journal and daemon logs,
along with thread stacks when the watchdog catches a hang.

## Acceptance suite

`scripts/fuse-acceptance.sh` runs `crates/pdfs-acceptance`, which checks the filesystem contract a
program sees: creation and open flags, positioned and vectored I/O, truncation and sparse files,
`mmap`, `sendfile`, `copy_file_range`, durability barriers, renames and their `renameat2` flags,
open-file lifetime, names, `readdir` under concurrent change, metadata, extended attributes,
holes, refusals of unsupported operations, concurrent I/O, and real application workloads. On top
of that come the regressions from [BUGS.md](../BUGS.md), moves between locations, recovery, shares
between two accounts, two computers of one account, injected faults, and what each case costs in requests to Drive.

> [!CAUTION]
> Every mode except `--offline-only` creates and deletes real files in Proton Drive. Run it on
> test accounts only. The suite refuses an account whose My files holds anything it did not make,
> unless you pass `--allow-nonempty`.

### Running it

```bash
scripts/fuse-acceptance.sh --offline-only                       # the reference run; no account
scripts/fuse-acceptance.sh --account-a a.env                    # test account A, every mode pairing
scripts/fuse-acceptance.sh --account-a a.env --account-b b.env  # with the share cases
scripts/fuse-acceptance.sh --account-a a.env --quick            # one pairing instead of four
```

The accounts can also come from `PDFS_ACCEPTANCE_ACCOUNT_A` and `PDFS_ACCEPTANCE_ACCOUNT_B`. Each
env file holds `username=`, `password=` and, for two-factor sign-in, `PROTON_TOTP_SECRET=`. The
suite types them into `pdfs login` and never prints or stores them; the session stays in the
instance's keyring entry, so the next run does not sign in again. When Proton asks for a CAPTCHA,
sign in once by hand with `PDFS_INSTANCE=acc-a pdfs login`.

Each account runs on an instance of its own (`acc-a` and `acc-b`, and `acc-a2` for the second computer, see
[A second account next to your own](#a-second-account-next-to-your-own)) with a `pdfs daemon` the
suite starts and stops itself, logging to `~/.cache/pdfs-acceptance/logs/run-<id>/`. Your own
daemon, session, mounts and systemd unit are never touched. The suite refuses a `pdfs` built
without `PDFS_INSTANCE`, and an instance that is signed in to another account than its env file
names.

**The reference run** always runs first, against a temporary local directory. It records the
facts each case establishes, and every target is then **compared** against those facts. A case
fails when the target differs from an ordinary filesystem, not only when it errors. A fact that
may legitimately differ (inode numbers, block counts, which optional syscalls exist) is **noted**
instead, and listed under the target's `accepted` line. The choice is made in the case body
(`ctx.record` or `ctx.note`), so the accepted differences are visible where they are accepted.

**An account run**:

1. Runs the reference.
2. Signs in and starts the daemons, and finishes the cleanup of an earlier run that died.
3. With account B: B makes a viewer, an editor and a third folder, shares them with A, and A
   accepts the invitations.
4. Runs the contract in a new `pdfs-acceptance-<id>` folder in A's My files.
5. With account B: runs the share cases in the editor folder.
6. Registers two sync folders and runs the contract and the move cases in every pairing of
   on-demand and mirror. Before a folder switches to on-demand, a new file is written into it;
   once mounted, the file must be listed with its bytes (B86). In every pairing each folder must
   still hold the file written into it at setup.
7. Registers a third sync folder for the recovery cases: Sync From Scratch must change nothing
   that already matched, and a mirror folder whose local files are all gone must still switch to
   on-demand, with every file intact on Drive (B255).
8. Starts a second computer of account A, an instance of its own (`acc-a2`), which joins the first
   one's backup with `pdfs devices join` and syncs one of its folders. New files, edits, renames and
   deletions have to reach the other computer by themselves, both ways. Edits of one file on both are
   both kept, and a folder added later is offered to the other computer, not synced by itself.
9. Removes everything it made, on both accounts, and reports `cleanup`. A run that leaves
   anything behind fails.

Cleanup finds remote folders by uid, never by name. It removes each sync folder with
`sync rm --delete-remote`, trashes the My files folders, deletes them from the trash for good, and
checks that a fresh trash listing no longer shows them. Queued ops that still name one of its
folders count as left behind.

Each run writes what it is about to create to
`~/.cache/pdfs-acceptance/<instance>/run-<id>/manifest.json` first and holds a lock on that
directory. A later run finishes the cleanup of a run that died, and removes stray
`pdfs-acceptance-<32 hex>` folders no live run claims: in My files (older than
`PDFS_ACCEPTANCE_REAP_AGE`, default one hour), among the sync folders, and in the trash.

**`--legacy`** runs the old Python runner, `scripts/fuse-acceptance.py`, with its own options
(`--account` on the signed-in account, `--live`, `--managed-live`). It stays for one release
cycle and is then removed.

### Reading the output

A run opens with the `pdfs` binary and version, the limits, the options and where the logs go.
Each target then names its root, the storage behind it, the daemon and the number of cases,
followed by one line per case:

```
==> My files /home/you/ProtonDrive-acc-a
  -> root      /home/you/ProtonDrive-acc-a/pdfs-acceptance-…
  -> storage   FUSE mount /home/you/ProtonDrive-acc-a (fuse.protondrive)
  -> daemon    test@proton.me, instance acc-a, online, 0 queued ops
  -> cases     59 of 59
  [ 1/59] creation and open flags .................................. ok       0.41s
  …
  -> reference matches the ordinary filesystem in 43 compared observations
  -> result    58 passed, 1 skipped in 11m02s
```

A case ends as `ok`, `FAIL`, `TIMEOUT`, `skip` (it does not apply to the target), or `known` (an
`open B<n>` case reproduced a bug that is still open). Dimmed lines under a case hold its details.
A failed `regression B<n>` case points to its entry in [BUGS.md](../BUGS.md).

The run ends with a table of every target, the report paths, the slowest cases, the cases that
made the most Drive calls, cases over `--budget`, the comparison with `--baseline`, known issues
that still reproduce, errors the daemons logged, and each failure. The last line is `PASS:` or
`FAIL:` with the totals. Colour is used only on a terminal and never with `NO_COLOR` set.

### What the cases cover

Besides the syscall contract:

- **Block boundaries.** Files from 0 bytes to two 4 MiB blocks plus 3 bytes, every size next to a
  boundary, and overwrites that grow, shrink and reshape them.
- **Unusual names.** 255 bytes, NFC and NFD forms of the same text, newline, tab, emoji,
  characters Windows forbids, leading and trailing spaces, a case-only rename.
- **A deep tree and a wide folder.** 24 levels renamed at the top; 128 entries created
  concurrently, unlinked concurrently, then removed.
- **Rename patterns.** Swaps, chains, log rotation, replacing a file under an open reader, the
  `EISDIR`, `ENOTDIR` and `ENOENT` refusals.
- **Handle coherency.** Unsaved writes seen by a second handle, two `O_APPEND` writers, 30 rewrite
  generations, a truncate under a reader.
- **Throughput.** 64 MiB written and read, 1 MiB in 4 KiB writes, metadata on 100 files. The case
  fails below `PDFS_ACCEPTANCE_MIN_MIBPS` (default 10) or `PDFS_ACCEPTANCE_MIN_OPS` (default 20
  operations per second, 3 on a FUSE mount). `0` turns a floor off.
- **Operations the filesystem does not implement.** `git`, `rsync`, `cp -a`, `tar` and installers
  probe for symlinks, hard links, FIFOs, device nodes, locks, `O_DIRECT` and `SEEK_HOLE`. Each must
  work or be refused cleanly: a known errno, never `EIO`, never a hang.
- **Moves between locations.** Trees moved between two sync folders in both directions, several
  sources in one `pdfs move`, and a tree through My files and out again. The refusals must move
  nothing and lose nothing: a name already taken, a folder into itself, a mirrored source holding
  something Drive lacks, a file still open for writing.
- **`copy_file_range`.** A 17 MiB copy that takes several calls, copies into the middle of a file
  and past its end, a short copy at the source's end, and a copy from a file whose writes are not
  released yet.
- **Copies, sizes and links on Drive** (My files only). `pdfs copy` of a tree and of a file beside
  itself, with nothing queued; the refusal while a file has writes Drive lacks, and never the
  version before a save (B256). `pdfs du` counts every item below a folder, trash included.
  `pdfs public-link update` keeps the URL and every option it was not asked to change.
- **The trash and versions.** A file removed through the mount is in the trash, `pdfs restore`
  puts it back byte for byte, and `pdfs delete-forever` takes it out for good. `pdfs versions
  list` shows two revisions, and restoring the earlier one makes it the content again.
- **The CLI.** `pdfs` into a closed pipe exits 0 with nothing on stderr; `pdfs mkdir`, `rename`
  and `rm` by local path, and their refusals.
- **Shares** (with account B). The viewer folder is read-only and a refused write queues nothing
  (B34); the editor folder takes writes (B34b); `Shared with me/` behaves like a directory. In the
  editor folder: A's edit reaches B byte for byte, B's write shows up in A's mount, a rename by B
  does not break A's open handle, edits from both accounts while A's sync is paused leave exactly
  one conflict copy and lose neither, and a share B revokes leaves A's mount with nothing queued.
- **Faults.** The daemon is frozen with `SIGSTOP` for 40 s, past the SDK's 30 s request timeout,
  so the requests in flight come back as lost answers. A write right after an upload whose answer
  was lost is no conflict copy (B320), and a write made while the daemon was frozen lands once it
  thaws. The daemon is
  also killed six times with `SIGKILL`, ever later into rounds of saves, renames and deletes around a
  large upload. After each restart, and once everything is uploaded, the folder must hold what was synced
  and no conflict copy (B384 to B386).
- **Changes in quick succession.** Files that swap names, a folder moved into a new one of its name, a file moved out
  of a folder that is then deleted, names used again, and saves by rename. Each is made in an ordinary folder first.
  The mount must end the same, here and read back from Drive, with the changes queued while sync is paused, with
  uploads running, and with the daemon killed right after them (B386, B404, B412, B419, B424).
- **Synced folders on Drive.** A file that became a folder, and the other way round, is downloaded again to see
  what Drive holds (B391). A deleted folder is one item in the trash and comes back with its files (B416).
- **Performance.** One edit from the write to its revision on Drive, 50 small files from the
  writes to all uploaded, and files that are not on this device, from the open to the first and
  the last byte. That case evicts a 64 KiB file and an 8 MiB one by pinning and unpinning their
  folder; each read then opens its revision on Drive once.

### Requests and timing

Every case on a live target is bracketed by `pdfs diagnostics`. The JSON report keeps, per case,
the Drive calls by kind with their count, errors and time, the uploads by path (`small` or
`blocks`), the daemon's CPU time and its resident memory, for the account the suite runs as and,
in the share cases, for the peer (`peer_*`).

Request counts are stable from run to run, so they have hard budgets:
`crates/pdfs-acceptance/budgets.json` names, per case, the most calls of a kind (`*` for all of
them) and how many may fail. A case over its budget fails. Calibrate a budget from a passing run's
report: its count plus about 20 percent. `--budgets PATH` uses another file.

Wall time and CPU vary with the link, so they only warn: `--baseline earlier.json` compares each
case with the same case of an earlier report (also one the Python runner wrote) and lists those
more than `--warn-ratio` (default 1.5) slower. Keep each release's report, as
`pdfs-<version>.json`, to compare the next release with.

### Regressions and open bugs

A case named `regression B<n>` reproduces an entry of [BUGS.md](../BUGS.md) so it stays fixed. Most
need a live mount and a reachable daemon, and are skipped without one. `--list` prints every case
and where it runs.

A regression case checks the outcome **on Drive**, so it waits for the queue first. Reading back
through the mount proves nothing: the local caches return the bytes just written whether or not
they reached Drive. A write is queued when the kernel releases the file, after `close(2)` has
returned, so a case that reads `pdfs sync queue` right after writing waits for the ops it expects.

A case named `open B<n>` checks a bug that is still open. While it reproduces, it returns
`Known`, and the case ends as `known`: listed at the end, but not a failure. When it passes, the
bug is fixed: rename the case to `regression B<n>` and make it fail with `check!`. No case is
open at the moment.

### Timeouts and hung mounts

Each case runs on a thread of its own with a limit (`--timeout`, default 180 s, or
`PDFS_ACCEPTANCE_TIMEOUT`). A case past it is reported as `TIMEOUT`, and the daemon's thread
stacks are written next to its log (with `eu-stack` or `gdb`, when installed). The run then checks
whether the target still answers a listing within 20 s. If it does, the target goes on; if not,
its remaining cases are not run. Cases that make many round trips by design get a multiple of the
limit.

| Option | Effect |
|---|---|
| `--report-json PATH` | Every result, observation and per-case metric. Attach it to a bug report |
| `--report-junit PATH` | JUnit XML. `known` is reported as skipped |
| `--baseline PATH`, `--warn-ratio N` | Compare times and CPU with an earlier report; warns only |
| `--budgets PATH` | Request budgets instead of the built-in `budgets.json` |
| `--budget SECONDS` | Lists cases that pass but take longer (`PDFS_ACCEPTANCE_BUDGET`) |
| `--journal-check` | Fails the run if a daemon logged an error or a panic during it, or the warnings "queued write conflicts; keeping a conflict copy", "a fuse worker has held the same job for a long time" and "re-interned an authority missing from the local tree". A conflict a case makes on purpose (its file is named `intended-conflict-…`) and a `Failed to send FUSE reply: No such file or directory` during a stop do not count |
| `--durability` | Restarts A's daemon mid-suite and checks the bytes written before it |
| `--no-sync-folders` | My files and shares only: no mode pairings, moves, recovery or second computer |
| `--allow-nonempty` | Run on an account that holds more than the suite's folders |
| `--fail-fast` | Stops at the first failure |
| `--list` | Prints every case and where it runs |

### Selecting cases

`--only TEXT` (or `PDFS_ACCEPTANCE_ONLY`) runs the cases whose name contains the text, ignoring
case. Separate several with commas (`--only B116,B117`). A filter that matches no case at all
fails, as the typo it is. A release run leaves it unset.

| Variable | Effect |
|---|---|
| `PDFS_ACCEPTANCE_PDFS` | The `pdfs` binary to use, for example `target/debug/pdfs` (`--pdfs`) |
| `PDFS_ACCEPTANCE_SYNC_TIMEOUT` | Seconds a queue drain or a sync pass may take (`--sync-timeout`) |
| `PDFS_ACCEPTANCE_REAP_AGE` | Age in seconds after which a stray `pdfs-acceptance-*` folder is removed (default 3600) |
| `PDFS_ACCEPTANCE_MIN_MIBPS`, `PDFS_ACCEPTANCE_MIN_OPS` | Throughput floors |

## A second account next to your own

`PDFS_INSTANCE=<name>` runs the client as a separate instance. The name is 1 to 32 lowercase
letters, digits or `-`. Everything that keeps an account apart gets the name as a suffix:

- the config, state and cache directories (`~/.config/proton-drive-linux-<name>` and so on),
  and with them the database, the control socket and the machine id
- the Secret Service entry and the kernel keys
- the default mountpoint, `~/ProtonDrive-<name>`

The systemd unit runs only the default instance. With an instance set, `pdfs login` does not
restart it; start that instance's daemon by hand:

```bash
PDFS_INSTANCE=test pdfs login
PDFS_INSTANCE=test pdfs daemon
```

### The one-edit benchmark

`scripts/live-bench.py` times a single edit in a synced folder against a real account, on its own
instance (`bench` by default). For each tree size it attaches a new folder in My files, waits for
the first sync, edits one file and reports:

- debounce: the write until the sync pass starts
- the pass, by stage and by call to Drive, from `pdfs diagnostics`
- verify: the end of the pass until `pdfs versions list` shows the new revision

Then it detaches the folder and moves it to the trash.

```bash
scripts/live-bench.py --account-env path/to/.env --pdfs target/debug/pdfs --sizes 20,500
```

The env file holds `username=`, `password=` and, for two-factor sign-in, `PROTON_TOTP_SECRET=`.
The script types them into `pdfs login` and never prints them. The session stays in the
instance's keyring entry so the next run does not sign in again; `--logout` forgets it. When
Proton asks for a CAPTCHA, sign in once by hand with `PDFS_INSTANCE=bench pdfs login`.

The script refuses a `pdfs` built without `PDFS_INSTANCE`, which would act on your own account.
A new folder's first sync uploads about two small files a second (eight at a time), so with a
500-file tree the edit is timed a few minutes in. A run that is cut short leaves its folder behind;
the next run removes it.

### The small-file benchmark

`--scenario small` times many small files instead, the case that the API's one-request small
upload is for. For each tree size (200 by default) it makes files of `--small-size` random bytes
(4096 by default), plus `--images` noise PNGs that get thumbnails (10 by default). It then:

- times the first sync, until every file is uploaded and the folder is quiet
- rewrites `--edits` of the files at once (50 by default) and times until all are uploaded again

For each phase it reports wall time, files per second, the daemon's CPU time, and the requests
the daemon sent. The requests are API calls by method, plus storage uploads. It counts them from
the SDK's telemetry: the daemon runs with `RUST_LOG=info,pgp=error,proton_sdk::telemetry=debug`,
and its log goes to the work directory. If the SDK tags each request with its endpoint, the JSON
output also counts requests per endpoint.

```bash
scripts/live-bench.py --account-env path/to/.env --pdfs target/release/pdfs --scenario small \
  --json small.json
```

Wall time varies by 2x between runs against the live service. Compare medians of three runs,
and treat the request counts as the stable measure.

## Before a release

1. The quality gates and the simulation runs pass in CI.
2. A full account run with `--journal-check` passes on two test accounts, compared with the last
   release's report:
   `scripts/fuse-acceptance.sh --account-a a.env --account-b b.env --journal-check --durability
   --report-json pdfs-<version>.json --baseline pdfs-<previous>.json`.
3. Fixes marked *unverified* in [BUGS.md](../BUGS.md) that a run now covers are marked verified.

What no automated run covers yet is listed under
[Verification still owed](roadmap.md#verification-still-owed).

### By hand in the app

The suite drives the CLI, not the app. Before a release that changes one of these screens, check
it by hand on a test account:

1. **Make a Copy** on a file in My files: the copy appears beside it with ` (1)`, and opens with
   the same content. **Copy To…** a folder into another folder: the whole tree arrives.
2. Make a Copy on a file that is still open in an editor with unsaved changes: the app refuses,
   and no copy appears.
3. **Details** of a folder: **Size on Proton Drive** shows a size and an item count, and its
   tooltip says items in the trash are counted. Details of a file still shows **Size**.
4. **Share → Link settings** on a link with a password: change **Link role**. The link in the
   dialog stays the same, and **Remove the password** is still offered. Then remove the password
   and pick an expiry under **Expires**: the link row shows when it expires.
5. **Sync From Scratch…** on a mirror folder: after the pass, the folder holds the same files and
   no conflict copies.
6. Each of the above in a second language (`LANGUAGE=de pdfs-app`): no English left.
