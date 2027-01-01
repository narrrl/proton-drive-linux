# Troubleshooting

Start with `pdfs diagnose`, then find your symptom below. If nothing here helps,
[open an issue](https://github.com/narrrl/proton-drive-linux/issues/new/choose) with the
information listed under [Reporting a problem](#reporting-a-problem).

- [First checks](#first-checks)
- [Signing in](#signing-in)
- [The Proton Drive folder](#the-proton-drive-folder)
- [Uploads and sync](#uploads-and-sync)
- [Disk space](#disk-space)
- [Desktop integration](#desktop-integration)
- [Start over with a clean local state](#start-over-with-a-clean-local-state)
- [Reporting a problem](#reporting-a-problem)

## First checks

### `pdfs diagnose`

Checks the installation and prints a report. It does not need the service, because the state
worth diagnosing is often the one where the service will not start.

When you are signed in but the service does not answer, it also asks Proton which of your keys
open, under **Keys**: each account key, each address key, and the address key your My Files
share is encrypted to. A key that does not open is named with the key it depends on. The section
shows key IDs, which are not secret, so you can post it in an issue.

```console
$ pdfs diagnose
Paths
[ok  ]   state dir: /home/you/.local/state/proton-drive-linux
[ok  ]   cache dir: /home/you/.cache/proton-drive-linux
[ok  ]   state dir writable: write and fsync succeeded
[ok  ]   database: /home/you/.local/state/proton-drive-linux/cache.db (473.1 MiB)

FUSE
[ok  ]   /dev/fuse: /dev/fuse
[ok  ]   unmount helper: fusermount3 or fusermount on PATH

Account
[ok  ]   keyring session: you@proton.me

Daemon
[ok  ]   control socket: /home/you/.local/state/proton-drive-linux/control.sock
[ok  ]   daemon responding
[ok  ]   active mount: /home/you/ProtonDrive (fuse.protondrive)
[ok  ]   network: online
[ok  ]   queued writes: none
[ok  ]   database integrity: SQLite integrity_check passed
[ok  ]   configured mountpoint: /home/you/ProtonDrive

No problems found.
```

It exits non-zero when a check fails, so it also works in a health-check script.

### Logs

```bash
journalctl --user -u proton-drive.service -f           # follow the service
journalctl --user -u proton-drive.service -b -p warning  # warnings since boot
```

For more detail, raise the log level with a drop-in (see
[Configuration](../reference/configuration.md#the-systemd-service)) and restart the service.

### Service state

```bash
systemctl --user status proton-drive.service
pdfs status
```

## Signing in

### Proton is asking for a CAPTCHA

Proton wants to check that you are human, usually on a VPN or an unfamiliar network. The app
shows the page in its own window. `pdfs login` prints the page's address instead: open it in your
browser, complete it, then press Enter.

### "Verify in Your Browser"

WebKit, which shows the CAPTCHA page in the app, could not start its sandbox. Hardened systems
such as secureblue keep its bubblewrap away from the journal socket. The log then shows
`bwrap: Can't get type of source /run/systemd/journal/socket: Permission denied` and
`Failed to fully launch dbus-proxy`.

1. Choose **Open Verification Page** and complete the page in your browser.
2. Choose **Continue**.

If that sign-in is refused too, check that `bwrap` and `xdg-dbus-proxy` are installed. As a last
resort, quit the app and sign in once with the sandbox switched off for this one run:

```bash
WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 pdfs-app
```

The page then runs without WebKit's isolation, so use this only for the sign-in. The stored
session keeps working without it. Signing in from your usual network, without a VPN, often avoids
the CAPTCHA in the first place.

### "This version of the app is no longer supported" or sign-in code 2028

For code 2028, pause before trying again. Proton does not give the client an expiry time.
If the block persists, check whether you can sign in at [Drive on the web](https://drive.proton.me)
and mention the code, client version and web sign-in result when contacting Proton support.

If an older client only says to update, look for the `proton api request failed` line in
`RUST_LOG=debug pdfs login`. Code 5003 means Proton no longer accepts that app version.

### Sign-in works but is forgotten after a restart

No Secret Service provider is running, or its keyring is locked. Install and unlock GNOME
Keyring, KWallet or KeePassXC (with Secret Service turned on). `pdfs diagnose` then shows
`keyring session` as failing.

When the app finds a saved sign-in it cannot read, it says so above the sign-in form, and opens
by itself once the keyring is unlocked. You do not have to sign in again.

### Asked for the mailbox password after every reboot

The account has a separate mailbox password (two-password mode). Such accounts are locked by
default: the unlock lasts until you log out or restart. To stay unlocked, turn on **Keep unlocked
on this computer** in the unlock dialog, or run `pdfs unlock --remember`. Either one stores the
unlock in the system keyring. The [security model](../reference/security.md) explains what that trades
away.

## The Proton Drive folder

> [!TIP]
> When the service hangs, any program that touches the Proton Drive folder can hang with it,
> including `ls` and your shell's prompt. Put `timeout 5` in front of commands you try.

### `Transport endpoint is not connected`

The service stopped without unmounting. Unmount and restart:

```bash
fusermount3 -uz ~/ProtonDrive
systemctl --user restart proton-drive.service
```

### My files does not open: the folder is not empty

The app says **Your Proton Drive Folder Isn't Empty**, and `pdfs diagnose` reports
`mount: failing … is not empty`. The folder chosen for My files has files in it, and the service
does not open My files over them: they would be hidden, and not uploaded, for as long as the
service runs.

Move the files out of the folder, or choose another folder in **Preferences → General →
Location**. The service tries again on its own and opens once the folder is empty. To put the
files on Proton Drive, copy them into My files once it is open.

Files saved into `~/ProtonDrive` while the service was stopped are in the same place: in the
local folder, not on Proton Drive.

### The folder is empty or missing

Check that the service runs and is signed in, with `pdfs status`. The service waits for a stored
session before it shows your files.

### `fetch My Files root: … failed to decrypt: missing key` in the log

If Drive on the web opens your files, run `pdfs diagnose` and check the **Keys** section.
A missing address key can prevent My Files from opening even when sign-in succeeded. On a
cold start with no cached root the daemon waits for key recovery. After recovering your keys,
choose **Retry** in the app or run `systemctl --user restart proton-drive.service`. If it still
fails, include the client version and the redacted Keys findings in your report.

If the web app also shows locked files after a password reset, Proton locks the
files that were encrypted with the old keys. Since 3.4.1 the client then starts a new, empty My
files. Your old files are still there, locked: open [drive.proton.me](https://drive.proton.me) and
restore them with your previous password. If your files are not locked and the error stays, run
`pdfs diagnose` and post its **Keys** section in an issue.

### Everything in the folder hangs

Find out what the service is doing, then restart it:

```bash
timeout 10 pdfs diagnostics
systemctl --user restart proton-drive.service
```

The service restarts by itself when it stops answering for two minutes. Attach the
`pdfs diagnostics` output to a bug report; it shows which part is stuck.

### Saving or creating files in the folder is slow

`pdfs diagnostics` keeps two tallies since the service started:

```
mount requests on the worker pool since start:
  create           100 times, served     1s in total,   88ms at most; queued    9ms,    1ms at most
database writes since start, by the line that took the connection:
  ops.rs:629: 101 times, held 778ms in total, 23ms at most; waited 22ms, 9ms at most
```

- **Mount requests** that a program waits on, by kind. `served` is the time the service spent
  on them, `queued` the time they waited for a free worker. Both small while the program still
  waits a long time means the time goes elsewhere, often to the request before it.
- **Database writes**, by the line in the source that took the database's one write connection.
  Every create, rename and upload waits for it, so a large `held … at most` on one line is the
  usual cause of an occasional slow save. A line with `(holding it for …)` holds it right now.

### A change made on another device does not show up

Changes from other devices normally arrive within seconds. To fetch a folder again at once:

```bash
pdfs refresh Documents
```

### "Permission denied" when writing

The item is in a share where you are a viewer, or directly under `Shared with me/`, which is
read-only. Check your role with `pdfs shared-with-me`.

### `ln` or another program fails with "Operation not permitted"

Proton Drive cannot store symbolic links, hard links, device files or FIFOs, so creating one fails
at once. This is on purpose. For projects that need them, use a
[synced folder](synced-folders.md) and exclude those paths.

## Uploads and sync

### A change shows here but not on other devices

Changes are recorded on this computer first and sent from a queue. List what is still waiting,
and what needs you:

```bash
pdfs sync queue
pdfs sync issues
```

The app shows the same on **Sync → Overview**. A change waits while the service is offline or
sync is paused (`pdfs status`), and waits longer after each failure. To retry at once:

```bash
pdfs sync retry           # every failed change
pdfs sync retry 42        # one change
```

A change Proton Drive refuses (storage full, access taken away, folder gone) is listed by
`pdfs sync issues` with what to do. It stays queued until you fix the cause or drop it. Dropping
it undoes it here, so save a file's content first if you want to keep it:

```bash
pdfs sync export 42 ~/Desktop/
pdfs sync discard 42
```

[Changes waiting for Proton Drive](synced-folders.md#changes-waiting-for-proton-drive) explains
the choices.

### A file in a synced folder does not upload

Check that:

- it is not excluded by `.pdfsignore` or `ignore_patterns`;
- no program still holds it open for writing (such files wait until closed);
- sync is not paused (`pdfs status`, or the tray);
- the folder shows no error on **Sync → Folders**.

`pdfs sync now` starts a sync pass at once.

### A synced folder stays in error and nothing downloads

The log says `M of the N synced paths are missing locally; refusing to trash them on Drive`.
The folder synced before, and now all or half of its files are gone from this computer:
everything, or half of a folder with 20 or more files and folders. Files that were only moved or
renamed do not count. The sync stops so that it does not delete them on Proton Drive too. Check that the folder is the right
one and that its disk is mounted. To get the files back, choose **Sync From Scratch…** in the
folder's menu on **Sync → Folders**, or run:

```bash
pdfs sync list            # find the folder's ID
pdfs sync reset 1
```

This downloads what Proton Drive has and uploads what only this computer has. Nothing is deleted.

If you deleted the files on purpose, choose **Confirm Deletion…** in the folder's menu, or run
`pdfs sync confirm-deletions 1`. It says how many files and folders are missing and asks before it
moves them to the trash on Proton Drive. When the files are gone from Proton Drive instead, the same
choice deletes them from this computer, and they do not go to a trash here.

### A synced folder takes hours, or never finishes

Every pass over a synced folder leaves a trace of where its time went. `pdfs diagnostics` shows
the running pass and the last pass over each folder (one line each, wrapped here):

```
sync engine: pass on folder 2 for 2h14m, last progress 0s ago
  folder 2 pass (running, 2h14m): baseline 3.1s, local walk 41m05s, remote walk 1h32m;
    list children 1200x/4m10s (max 3.0s), read nodes 1200x/12m40s (max 4.2s),
    read nodes full 1100x/1h15m (max 9.8s); local entries 493000, remote folders 1200,
    nodes 310000, nodes full 290000, revisions recorded 290000; slowest listing "Fotos/2019" 9.8s
```

The journal has the same line as `sync: pass trace` when a pass ends, is cut short or takes longer
than 30 seconds:

```bash
journalctl --user -u proton-drive.service | grep 'sync: pass trace'
```

What the parts mean:

- **Stages:** `local walk` reads this computer's copy, `remote walk` lists Proton Drive, `plan`
  decides what to do with each path, `apply` uploads, downloads and creates folders, and `cleanup`
  removes deleted folders. `lock wait` is time spent waiting for a mode switch or a move to finish.
- **`read nodes full`** unlocks one key per file, to read a size that changed or was never
  recorded. A high count here on a folder that has not changed is the slow case from B294. Each
  pass records what it read, so the count falls on the next pass even if this one is cut short.
- **`slowest listing`** names the folder on Proton Drive that took longest to list.
- **`admission wait`** is the time uploads, downloads and folder creations spent waiting for
  their turn before they started. The service runs at most 8 of them at once. A large
  `admission wait` next to a small `upload` total means the work queued inside the service and
  did not wait on Proton Drive. The `admission of background steps` lines in `pdfs diagnostics`
  show how many steps run and wait right now, and how long the oldest one has waited.
- **`reused`** and **`dirty folders`:** once a pass has listed the whole folder on Proton Drive,
  later passes start from that listing (`reused` paths) and list only the folders Proton Drive
  reported a change in (`dirty folders`). A pass with no `reused` count listed everything. That
  happens on the first pass, once a day, and after the daemon lost track of Proton Drive's
  changes. **`resumed`** counts the paths a pass took from a listing that a restart cut short.

- **`unproven deletions`** counts deletions a pass planned for a path it had not proven gone,
  and so did not make. It should never appear. If it does, the folder shows an error, the path
  stays on both sides, and the journal has a `sync: not deleting a path whose absence is not
  proven` line for each one; please report it with those lines.
- **`local dirty`** counts the places on disk the filesystem watcher reported changed since the
  last pass. **`local dirty untrusted`** is 1 when the watch was not live the whole time since
  then: after a start, a watch that failed, or an overflowed event queue. **`missed local
  changes`** counts changes the pass found on disk that a trusted watch did not report. It
  should stay at zero; the journal then has a `sync: the local dirty set missed changes the walk
  found` line naming the first one. **`local reused`** counts the paths on disk a pass took from
  the last pass's walk instead of walking the folder again: it then read only what the watcher
  reported. A pass with no `local reused` count walked the whole folder. That happens on the
  first pass, at least once an hour, after the pass before it changed files on disk itself,
  and after anything that breaks trust in the watch. Only those passes count `missed local
  changes`.
  A `sync: root state` line in the journal says when a folder's state changes, for example
  `from=following to=auditing (local: Overflow)`: the side named is walked in full by the next
  pass, which takes the folder back to `following`.
  **`unsure resent`** counts effects sent again that a daemon stopped before it heard back
  from; the apply step checks whether each already landed before it sends it. **`retried`**
  counts effects sent again after a failure, and **`superseded`** counts unsettled effects of
  earlier passes that were no longer needed. A `sync: an effect keeps failing` line names an
  upload, download, folder or deletion that failed five times in a row.
  The `sync effects not settled` lines in `pdfs diagnostics` list the oldest of these effects
  now, one per line, for example
  `folder 2 trash Old/report.pdf: retry, sent 3 times, 12m4s ago (timed out)`. `issued` means
  sent and waiting for an answer, `unsure` means a stopped daemon sent it and the next pass has
  not looked yet, and `retry` or `blocked` means it failed.

Please include these lines when you report a slow folder.

### Files named `(sync-conflict …)` appeared

The file changed in two places at once. Nothing was lost. See
[Conflicts](synced-folders.md#conflicts) to pick a version.

### Photos show the wrong date after a Google Takeout import

Run `pdfs redate-photos --dry-run`. See
[Fixing photos filed under the wrong date](photos.md#fixing-photos-filed-under-the-wrong-date).

## Disk space

| What | Check | Reduce |
|---|---|---|
| Cache of opened files | `pdfs cache inspect` | Lower **Preferences → Storage → Cache size limit**, or `pdfs cache clear` |
| Available-offline files | `pdfs pins` | `pdfs unpin PATH` |
| Metadata database | `pdfs cache inspect` (reclaimable) | `pdfs cache vacuum` |
| Synced folders | `pdfs sync list` | Switch large folders to online only: `pdfs sync mode ID ondemand` |

`pdfs cache vacuum` locks the database while it runs, and needs free space for a second copy of
it.

## Desktop integration

### No tray icon on GNOME

Install and turn on the
[AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)
extension. Other desktops show the icon without help. If you hid it from its own menu, turn it
back on under **Preferences → General → Appearance**.

### The search launcher does nothing

`pdfs-prompt` needs the service. Run it from a terminal to see its error. For `--fzf`, install
`fzf` and a supported terminal.

### The app shows "Not responding"

The service runs but does not answer within five seconds. See
[Everything in the folder hangs](#everything-in-the-folder-hangs).

## Start over with a clean local state

This removes the local database and cache, so they are built again from Proton Drive. It fixes a
damaged database, and it is the only way to go back to an older release.

> [!WARNING]
> Content in `staging/` and `recovery/` has not reached Proton Drive yet. Deleting it loses those
> changes for good. Wait until `pdfs sync queue` is empty.

```bash
pdfs sync queue                                   # must list nothing
systemctl --user stop proton-drive.service
mv ~/.local/state/proton-drive-linux ~/.local/state/proton-drive-linux.bak
mv ~/.cache/proton-drive-linux ~/.cache/proton-drive-linux.bak
systemctl --user start proton-drive.service
```

Your session is in the keyring and your settings in `~/.config`, so you stay signed in. Synced
folders are not attached again by themselves. Restore them with `pdfs sync restore`, as described
in [Recovery](recovery.md#2-restore-your-synced-folders). Delete the `.bak` directories once
everything is back.

## Reporting a problem

Include:

- `pdfs --version`, your distribution and desktop;
- the output of `pdfs diagnose`;
- relevant log lines from `journalctl --user -u proton-drive.service`;
- for a hang, the output of `timeout 10 pdfs diagnostics`;
- the steps that make it happen.

Logs contain file names. Remove anything private before posting. Report security problems
privately, as described in [SECURITY.md](../../SECURITY.md).
