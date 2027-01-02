# Synced folders

A synced folder is an ordinary folder on this computer, for example `~/Documents`, that is backed
up to Proton Drive and kept in step with it. This page covers adding one, what to do with files
that should not be backed up, changes that are still waiting to upload, conflicts, and pausing.

- [Add a folder](#add-a-folder)
- [Attach an existing My files folder](#attach-an-existing-my-files-folder)
- [Synced or online only](#synced-or-online-only)
- [Move files between synced folders and My files](#move-files-between-synced-folders-and-my-files)
- [Stop syncing a folder](#stop-syncing-a-folder)
- [Excluding files with `.pdfsignore`](#excluding-files-with-pdfsignore)
- [Changes waiting for Proton Drive](#changes-waiting-for-proton-drive)
- [Conflicts](#conflicts)
- [Pausing and limiting sync](#pausing-and-limiting-sync)

![Synced folders in the app](../../images/sync.png)

## Add a folder

- **In the app:** open **Computers** and choose **Add Folder to Sync**.
- **From a terminal:** `pdfs sync add ~/Documents`

The folder is backed up under this computer's name. It shows on the **Computers** page of the app
and in the Proton Drive web app.

From then on, changes go both ways:

- A file you change here uploads a few seconds after the program closes it. A file that a
  program still holds open for writing waits until it is closed.
- A file changed somewhere else downloads on the next sync pass.

**Sync → Folders** in the app, and `pdfs sync list`, show every synced folder and its state.

To sync the same folders on two computers, see [Syncing several computers](computers.md#syncing-several-computers).

## Synced or online only

A synced folder normally keeps a full copy on this computer. You can switch it to **Online
only**: the files stay visible in the same place, but take no disk space until you open them, the
same as in `~/ProtonDrive`.

- **In the app:** use the **Synced / Online only** switch on the folder's card.
- **From a terminal:** `pdfs sync mode ID ondemand`, and `pdfs sync mode ID mirror` to switch
  back. `pdfs sync list` shows the ID.

The switch waits until everything in the folder is on Proton Drive. It refuses while the folder
holds something that never goes there, such as an excluded `.git/` folder, a symbolic link, or a
folder you may not read. The message names what is in the way.

`pdfs locations` lists every place on this computer the Proton Drive service uses.

## Move files between synced folders and My files

`~/ProtonDrive`, each online-only folder and each synced folder are separate places for your
system. Moving a file between them with `mv` or a file manager copies and then deletes: every file
is downloaded, uploaded again, and the original goes to the Trash.

Use **Move to…** in the app or `pdfs move` instead. The move happens on Proton Drive and takes
seconds, whatever the size:

```sh
pdfs move ~/Documents/Scans ~/ProtonDrive/Archive
pdfs move ~/Documents/a.pdf ~/Documents/b.pdf ~/ProtonDrive/Archive
```

The last path is the destination folder. Everything before it moves there.

A move out of a synced folder waits until its files are on Proton Drive. A file that is still
uploading, has changes that are not uploaded yet, or is excluded by `.pdfsignore` stops the move,
and the message names it. Files you already opened in an online-only folder are not downloaded
again when they move into a synced one.

## Stop syncing a folder

**Stop Syncing** in the app, or `pdfs sync rm ID`, keeps both the local files and the copy on
Proton Drive. To delete the copy on Proton Drive as well, tick **Also delete from Proton Drive**,
or add `--delete-remote`. Attached My files folders always keep the cloud copy;
`--delete-remote` is refused for them.

## Sync a folder from scratch

**Sync From Scratch…** in the folder's menu, or `pdfs sync reset ID`, makes this computer forget
what it synced in the folder before and compare it with Proton Drive again, as on the first sync.
A file on one side only is copied to the other, and a file that differs keeps both versions.
Nothing is deleted. Use it when a folder's files went missing on this computer and the sync
refuses to go on (see [Troubleshooting](troubleshooting.md#a-synced-folder-stays-in-error-and-nothing-downloads)).

## Confirm a large deletion

When all files of a folder are gone from one side, or half of them in a folder with 20 or more files and
folders, the sync stops before it deletes them on the other side, since a disk that is not mounted looks
the same. Files that were only moved do not count. If you deleted them on purpose, choose
**Confirm Deletion…** in the folder's menu, or run `pdfs sync confirm-deletions ID`. It counts once, and
only for the files that are missing at that moment: if more are gone at the next pass, you are asked again.

## Names that don't work on Windows

Linux and Proton Drive accept names that Windows cannot use: with one of `< > : " \ | ? *` in them, ending with
a dot or a space, reserved ones such as `CON` or `aux.txt`, and two names in one folder that differ only in upper
and lower case. A Windows computer that syncs the same folder may leave such files out.

**Check Names for Windows…** in the folder's menu, or `pdfs sync windows-names`, lists them, so you can rename
them. Nothing is changed for you. If your account has a Windows computer, the activity list also says when there
are such names, each time the **Computers** page finds new ones.

## Excluding files with `.pdfsignore`

Synced folders skip build output, dependency folders and editor leftovers. Two sets of rules
apply together:

1. A `.pdfsignore` file at the top of the synced folder (`.protonignore` works too). It uses the
   same syntax as `.gitignore`, including `!` to include something again:

   ```gitignore
   build/
   *.log
   !important.log
   ```

2. The patterns for every synced folder: **Preferences → Sync → Excluded Files** in the app, or
   `ignore_patterns` in `config.json` (see [Configuration](../reference/configuration.md#ignore_patterns)).
   Built in are version control (`.git/`, `.hg/`, `.svn/`), dependency and build folders
   (`node_modules/`, `target/`, `.venv/`, `__pycache__/`), and what editors, downloads and other
   systems leave behind (`*~`, `*.swp`, `*.tmp`, `*.part`, `*.crdownload`, `*.kate-swp`, office
   lock files, `.DS_Store`, `Thumbs.db`, `desktop.ini`, `.directory`, trash folders, `.nfs*` and
   `.fuse_hidden*`). Each built-in pattern can be turned off on its own.

In the app, open the **Sync** page, then **Folders**. Under the folder list, **Excluded Files**
shows how many patterns apply to all synced folders and how many each folder has of its own:

- **Add Pattern** asks for a pattern and where it applies: all synced folders, or one of them.
- **All Synced Folders** opens Preferences → Sync, with every pattern and the built-in ones.
- A folder opens the editor for its own rules, which **Excluded Files…** in the folder's menu
  opens too. It checks every line as you type, and **Check a path** tells you whether a file is
  synced and which pattern decides. If the file changed meanwhile, for example on another
  computer, it asks before replacing that version.

From a terminal:

```bash
pdfs sync ignore list            # the patterns for every synced folder
pdfs sync ignore add '*.db'      # leave out files ending in .db
pdfs sync ignore remove '*.db'
pdfs sync ignore reset           # back to the built-in patterns
pdfs sync ignore add 'cache/' --folder ~/Projects    # only in ~/Projects/.pdfsignore
pdfs sync ignore list --folder ~/Projects
pdfs sync ignore check ~/Projects/app/node_modules
pdfs sync ignore check ~/Projects/data/cache.db   # shows which rule applies
```

The rules apply to folders kept on this computer. Files you save into `~/ProtonDrive` itself or into
an online-only folder are always uploaded, except download and editor scratch files, which wait for
their final name.

Rules are read again on every sync pass. Excluding never deletes anything: a file that becomes
excluded is no longer synced, and its copy on Proton Drive stays.

A folder you may not read, such as a cache that a container created as root, is skipped the same
way, and the activity feed mentions it once. Add it to `.pdfsignore` to stop the message.

## Changes waiting for Proton Drive

A change you make exists only on this computer until it reaches Proton Drive. `pdfs status`, the
tray and **Sync → Overview** count what is still waiting, and `pdfs sync queue` lists it.

Sometimes Proton Drive refuses a change: the storage is full, a share was taken away, the folder
is gone, the folder holds too many items, or Proton Drive does not accept the name. The change
then needs you. It shows at once in **Sync → Overview**, in the tray and in `pdfs sync issues`,
with what it means and what you can do. The file or folder also gets a warning badge in
**Files**. Hover over it to see why.

Nothing is deleted. The change stays queued and is tried again. You can:

- **Retry** it now, for example after freeing space: the same list, or `pdfs sync retry`.
- **Export** a file's content to keep your version: `pdfs sync export ID FILE`.
- **Discard** the change: `pdfs sync discard ID`. It is undone here and never sent. A new file or
  folder goes away, and anything else goes back to what Proton Drive has. Export first if you want
  to keep the content.

Two cases are not refused, and the activity log records both:

- A new file or folder whose name is already taken on Proton Drive, by something this computer
  had not seen yet, lands under a `(sync-conflict …)` name. See [Conflicts](#conflicts).
- A new file whose folder was deleted on another device in the meantime lands at the top of My
  files, so its content is not lost.

> [!IMPORTANT]
> Before you switch off or wipe a computer for good, check that nothing is waiting. Changes that
> have not reached Proton Drive are lost with the machine. See
> [Recovery](recovery.md#lost-with-the-machine).

## Conflicts

![Sync history with resolved conflicts](../../images/conflicts.png)

When the same file changed on this computer and somewhere else since the last sync, neither
version is thrown away:

- The other version keeps the original name.
- Your local version is kept as a copy named like
  `report (sync-conflict laptop 1759068180).odt`. `laptop` is the computer that made the copy,
  and the number is the time of the conflict. Copies made before 3.5.0 have no computer name.

Conflicts show under **Sync → Overview → Needs attention** and in `pdfs conflicts`. For each one,
keep the original, keep the copy, or keep both under a new name:

```bash
pdfs conflicts
pdfs conflicts resolve "Documents/report (sync-conflict laptop 1759068180).odt" --keep copy
```

The version you do not keep goes to the Trash, so a wrong choice can be undone.

## Pausing and limiting sync

- **Pause** from the tray, the **Sync** page, or `pdfs sync pause`. Uploads and synced folders
  wait, and opening files keeps working. `pdfs sync pause --for 1h` resumes by itself, and
  `pdfs sync resume` continues at once.
- **Limit bandwidth** under **Preferences → General → Network**, or with
  `pdfs sync limit --up 2M --down 10M`. `0` removes a limit.

## Attach an existing My files folder

Run `pdfs sync attach /path/to/local --to Work` to merge a real local directory
with the existing `Work` folder in My files. `--to` also accepts an absolute path
inside the My files mount. Both folders must already exist.

The local directory stays a normal mirrored directory. The first pass copies files
found on only one side, adopts identical files, and keeps a conflict copy when
versions differ; it does not propagate deletions. Later passes use ordinary
bidirectional sync, including deletions and the existing wipe guards.

The My files root, shared folders, overlapping sync roots, and local paths inside
or containing the cloud mount are refused. Use `pdfs sync list` to find the new
folder's ID and monitor its state. `pdfs sync rm ID` stops syncing and keeps both
copies. `--delete-remote` is refused for attached folders.

Attached folders support **mirror** mode only. Use the main My files mount for online-only
access. They are listed separately from device backups and are not included in the device
profile used to restore another computer.

On the first sync, the remote version keeps the original name when both versions differ.
The local version is preserved as a conflict copy next to it and is uploaded too. If the
remote root is trashed or moved outside My files, syncing stops with an error and local
files are kept.
