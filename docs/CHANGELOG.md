# Changelog

All notable changes to the Linux client since the 1.0.0 release. Format follows
[Keep a Changelog](https://keepachangelog.com/1.1.0/); versions follow semver, and every
release is tagged `vX.Y.Z` with `Cargo.toml` and `packaging/PKGBUILD` in agreement.

`Schema:` lines record the SQLite `SCHEMA_VERSION` (`pdfs-store/src/db/migrations.rs`) a
release ships. Migrations are forward-only — a database written by a newer client is a hard
refuse-to-open, not a downgrade, so rolling back a release means restoring the cache from
scratch (user data in `staging/` and `recovery/` is never touched by this).

Older releases: [3.x](changelog/3.x.md), [2.x](changelog/2.x.md), [1.x](changelog/1.x.md).

## [Unreleased]

### Added

- **Names that don't work on Windows can be listed.** A file called `a: b.txt` syncs between Linux computers, but
  Windows cannot hold it. **Check Names for Windows…** in a synced folder's menu, or `pdfs sync windows-names`,
  lists such names. With a Windows computer in the account, the activity list mentions them too.
- **A copied file keeps its modification time.** `cp -p`, `rsync -t`, `unzip` and file managers set a file's time
  when they copy it, and the mount ignored it, so the file showed the time of the upload and `rsync -a` sent
  everything again on each run. The time now goes with the upload, and the mount shows the time a file has on
  Drive, from other clients too. A new file is sent half a second after it is closed, to wait for it.
- **Debian and Ubuntu get updates through apt.** The `.deb` from the release page now adds the
  project's apt source and signing key. Install it once, and `apt upgrade` or the system's
  updater brings each new release. `apt purge` removes the source with the package.
- **ARM64 packages.** Every release also has `.deb`, `.rpm`, `.tar.gz` and AppImage builds for
  aarch64, for ARM laptops, Raspberry Pi and Asahi Linux.
- **A Flatpak.** Distributions without a package can install the client from the project's Flatpak repository,
  on x86_64 and ARM64. `flatpak update` or the software center brings each new release (#422).
- **openSUSE packages.** Tumbleweed and Leap 16 get the client from the COPR repository, and updates with
  `zypper update`. The RPM spec names its build dependencies by their pkg-config names, so it builds on
  openSUSE as on Fedora.
- **A large deletion can be confirmed.** A synced folder stops when nearly all of its files are gone from one
  side, and now also when half of a folder with 20 or more is. If you deleted them on purpose, choose
  **Confirm Deletion…** in the folder's menu, or run
  `pdfs sync confirm-deletions ID`. It counts once, and only for the files that are missing then (B270, #395).
- **A release can be checked.** It has `SHA256SUMS`, a list of every crate in it, and a signed record of where each
  file was built ([Check a download](guide/install.md#check-a-download), B65).
- **A new computer keeps the same files available offline as the old one.** Restoring a computer's folders
  now brings its offline files and folders too, and downloads them in the background.

### Fixed

- **The AUR packages depend on `libgcc` instead of `gcc-libs`.** Arch Linux removes `gcc-libs` with the next
  GCC release (#466).
- **A deleted file no longer comes back** when Drive finishes its upload just after the connection dropped or
  the client was killed. A new file saved under the name could become a conflict copy, and a renamed file could end
  up on Drive twice (B426).
- **A file moved into a folder and back out is no longer deleted with the folder.** If the folder was deleted before
  Drive had answered the first move, the file went to the trash with it and its last edit was lost (B424).
- **A file saved just before the network went away** can be opened for writing again while offline. If the
  answer after the upload was lost, it could give `Input/output error` (B422).
- **A file deleted and saved again** just before a restart no longer gets a conflict copy with the same content
  when the answer to its upload was lost (B423).
- **A damaged database is refused at start** when a table or column is missing, with an error that says which.
  It used to open and fail later (B56).
- **A new file deleted while it uploads** no longer waits five seconds more to reach Drive's trash after a lost answer,
  and neither does what is saved under its name next (B425).
- **A file name can no longer send codes to your terminal** from `pdfs ls` and the other commands (B453).
- **A Drive that Proton refuses to open** is tried again less and less often, up to every half hour, instead of
  every two minutes for good. Signing in or **Retry** still tries at once (B263).
- **A file changed in part** can be changed again offline before the first change is sent. It gave `Input/output error`
  when the rest of the file had never been read here, and `truncate` gave it online too (B428).
- **The client builds on musl**, which Alpine Linux uses.
- **`pdfs-prompt --fzf` downloads a file that the mount does not have** instead of opening a path with nothing
  there. A search that fails says why, in `--dmenu` too (B479).
- **The tray icon keeps answering** after a D-Bus message with a flag or header field it does not know. One such message
  from any program of the session cut it off until it was started again (RUSTSEC-2026-0724, fixed with `ksni` 0.4).
- **One D-Bus message can no longer cut off the tray icon** or make it use gigabytes of memory (RUSTSEC-2026-0740,
  fixed with `zbus` 6.11).
- **The tray icon can no longer hang** when another program reads its state while it changes (RUSTSEC-2026-0752,
  fixed with `zbus` 6.12).
- **Tab in bash and PowerShell quotes file names.** A name with `$(…)` in it could run a command when you pressed Enter
  after Tab, and one with a space became two arguments (B452).
- **A file that is not what its author signed is refused** with an error. Drive's servers could have handed out other
  content before, and the client would have opened it. The signature is now checked before any of the file is used, so a
  file over 200 MB takes longer to open for the first time (proton-sdk 0.20).
- A crash of the app while you sign in no longer saves your password in a core dump (B433).
- **`pdfs sync flush` shows how much is left** while it waits, and that sync is paused or offline. It said nothing until
  it was done (B449).
- **Video thumbnails** no longer download a video twice when the app asks again just as one is made (B413), and
  no longer stay off until a restart when ffmpeg was slow to start (B414).
- **A daemon with too many files open** no longer uses a whole processor core and fills the journal while the app tries to
  reach it (B442).
- **A new folder no longer disappears for a while** when its parent is refreshed, or the service restarts, seconds
  after it was made. The same for a new, renamed, moved or deleted file (B427).
- **A deleted folder comes back whole.** A folder deleted from a synced folder is one item in Drive's trash,
  with its files in it. It was a folder without them, and a request per file (B416).
- **A conflict copy keeps what is still being written.** A program that had the file open when the copy was made
  wrote into a file that was then gone (B417).
- **Going online-only keeps what is not on Drive.** A file saved in the folder while it switched was deleted
  with the local copy (B415).
- **A video keeps playing** when the client is out of file handles for a moment. It had to be opened again (B450).
- **The online map keeps no half tiles**, which showed as a hole for days, and fetches each one once when you
  zoom in far (B483).
- **An open album shows what changed on another device.** It kept its old photos, often until it was opened again.
  It is also read from Drive once then, and not once per page (B435).
- **A Proton Drive folder with `&` in its path** is shown in the settings. The path was empty (B451).
- Switching between the online and the offline map no longer mixes their tiles (B484).
- **Two new files no longer become one on Drive** after a lost answer. Of a file moved into a new folder and another
  one made under its old name, only one reached Drive in rare cases (B418).
- **Similar photos are shown** when a photo in the library has no thumbnail on Drive. The search never ended
  (B486).
- **The Photos timeline stays where it is while you select photos.** It jumped to the top at each click (B491).
- **A click on a selected photo no longer ends the app** (B492).
- **"Only favorites" and "Only photos not in an album" filter the Photos timeline again.** The switches did nothing
  (B490).
- **A file moved into a folder made a moment before** in the app or with `pdfs move` no longer disappears for a while
  (B489).
- **A file restored on another device is back here too.** Deleted on this computer and restored in the web app, it stayed
  missing until the service restarted (B488).
- **A file deleted in the app or with `pdfs rm` right after its upload** no longer shows up in its folder again (B487).
- **A file made under the name of one just renamed and deleted** no longer becomes a conflict copy (B419).
- **Making a file available offline while its upload finishes** no longer fails now and then, and cannot leave the
  content of an older revision in the cache (B383).
- **A search hit in a folder that is available offline** shows that it is kept through that folder, as it does
  in the folder. It offered to turn that off, and was then refused (B472).
- **A save on a full disk works at the first try** when the cache can make room for it. It failed, and only the next one
  worked (B447).
- **A new computer leaves out the same files as the old one.** Restoring a computer's folders now brings its
  ignore patterns too, and a change of the patterns alone is backed up (B382).
- Opening a photo, a video or a file shared with you no longer takes as much memory as the file is large (B432).
- **A folder opened in the trash shows what is in it** with "Group by original folder" off too. It showed the whole trash
  (B454).
- **A crash no longer loses a save that was synced to disk.** Killed at the wrong moment, the daemon went
  back to the save before (B384).
- **A photo that could not be saved leaves no broken file.** On a full disk, a part of it was left under its
  name (B467).
- **A crash during an upload no longer makes a conflict copy** of your own next save (B385, B394).
- **A crash while one file is renamed over another no longer loses a file.** Many programs save that way. The
  rename is now finished at the next start (B386).
- **A Drive gallery stays where it is when more photos load.** It jumped to the top at each 150 (B466).
- **A daemon that was killed during an upload no longer holds up every shutdown** until you log out (B441).
- Ctrl+F on the sign-in page no longer opens an empty My files (B485).
- **An edit no longer vanishes when another computer deletes or renames the file at the same moment.** With two computers
  on one synced folder, it could go to the trash on Proton Drive and disappear from both (B494).
- **A new file under the name of one just renamed and moved on** no longer lands as a conflict copy when Drive's answer to
  the rename was lost or is still on its way (B440, B493).
- **The photo timeline keeps its place when the library changes** while more than 1,000 photos are loaded
  (B468).
- **The client is no longer killed 15 seconds after its folder was unmounted from outside.** It mounts the folder
  again, but had told systemd that it was stopping (B438).
- **When some of the selected files could not be kept offline, the app says so.** It told only of the others
  (B470).
- **An append after two crashes no longer writes zeros** over the start of a new file (B387).
- **Search hits stay on screen** when one of them is opened, or made available offline, and when a transfer
  ends. The folder took their place (B469). They also follow the sort order when it is changed (B471).
- **A lost answer from Drive leaves no second copy.** A new file that was renamed, or saved as another file
  moved away, before its upload was confirmed is still known as your own (B388, B392). Deleting it no longer
  takes an empty file of another device with it (B390).
- **The Share dialog shows the role somebody has** when Drive refuses to change it. It went on showing the new
  one (B474).
- **A file moved on another device leaves its old folder here too.** It stayed there when it went to a folder not opened
  on this computer yet (B434).
- **"Start on login" goes back when the system refuses it.** The switch stayed on, and Proton Drive did not
  start at the next login (B459).
- **A synced folder keeps what another device just changed.** Deleting a file or folder here no longer takes a
  newer version with it that this computer had not seen yet (B389).
- **"Shared with me" and "Computers" say when Drive could not be asked.** They said that nothing was shared, and
  that there was no other computer (B455).
- **A synced folder no longer deletes what it just uploaded** when the client starts and Drive's event feed has lost its
  place. The files came back with the next sync, but only if the network was still there (B436).
- **A built-in pattern under Excluded Files can be turned off and on again** without overriding your own
  exceptions to it, such as `!keep.tmp` (B481).
- Excluded Files and the choice for identical conflict copies go back when they could not be saved (B482).
- **A synced folder follows a file that became a folder**, and a folder that became a file. The two sides used
  to stay different without a word (B391), or to stop for two minutes with a sync error (B402).
- **A program no longer hangs for good after the daemon was killed** while it deleted, renamed or made a file.
  The next start ends what still waits on the old mount (B393).
- **A full disk gets room from the cache again.** With ten or more files available offline, the cache could keep
  everything it held, and each save failed (B437).
- **Photos removed from an album no longer show up in the next one** when Drive refuses and another album was
  opened meanwhile. Its photo count was wrong too (B456).
- **A short loss of the connection no longer fails a read** of a file that is not on this device. It gave
  `Input/output error` when the connection was back before the read was tried again (B443).
- **On-demand folders come back after the daemon was killed.** One could stay unreachable until the next
  restart (B395).
- **A crash as a file is made no longer leaves an empty conflict copy** beside it when it is made again (B399).
- **"Show Older" can be pressed more than once** in a history with hundreds of entries on one day, and the
  Changes filter shows copied files (B457).
- **A file changed elsewhere while it is made available offline** can be read without a network. It was only listed as
  available (B439).
- **"Shared by me" no longer says that nothing is shared** when its filter is changed while the list loads or
  could not be read (B460).
- **A crash as an upload is confirmed no longer loses the next save** of the new file (B406), or its new name (B408).
- **A crash as a file is deleted or renamed no longer undoes that here.** The deleted file came back empty (B407), and
  the renamed one kept its old name in the mount (B411).
- **A slideshow plays a video to its end.** It went on after five seconds (B463).
- **Two files can swap names offline.** One ended up under a conflict name (B404). So did a new folder that the
  old one of its name was moved into (B412), and new files that took each other's names before Drive had confirmed
  them, after a crash too (B403, B410).
- **A file moved out of a folder before the folder is deleted no longer gets stuck in the trash** when its upload was
  not confirmed yet (B405), and a file moved during its upload no longer shows in both folders (B409).
- **A new file no longer becomes a conflict copy** when it takes a name that a file since deleted was renamed to, and Drive's
  answer to that rename was lost (B444).
- **A large file is no longer reported as failed while it still downloads.** Saving an old version, or opening a
  photo or a shared file, gave up after two minutes (B476).
- **Correcting the date of a photo** with `pdfs redate-photos` keeps its location, tags, albums and the video of a live photo.
  They were lost, and only the original in the trash had them (B430).
- **Find Duplicates keeps the copy that is a favorite.** It kept the first one, and the star went to the trash
  (B461).
- **A change to a file that is being deleted no longer stays in the queue for good** (B398).
- **The Sync page shows what waits to upload as soon as it opens.** It showed nothing until the queue changed,
  so a change that was stuck could not be retried or discarded there (B458).
- **Clearing the cache never deletes files kept offline.** It did when the list of them could not be read (B446).
- **A photo taken without a GPS fix shows no location.** It showed "NaN, NaN" (B464).
- **The Google Photos import** no longer leaves out a photo that has the same name and exactly the same size as another
  one. Import the same archives again to get what was left out (B429).
- **The Google Photos import tells you when a favorite or an album photo could not be set.** It said "Finished." and left
  it out. Import the same archives again to try those again (B445).
- **A photo that was marked as a favorite on another device** can be marked here too. It gave an error, and the star
  stayed empty (B448).
- **Saving an old version keeps to the download limit** and shows its progress like any other download (B478).
- **A file deleted just as its upload is confirmed stays deleted** when the daemon is killed at that moment (B420).
- **Next and Previous go on from the same place** after looking at the RAW of a photo. They started from the
  newest one (B465).
- **A file that is still uploading says so** when you ask for its versions, share it or move it to the trash.
  The error was "Invalid ID" (B477).
- **A new file under the name of one deleted before its upload was confirmed** no longer lands as a conflict copy, with
  the deleted one left on Drive. While it waited it was also tried about a thousand times a second (B421).

### Changed

- **The app says more clearly that it is unofficial.** About names it as an unofficial client right under the
  app's name, and the entry that opens Proton Docs documents is now called **Open Proton Docs** (#329).
- **The documentation has a new layout.** `docs/` is split into a guide, a reference and development pages, and the
  wiki follows it. The bug ledger is an index now, with its entries in `docs/bugs/`, as GitHub no longer showed the one
  large file. Links to the old pages in `docs/` do not work any more.
- **Many small files, and files written in many places, take far less time.** Reading 20,000 small files spent 17
  seconds on finding what to keep in memory, and now a twentieth of a second. With 50,000 files in the cache, each file
  that was saved, deleted or changed elsewhere cost 80 ms, and now a tenth of one. A file with 40,000 scattered writes
  took 4 seconds for each read until it was uploaded, and now 3 ms.
- **Uploading many small files takes far less processor time.** Each change to the upload queue wakes all 16 upload
  workers, and those without work had SQLite read the whole database schema again. Saving 128 small files that were all
  uploaded at once took 280 seconds of processor time, and now 24.
- **Downloads take less processor time.** Decrypting costs about a third of the time it did, and no longer
  needs seven times the size of a block in memory (proton-sdk 0.19.2).
- **Listing a folder with many files** opens their details on all processor cores (proton-sdk 0.19.2).
- **Deleting a large folder in the mount** reaches Drive much sooner. Files whose deletion is still waiting when the
  folder itself is deleted go to the trash with it, in one request, and come back with it when it is restored.
- **Deleting from a large folder just opened** is several times faster, and so is a listing of it with sizes. Each
  batch of file sizes that came in from Drive wrote every file of the folder to the database again.
- **Thumbnails appear one by one.** Those made on this computer were shown when the whole batch of up to 32 was done, so one
  large picture or video held back the rest.
- **Selecting files in the app asks Drive less.** What only Drive knows is fetched when the details pane shows
  it, not for each file on the way through a folder (B480).
- **Looking through a synced folder on Drive** takes a fraction of the time on a slow connection: four folders are
  listed at once, where it was one after the other.
- **The client is tested by killing it.** New simulation runs kill the daemon at random moments and check that
  nothing is lost. The acceptance suite does the same against Drive. Others change a synced folder on both
  sides at once and check that both end up the same.

Schema: 56.

## [4.5.0] — 2026-12-25

A new Places map, one layout for all pages, and fixes for changes that meet an upload, another
device's edit or a dropped connection at the wrong moment: files and folders could read as empty, a
deleted file could stay on Drive or come back, and an edit from another device could be replaced. It
moves to proton-sdk 0.19.

Twenty-two of these fixes (B57, B68, B71, B259, B262, B269, B349, B350, B352 to B356, B360 to B364, B366,
B367, B380 and B381) are by André J ([@ajnadox](https://github.com/ajnadox)). Thank you.

Schema: 54.

### Added

- **The Places map finds many more of your photos.** Proton knows the location only of photos whose
  uploader sent it along. The app can now also look in the photos themselves, when you ask it to on the
  Places page, and it takes over what Proton Gallery has read on the same computer (B369).
- **The map can be used with the keyboard:** arrow keys, `+`, `-` and `0`.
- **The Sync page's Overview lists what happened last,** with a way to the whole History. It was nearly
  empty while everything was up to date.
- **People you invited before they had a Proton account get in on their own once they join.** Their
  invitation used to stay at "no Proton account yet" until you invited them a second time (B377).
- **Send an invitation email again.** In the Share dialog, or with `pdfs share-resend`.
- **The role of someone without a Proton account can be changed** before they accept.
- **Photos uploaded from here carry their size.** Other Proton apps can lay out the gallery before they
  have loaded the pictures.

### Changed

- **Places is one page: a map with the list of towns in view beside it.** It replaces the choice between
  a grid and a map. A town, or everything in view, opens as a grid of photos, and a single photo opens in
  the viewer, which steps through the photos in view.
- **The map moves and zooms smoothly,** and markers no longer regroup while you drag it. Photos taken far
  from any town are on it too.
- **Town names on the map stay readable.** They are drawn on top of the map instead of into it, so they are
  sharp at every zoom, make room for the markers and the buttons, and name the town a marker stands on.
- **The path of the open folder is in the header of My files,** in place of the title and the row below it.
  In a narrow window it has a row of its own. Icons in the grid start out larger.
- **Pages have the same margins, column width and headers.** The search of the Trash moved to its header.
- **Narrow windows have room for what matters.** The tabs of Sync and Shared with me move to the bottom
  instead of being cut short, lists leave out their less important columns, and the photo filters show
  their whole names.
- **Albums and Drive galleries have their buttons beside their headings.** Hidden albums is the lock there.
- **Shared with me shows a path only inside a shared folder.**
- **Shared with me follows Drive's own notice** when something is shared with you or taken back, instead
  of asking for the whole list every minute.
- **Many requests at once cope better with Drive's rate limits.** One "too many requests" answer now makes
  all requests of that kind wait, not only the one that got it.

### Fixed

- **Folder sync starts again on its own after an internal error.** An error outside a single folder's sync
  stopped it for all folders until the service was restarted (B259).
- **You are told when a synced folder cannot be watched for changes.** Its changes are then found every two
  minutes instead of at once. It shows under Activity and in `pdfs diagnose` (B262).
- **Changes from other devices are no longer missed when the disk is full for a moment.** The folder could
  show its old contents, also after a restart, until something in it changed again (B57).
- **Restoring folders tells you at once when one was left out, and why.** It said "Restoring folders…" even
  when none could be, and the reason was only under Activity (B269).
- **The backup of your folders and settings is made later if it fails, offline for example.** It used to
  wait until you changed something else. `pdfs diagnose` shows when it was last saved (B68).
- **A new file renamed just as its upload finishes no longer stays under its old name as well.** The old
  name could not be deleted, and a later file of that name could be mistaken for it (B380).
- **A conflict copy is no longer called identical to a file you just edited.** An edit that kept the file's
  size still counted as the old content until it was uploaded. With `conflict_sweep` set to `enforce`, the
  only copy of the old content could be moved to the trash (B71).
- **Saving a setting no longer fails when several are saved in a row** by the app and the service at the
  same time on a busy disk (B381).
- **Reading a large file in the mount from start to end now loads further ahead.** It was meant to load
  up to 8 blocks ahead, and stayed at 2 for every program that reads less than 4 MiB at a time, which is
  nearly all of them (B376).
- **Reads from the mount cost less work.** The list of a file's blocks stays in memory. It was read from
  disk again for every 128 KiB, and written again for every block downloaded. Files kept offline stay
  open between reads, where each read used to look up, open and check the copy again.
- **Two programs reading different parts of one large file both load ahead.** Each one's reads looked like
  jumps to the other's, so neither did.
- **Folders with thousands of files stay quick.** Every file name looked up compared the names of the whole
  folder, so listing one with 20,000 files compared 200 million names (B379).
- **Places no longer starts over all the time.** Every change in Photos showed the progress of the whole
  library, photos Drive did not answer for were asked for every few seconds, and the page was built anew
  each time. New photos now appear in place, and the map stays where you left it (B370).
- **Photos on the map show their picture.** Markers of single photos often stayed empty (B371).
- **Pictures in a folder get their thumbnails.** They kept a generic icon when the folder was read again
  before the thumbnails had arrived (B372).
- **A reinstalled computer asks which backup is its own instead of guessing.** Looking for folders to
  restore registered a second, empty computer when the hostname had changed, and said there was nothing
  to restore. With two computers of the same name it took the first. `pdfs devices adopt --new` sets the
  machine up as a new computer (B67). Reported by André J.
- **An album no longer shows a photo that was just taken out of it.** The daemon's own change, reported
  back by the event feed, could stop the album from being read again. A new album could be missing from
  the list the same way (B374).
- **Reading files from the mount keeps to the download limit.** Only whole-file downloads did, so opening
  or copying a file used the full speed of the connection (B375).
- **The History starts at its first heading.** It opened with "Today" scrolled out of sight (B373).
- **A new file no longer stays empty when the local database is busy for a moment.** What was written to
  it was refused and kept only in the recovery folder (B368).
- **A file made just before the connection dropped keeps its size and can still be written.** It
  could show a size about 500 bytes too large, and opening it for writing offline failed with an
  input/output error (B367).
- **A file made on another device is no longer missed when its folder is read at the wrong moment.** It
  stayed missing here until something else changed in the folder (B366).
- **A change from another device is no longer missed when the service stops at the wrong moment.** Stopped
  while it was taking in several changes, it could count one as done before the folder was read again,
  and a new file there stayed out of sight until the folder changed again (B361).
- **A change made from another device during the first start is no longer missed.** A folder opened before
  the client had begun to follow changes kept showing what it held then (B362).
- **A folder renamed over another while the folder they are in is being read keeps its new name.** The old
  name came back, and the folder it replaced came back with it (B363).
- **A new file renamed just as its upload finishes keeps its new name.** Its old name could come back in
  the mount while Drive had the new one (B364).
- **A file can be kept offline before its upload is done.** A new file failed with "file not found",
  and for an edited one the version before the edit was downloaded, which also failed without a
  connection (B360).
- **A change made on another device while a folder is being read is no longer missed.** The file stayed
  missing here until something else changed in the folder (B359).
- **A file renamed onto another keeps its name when the other was just renamed itself.** It could end up
  as a conflict copy (B358).
- **A file just uploaded is no longer downloaded again to open it.** This happened when its folder was
  read again while the upload finished, and without a connection the file did not open (B119).
- **A new file that is written slowly is uploaded once.** It was sent empty first and again with its
  contents, which took nearly twice the requests (B357).
- **A new file can be kept offline, shared or moved as soon as it is uploaded.** For a moment after the
  upload, such a request could fail with "file not found" (B356).
- **A new file deleted at once stays deleted.** Deleted in the moment after its upload, it could come
  back in the folder, and the next delete or rename of a new file with its name then took the old one
  (B355).
- **A mirror folder no longer takes its own upload for another computer's edit.** When Drive answered
  the check after an upload with the version before, the next edit was kept as a conflict copy. New
  files are also no longer read once more in full on the pass after their upload (B354).
- **Files get the right type on Drive.** A renamed file kept the type of its old name, and only a few
  extensions had one at all, so videos and office documents were uploaded as unknown data (B353). This
  also holds for a file renamed just as its upload finishes (B365).
- **An edit saved on another device just before an upload is no longer replaced by it.** The edit made
  here is kept as a conflict copy instead (B352). This also holds when Drive does not take a small
  file in one request and it is sent in blocks (proton-sdk 0.18.1).
- **A file that is open keeps its contents when another file is renamed over it.** Right after the
  file was made, a program that still had it open could read it as empty or get an error (B351).
- **A folder no longer reads as empty for a moment when Drive reports a change in it.** A program
  could be told that a file was missing and make a second one, and a folder renamed over another
  could replace it together with the files in it (B350).
- **A deleted file no longer stays on Drive when the link drops at the wrong moment.** When Drive
  made a new file but its answer was lost, and the file was then deleted, one more lost request
  left it on Drive for good (B349).
- **The gallery says when your session ended.** Only the Photos sync did; albums, sharing and
  folder albums asked you to check your connection (proton-gallery-app-rs 0.6).
- **A connection dropped while several files wait for the same key is retried.** The error lost
  its kind on the way and counted as a permanent one (proton-sdk 0.18).
- **A volume Drive closed to the account is no longer asked about every 10 seconds** as if the request had
  failed by chance (B378).

### Removed

- **The `local_first` setting.** It was there for one release after 3.0.0, to make a new folder, a new
  file, a rename or a delete through the mount wait for Drive again. These changes are now always
  recorded locally and sent from the queue, which has been the default since 3.0.0. A
  `config.json` that still has the setting is read as before; the setting does nothing.

## [4.4.3] — 2026-12-21

Files open in about a third of the time, a large photos library no longer keeps the daemon at
full CPU, and gnome-keyring no longer crashes and asks for the password again. proton-sdk 0.17
moves to rPGP 0.23, which fixes three advisories in its post-quantum signature checks.

The speed-up of file opens and the fixes for Proton Docs documents and slow renames are by André J
([@ajnadox](https://github.com/ajnadox)). The full CPU with a large photos library was reported by
[@cm-01](https://github.com/cm-01). Thank you.

Schema: **53**. A saved walk of a mirror folder records which files are Proton Docs documents.

### Changed

- **Refreshing a folder album in the gallery waits less.** Its folders are listed as soon as
  their parent folder's listing comes back, instead of a whole level at a time, so one slow
  folder holds up only its own subfolders (proton-drive-tree-rs 0.3.1).
- **Files open in about a third of the time.** proton-sdk 0.15.6 locks new node keys the way
  Proton's own clients do, and unlocks a file's keys only when they are needed. Opening a file made
  before took 255 ms instead of 710 ms in André J's ([@ajnadox](https://github.com/ajnadox))
  measurements, and a file made after it 182 ms instead of 552 ms.
- **One request fewer for each upload of a changed file.** proton-sdk 0.15.7 refuses a revision
  over a Proton Docs document from the details the upload already reads, so the client no longer
  looks the file up first ([#305](https://github.com/narrrl/proton-drive-linux/issues/305)).
- **Thumbnails of many files come in two requests per 150.** proton-sdk 0.16 reads the details of
  up to 150 files at once and asks for their thumbnails by revision, where it sent a request per
  file before.
- **A slow upload slows down instead of failing.** When Proton's storage cuts a block upload that
  takes too long (408, 499 or 504), the upload goes on with one block at a time; a 499 used to end
  it.
- **rPGP 0.23.** proton-sdk 0.17 moves to rPGP 0.23. Its ML-DSA code fixes three advisories:
  GHSA-hcp2-x6j4-29j7, GHSA-5x2r-hc65-25f9 and GHSA-h37v-hp6w-2pp8, all in the checks of
  post-quantum (ML-DSA) signatures.

### Added

- **The acceptance suite times files that are not on this device.** A new perf case evicts a
  64 KiB file and an 8 MiB file and reads them back, timing the first and the last byte. On the
  test account the small file took 0.82 s, and the large one gave its first 4 KiB after 1.00 s
  and the rest after 1.94 s.
- **`pdfs upload-photo` and `pdfs trash-photos`.** The command line can add a picture or a video
  to the photos timeline and move photos to the trash, as the app's Photos page does.
- **The acceptance suite covers Photos and large uploads.** One case uploads a photo and takes it
  through the timeline, its thumbnail, a favorite, an album and the trash. Another times a full
  refresh of the timeline and checks that its pages agree. A third times a 24 MiB file from the
  write until it is on Drive, and reads it back from Drive.

### Fixed

- **Hidden albums come back in the gallery.** An album that an earlier version recorded as
  removed while it was hidden stayed out of the gallery for good, even with hidden albums
  shown. The next sync brings it and its photos back (proton-gallery-app-rs 0.3.5).
- **pdfs no longer makes gnome-keyring crash and ask for the password again.** Before each
  keyring call, pdfs opened a Secret Service session it did not need, and gave up on it after
  2 seconds. gnome-keyring aborts when a client leaves before that session is set up, and it comes
  back with every keyring locked. With many pdfs commands at once, the unlock prompt then showed up
  out of nowhere. proton-auth-rs 0.6.1 unlocks without a session (B348).
- **A large photos library no longer keeps the daemon at full CPU.** Reading the metadata of 150
  photos had 20 seconds. On a slow CPU it never finished in time, and the daemon started over every
  few seconds without saving anything. It now has a minute, asks for fewer photos at once when that
  is not enough, and waits longer after each failed attempt, up to half an hour (B347,
  [#347](https://github.com/narrrl/proton-drive-linux/issues/347)).
- **A new file no longer lands as a conflict copy while a rename is only slow.** A file made
  where another was just renamed away waited four attempts for the rename to free the name. On a
  slow link the rename can wait behind an upload that lost an answer, and the new file landed as
  `name (sync-conflict …)` a moment before the name was free. It now waits up to about a minute
  for a rename that is not itself waiting for a name; two files swapping names still end after four
  attempts (B345, [#298](https://github.com/narrrl/proton-drive-linux/issues/298)).
- **An edit of a Proton Docs document in a mirror folder is kept as a conflict copy.** Writing into
  a document's `.protondoc` link file in a mirror folder was refused on every pass, and the folder
  reported it as blocked. The edit is now kept as a conflict copy and the link is put back (B346,
  [#305](https://github.com/narrrl/proton-drive-linux/issues/305)).

## [4.4.2] — 2026-12-19

Accounts with Proton's post-quantum encryption turned on sync again.

Schema: **52**, unchanged.

### Fixed

- **Accounts with post-quantum encryption turned on open again.** Turning it on in Proton's
  settings gives the account new address keys of a post-quantum kind. The client could not read
  them, so it skipped them, and the sync stopped with "cryptography error: failed to decrypt:
  missing key". proton-sdk 0.15.5 reads these keys
  ([#330](https://github.com/narrrl/proton-drive-linux/issues/330)).

## [4.4.1] — 2026-12-19

Fewer conflict copies, lost renames and files that come back on a slow or dropping link. Proton
Docs documents open, a locked keyring no longer hangs the daemon, and the sign-in says the client
is not Proton's, as Proton's guidelines ask. Thumbnails go to Drive as WebP.

Most of the fixes in this release are by André J ([@ajnadox](https://github.com/ajnadox)),
found by running the sync simulations over and over. Thank you.

Schema: **52**, unchanged.

### Changed

- **Signing in says the client is not Proton's.** The sign-in page and `pdfs login` show "This is
  a third-party application not officially supported by Proton.", as Proton's usage guidelines for
  apps it did not make ask, where the account is asked for.
- **Thumbnails go to Drive as WebP.** A photo, video or song uploaded with a thumbnail sends it as
  WebP without EXIF data, the format Proton asks apps to use, instead of JPEG. libwebp is built
  in, so no new package is needed.

### Fixed

- **A keyring that restarts no longer hangs the daemon.** When gnome-keyring crashed and came
  back locked just as the daemon read its session, the daemon could wait forever, without logging
  anything. Every keyring call now gives up after the unlock prompt's 60 seconds and 15 more, and
  the daemon waits for the keyring to be unlocked (B344).
- **A file deleted as it finishes uploading stays deleted.** A folder listed just after such a
  file reached Drive could show it again until the client removed it there, and removing the
  folder then failed as not empty (B343).
- **A new file renamed while it uploads keeps its new name.** A file renamed while its upload was
  on the wire, and listed by Drive before the upload's answer came back, could show under its old
  name again. A new file of the old name was then written into it (B342).
- **A locked keyring no longer hangs the daemon.** With the login keyring locked, the unlock
  prompt waited for an answer forever, and the daemon never started, or never exited. It now
  gives up after 60 seconds and reports the keyring as locked (B341).
- **A saved file keeps its new size when Drive is slow to show it.** Right after a file's new
  version reached Drive, Drive could still answer with the version before, and the file could
  show the old size until the folder was listed again. The client now knows which version it
  saved and waits for Drive to show it (B340).
- **A file moved out of a folder stays moved.** A move that reached Drive while the folder it
  left was being listed could be undone by that listing: the file was back under its old name and
  not found under the new one (B339).
- **A rename is no longer undone by an older change.** A file renamed while its upload landed
  or its folder's size was counted could get its old name back at the next listing of the folder
  (issue #320, B338).
- **A file renamed while it uploads keeps its new name.** A rename made just as the file's
  upload reached Drive could be undone by the next listing of the folder. A write to the new
  name then made a new file, kept as a conflict copy (B337).
- **A restart during a sync no longer shows a sync error.** A synced folder whose pass the daemon
  stopped in the middle, for a restart or a shutdown, showed "sync error" until its next pass
  ended. It now shows "waiting to resume sync" (B336).
- **Refresh shows changes at once.** Refreshing a folder, from `pdfs refresh` or the app, left
  sizes and versions the system already knew for up to 30 seconds. A restored version showed the
  same delay, and could show the version it replaced until then (B335).
- **A file refreshed right after it was saved keeps its new size.** A refresh of the folder less
  than a second after a file's new version reached Drive could show the file at the old version's
  size, empty for a new file, until the folder was listed again (B334).
- **A file whose upload lost its answer is no longer uploaded twice.** When the upload of a new
  file reached Drive but the answer was lost, a retry before Drive listed the file made a second
  copy, or uploaded the file as a conflict copy (B333).
- **A new file is no longer a conflict copy when an old one's upload lost its answer.** When a
  file's upload reached Drive but the answer was lost, and the file was renamed, a new file under
  the old name was uploaded as a conflict copy (B332).
- **A new file is no longer trashed by the cleanup of a deleted one.** When a file whose upload
  had failed was renamed and then deleted, the cleanup could take a new file made under its old
  name, still on its way to Drive, for the deleted file's and move it to the trash (B331).
- **A file deleted with `local_first` off leaves no conflict copy.** Deleting a file while its
  last change was being sent could leave that change on Drive as a conflict copy of the deleted
  file (B134).
- **A write made while the one before it uploads is no longer a conflict copy.** When the upload
  of a write had sent its last byte and a newer write came, and the answer to the upload was then
  lost, the newer write was kept as a conflict copy of the user's own file, and Drive held the
  older bytes (B275).
- **What is made in a new folder stays in it.** A folder whose create reached Drive while the
  folder above it was being listed could be listed again under the name it had before it
  landed. Making a file or folder in it by its path then failed with "parent folder not found"
  (B330).
- **A file moved into a new folder is no longer lost.** A file moved into a folder made a moment
  before, while the folder was not on Drive yet, could be listed again under its old name. It was
  then not found under its new one, and a later change to the old name hit it instead (B329).
- **Every request by path works in an on-demand synced folder.** A folder's size, its versions,
  its shares, opening a file, uploading into it, copying, a move given one relative path and
  making thumbnails each answered "is not under the mountpoint" for a path in a synced folder kept
  online only. A copy can also go from one location to another (B88).
- **A damaged database version is refused.** A schema version that was not a number, or a
  database with tables but no version, was read as a new database, and every migration ran over
  it. The daemon now refuses to open it and changes nothing (B56).
- **Proton Docs documents and sheets open.** Opening one in `~/ProtonDrive` gave an input/output
  error, and the file manager asked which program to use. Each is now a `.protondoc` or
  `.protonsheet` file that opens the document in the browser, as on Windows and macOS. Nothing is
  renamed on Drive. The file is read-only here; it can still be renamed, moved and deleted (B314).
- **`pdfs diagnose` reports a stopped or stuck sync engine.** It said "No problems found" while
  the one thread that syncs every folder had stopped, or a pass had made no progress for 15
  minutes. A stopped engine is now a failure, and a stuck pass or passes that panicked are
  warnings (B268).
- **A file renamed twice in quick succession no longer turns a new file into a conflict copy.**
  A new file made under the name the first rename used got a `(sync-conflict …)` name when the
  second rename had not reached Drive yet (B326).
- **A file saved twice on a bad link no longer gets a conflict copy of itself after a restart.**
  When the first save reached Drive but could not be confirmed, and the service restarted before
  the second save went out, the second save was kept as `name (sync-conflict …)` (B322).
- **A new file deleted while still open no longer comes back.** A folder listing or a restart
  before the file was closed showed it again under its name, ahead of a new file of that name:
  renaming the name failed, or writes to the new file were lost (B324).
- **A file deleted right after a rename no longer takes another file with it.** When a new
  file was renamed and deleted before the link confirmed it, a second file given its first name
  could be removed from Drive along with it (B325).
- **A folder shared with you lists again after its owner renames something in it.** Listing the
  folder within a minute of the owner's change failed with an I/O error, because the daemon's
  listing thread crashed on it (B327).
- **A file deleted right after it was made no longer stays on Drive when the link drops.** When
  the file reached Drive after it was deleted and the first attempt to remove it got no answer,
  the file stayed on Drive (B323).
- **A file in a large folder no longer reads back with zeros after its end.** Right after the
  folder was listed again, for example after a restore from the trash, the file could show a size
  a little larger than its real one, and reading it returned its content followed by zeros (B328).

## [4.4.0] — 2026-12-15

Runs without systemd and ships as an AppImage. The idle daemon uses about half the CPU it did:
the home folder is watched instead of rescanned. Search and the launcher show fewer stray results.
A file written again while its upload is still being confirmed no longer gets a conflict copy
of itself.

Schema: **52**, unchanged.

### Added

- **Runs without systemd.** The background service now runs under dinit (`dinit --user`), runit or
  s6 when the session has one of them instead of systemd, and under the new `pdfs supervise`
  everywhere else, sysvinit and OpenRC included. Sign-in, the tray's Connect and Disconnect, and
  **Start on login** work the same under each. `pdfs service` starts, stops and reports on it;
  [Service managers](guide/install.md#service-managers) has the details.
- **CPU time by thread in `pdfs diagnostics`.** The report lists how much CPU each of the
  daemon's threads used since start, a pool's threads counted together, so a busy daemon shows
  which part of it is busy. The resource sample in the journal now carries the daemon's CPU use
  and splits its memory into heap and mapped files.
- **Background jobs in `pdfs diagnostics`.** Each periodic job (the conflict sweep, the
  home-folder scan and watch, the pin keeper, the supervisor's check, the status re-read, the
  shutdown inhibitor's count) reports how often it ran, its CPU and wall time, its longest pass
  and when it last ran. The shutdown inhibitor also counts the queue again only after a write.
- **AppImage.** Each release ships `proton-drive-linux-*-x86_64.AppImage`, with embedded update
  information, so Gear Lever and Haul install and update it. The tray starts on login from the
  AppImage too. It needs glibc 2.41 or newer.

### Changed

- **Folder keys unlock on every core.** proton-sdk and proton-drive-rs 0.15.4 unlock node keys on
  the blocking pool on every path. Listing a tree that resolved many folders ran their unlocks one
  after another on one core.
- **The Axion build has its own repository.** `axion-drive-linux` packages (`.tar.gz`, `.deb`,
  `.rpm`, AppImage and the AUR's `axion-drive-linux-bin`) are released from
  [narrrl/axion-drive-linux](https://github.com/narrrl/axion-drive-linux), not from this
  repository's releases. Its update check and About dialog point there. The code stays here,
  behind the `axion` feature.
- **The home folder is watched, not rescanned.** Search's "This computer" results stay current
  by watching each indexed folder with inotify, so a new, moved or deleted file shows up within
  seconds. The full walk of the home folder, 14 to 17 s of CPU every 15 minutes on a home of
  267,000 entries, now runs once a day. It falls back to every 15 minutes when the folders
  outnumber a quarter of the user's inotify limit or the kernel drops events.
- **An open window costs no database reads while nothing changes.** With the app or the tray
  subscribed, the daemon read the queue counts, pins, synced folders and sync issues every second
  to see whether to send an update. It now reads them again only after a write changed a row, and
  still follows transfers, sync progress and the online state every time.
- **The Places map pans and zooms with less work per frame.** Zoomed in, only the photos on or
  next to the screen become markers, where every photo of every loaded town did before. The
  markers are grouped again only when the view or the places change, not on each redraw for an
  arriving tile or photo. The built-in outline of coasts and borders is no longer traced under
  map tiles that cover the whole view.
- **The read path moves into `pdfs-vfs`.** Ranged reads of a revision, the block ring, the
  block cache, read-ahead and the repair of a short block are a `pdfs-vfs` service now, so a
  Windows adapter can read a range without a FUSE handle ([Windows](development/windows.md) step 3).
  Reads through the mount behave as before.
- **Folder listings and exact file sizes move into `pdfs-vfs`.** What a folder lists, merged
  with what the queue has not sent yet, and the exact plaintext size of each file are a
  `pdfs-vfs` service now, so a Windows adapter can make placeholders from them
  ([Windows](development/windows.md) step 4). Listings through the mount behave as before.
- **Remote changes come from a `pdfs-vfs` feed.** The Drive event cursor, the skipping of an
  event seen twice and what each event means for the files shown are a `pdfs-vfs` service now,
  so a Windows adapter can catch up after a restart from the same stored cursor
  ([Windows](development/windows.md) step 5). The mount applies remote changes as before.
- **A whole local file becomes a revision.** `pdfs-vfs` takes a closed local file and the remote
  revision it was made from and queues it as the file's next revision, with the same conflict
  check and the same supersede of an edit still queued as a close through the mount. Cloud Files
  sees only whole files changing on disk, so this is what a Windows adapter uploads local edits
  through ([Windows](development/windows.md), what `pdfs-vfs` still lacks, item 4). Nothing changes on
  Linux.

### Fixed

- **Search lists what you typed, not letters scattered through a path.** A query matched any file
  whose folder path held its letters in order, so "xinvoice" listed every file under
  `x86_64-linux-gnu/…/voices`, and "invoice" matched "IBL Pinvoke.net License.txt".
  Abbreviations and typos now match the file name only, from the start of a word. This applies
  to the launcher and to search in the app.
- **The launcher keeps its layout.** A pinned file with a long name widened the preview pane and
  squeezed the results into a third of the window; the window also grew and shrank as results
  came and went. The preview now keeps its width, its details scroll inside it, and the window
  keeps one height.
- **History hides rsync's copies in progress.** rsync copies into `.<name>.XXXXXX` and renames the
  file when it is whole, so History listed uploads such as `.E13.mkv.BOpx1O` beside the real file.
  They are now hidden like other programs' temporary files.
- **No GTK warnings when opening History or Places.** History's rows sat directly in a list view,
  which Adwaita warns about once per row, and the stylesheet used a CSS property GTK does not
  have.
- **The Arch packages build with `libcrypto-awslc` installed.** aws-lc-sys linked the system
  library, whose symbols lack the `aws_lc_` prefix rustls calls, and the link failed. The
  PKGBUILDs now build the bundled copy.
- **A Drive that cannot be opened no longer shows as offline.** When Proton answered at start
  but My Files could not be opened, for example because a key does not decrypt, the mount came
  up from the cache and said "offline" for good, on a working network. The app, the tray,
  `pdfs status` and `pdfs diagnose` now show the error, and the journal logs it at the default
  level. The daemon keeps trying and goes online once My Files opens (B267).
- **Stop Sharing removes the share at once.** It now deletes the share itself, as Proton's own
  apps do, instead of removing the link, invitations and members one by one and leaving an empty
  share that Drive listed for minutes (B199).
- **A restore proposes this computer's folders when another computer has the same name.** Two
  computers left at the same hostname, such as a distribution's default, could each be offered
  the other's local paths and modes. The proposal now goes by the machine id, and by the
  hostname only when no profile carries this computer's id (B273).
- **A write during a file's first upload no longer becomes a conflict copy.** When a write was
  still open on a new file as its first upload finished, the write could be kept as
  `name (sync-conflict …)` beside the file instead of updating it (B310).
- **No conflict copy for a file made under the name of one just deleted.** When the deleted file
  had been renamed and the rename had not reached Drive yet, a new file under its old name landed
  as `(sync-conflict …)` (B318).
- **A file written twice in quick succession on a slow link no longer gets a conflict copy of
  itself.** The second write went out while the first one was still being confirmed,
  and took the first upload for another device's change (B317).
- **A file deleted right after it was made no longer stays on Drive.** When the answer to the
  file's upload was lost and Drive listed the new file a moment late, deleting it left the file
  on Drive with its name and bytes (B315).
- **A file saved again after a lost upload answer no longer gets a conflict copy of itself.**
  When Drive took an upload but its answer was lost, saving the file again before the retry
  kept the new bytes as `name (sync-conflict …)` beside the file (B320).
- **No conflict copy for part of a file written right after it was made.** When the new file's
  upload landed but could not be read back, and its bytes were no longer cached, writing part of
  it landed as `(sync-conflict …)` (B319).
- **A mirror folder catches up as soon as the connection returns.** A change made on Drive whose
  sync was cut off by a network drop waited up to two minutes after the reconnect (B321).

## [4.3.1] — 2026-12-11

Less CPU in the background.

Schema: **52**, unchanged.

### Fixed

- **Less CPU every 15 minutes.** The rescan of the home folder for search rewrote every file's row
  in the index, even when nothing had changed. On a home folder of 267,000 files that took about
  16 s of CPU at every rescan. It now writes only what changed (B312).

## [4.3.0] — 2026-12-10

A suspend no longer fails while a program reads the mount, and the Axion build keeps hidden albums
hidden on the server. The rest is groundwork for a Windows client and changes nothing on Linux.

Schema: **52**, unchanged.

### Added

- **Hidden albums are hidden on the Axion server too.** In the Axion build, on a server that hides
  albums itself, an album hidden in Photos leaves the server's timeline, album list and every
  other Proton listing, so no app shows it, Proton's own included. Hiding or showing reaches the
  server at the next Gallery settings sync, and albums hidden or shown in Axion's web app follow.
  Needs proton-gallery-app-rs 0.3.2 and axion-client 0.1.3. Only the Axion build is affected.

### Changed

- **The mounted-files service builds on Windows.** `pdfs-core`, `pdfs-store`, `pdfs-drive` and
  `pdfs-vfs` compile and pass their tests on Windows, the first step to a Windows client on the
  Cloud Files API ([Windows](development/windows.md)). CI runs `pdfs-vfs`'s tests on a Windows runner.
  Nothing changes on Linux: the config and database locks use `File::try_lock`, which is the
  same `flock` as before.
- **A name policy for Windows.** `pdfs-vfs::names` decides the local name of every Drive item
  per platform. Names Windows cannot hold (`CON`, a trailing dot, `:` and the like, and names
  that differ only by case) get a reversible escape that leads back to the same item, or are
  left out and reported. The Windows client itself moves to its own repository,
  [proton-drive-windows](https://github.com/narrrl/proton-drive-windows).

### Fixed

- **A laptop suspends while a program is reading the mount.** When the system went to sleep
  with a read waiting on the network, the reader could not be frozen. The suspend failed and
  was retried all night (issue #236). The daemon now holds a logind delay lock for sleep. When
  a suspend starts, it fails the requests that wait on the network, then lets the suspend go
  ahead. Its watchdog no longer kills it across a suspend that fails (B311).
- **A sign-in after logging out of an Axion server checks the server's key again.** The key an
  Axion server signs its sign-in with is pinned at the first sign-in, but the pin was kept only
  with the session, so `pdfs logout` dropped it and the next sign-in trusted any key. Pins now
  stay in the keyring across sign-outs. Only the Axion build is affected.

## [4.2.0] — 2026-12-09

Signing in to a server other than Proton moves to a separate **Axion build**. The Proton build is
a Proton app again: it signs in to Proton only and contains no self-hosting code.

The release has Axion builds next to the Proton packages, named `axion-drive-linux`: a `.tar.gz`, a
`.deb` and an `.rpm`. They are for [Axion](https://github.com/narrrl/axion/blob/main/docs/AXION.md)
servers only and are not affiliated with Proton. For Proton Drive, install the `proton-drive-linux`
packages as before. The two install the same programs and files, so a system has one or the
other: the Axion `.deb` and `.rpm` conflict with `proton-drive-linux`.

Schema: **52**, unchanged.

### Added

- **A Colors picker** in **Preferences → General → Appearance** replaces the switch for Proton's
  colours: **Automatic**, **System** or **Proton**. The Axion build adds **Axion**, the Axion web
  app's ink-black and magenta, with magenta folders, and its **Automatic** picks Axion's colours
  on an Axion server and the system's on Proton. The choice is saved as `axion_theme` beside
  `proton_theme`, and a config that already chose Proton's colours or the system's keeps them.

### Changed

- **Self-hosted sign-in needs the Axion build.** 4.1.0 let any build sign in to a self-hosted server.
  That is now the Axion build, made with `--features pdfs-cli/axion,pdfs-gui/axion`, for
  [Axion](https://github.com/narrrl/axion/blob/main/docs/AXION.md), a self-hosted
  server that speaks the Proton Drive API. It is not affiliated with Proton. The Proton build hides
  **Advanced → Server address**, drops `pdfs login --server`, and refuses a stored session or a
  `server_url` for another server, with a message that names the Axion build, rather than sending
  it to Proton.
- The Axion build asks the server who it is before signing in, and trusts the key that signs
  its own SRP modulus on first use: a later sign-in that is offered another key is refused.
- proton-sdk and proton-drive-rs 0.15.1, and the 0.3 gallery crates.

### Fixed

- **Public links on a self-hosted server** were shown on `drive.proton.me`. They now use the
  server's own address.
- **A self-hosted server that asked for a CAPTCHA** had its challenge opened on Proton's
  verification page, which sent the server's token to Proton. The sign-in now stops with a message
  instead.

## [4.1.0] — 2026-12-07

Downloads are faster on links with some latency, the tray icon can keep a light or dark colour on
panels that do not recolour it, and you can sign in to a self-hosted Drive server.

Schema: **52**, unchanged.

### Added

- **A tray icon you can see on a dark panel.** Some panels, such as Quickshell-based shells on
  Niri, do not recolour the tray's icons and drew them dark grey. **Preferences → General →
  Appearance → Tray icon color** now offers **Light, for dark panels** and **Dark, for light
  panels** next to **Automatic**, and the running tray switches at once. The config key is
  `tray_icon_style` (#222).
- **`pdfs diagnostics` shows where the mount's time goes.** Two new sections: the mount requests
  served on the worker pool, by kind, with how long they waited for a worker and how long they
  ran; and each place that took the database's one write connection, with how long it waited and
  held it, and which one holds it now. A slow `open` or rename on the mount is usually one of the
  two. `--json` has every entry.
- **Sign in to a self-hosted server** that speaks the Proton Drive API instead of Proton: the login
  page has **Advanced → Server address**, and `pdfs login` takes `--server <url>`. A stored session
  keeps its server and always resumes there; sessions from earlier releases are Proton's. See
  [`server_url`](reference/configuration.md#server_url).

### Changed

- **A download is no longer held up by HTTP/2 flow control.** proton-sdk and proton-drive-rs
  0.12.11 let Proton send 8 MiB of one response and 32 MiB across a connection before the
  client has read them, instead of 2 MiB and 5 MiB. A 4 MiB block used to stop twice for a
  round trip, which held one block download near 9 MiB/s at 150 ms whatever the link could
  carry. Opening a file that is not cached locally and syncing large files down both gain.
- **proton-sdk and proton-drive-rs 0.14.** A folder create whose answer timed out is no longer
  sent again: the repeat failed with "already exists" for the folder the first attempt had
  made. Renaming or moving a shared item no longer breaks its name for the people it is shared
  with, and photos in an album someone else shares open. The proton-rs crates move with it
  (proton-gallery-app-rs 0.2, proton-media-rs 0.3), and the bundled SQLite comes from rusqlite
  0.43.
- **Building from source needs Rust 1.99 or newer**, up from 1.96. Fedora 44 and newer, Arch and
  nixos-unstable already ship it. Dependencies are updated to their newest releases, among them
  fuser 0.19, notify 9, gettext-rs 0.9 and lofty 0.26.

### Fixed

- **`pdfs ls | head` no longer panics with "Broken pipe" again.** 4.0.0 split the command line
  tool into modules, and only the commands left in the main file kept the quiet exit on a closed
  pipe. Every command exits 0 again once the reader has stopped.
- **A rescan of the home folder no longer holds up the mount.** The search index of the home
  folder is refreshed every 15 minutes, in transactions of up to half a second, and each create,
  rename or upload on the mount waited for the one in progress. They are now at most 20 ms long.
- **The Nix flake builds again on current nixpkgs.** Its cargo hook pointed SQLite and AWS-LC at
  system libraries the package does not have; the bundled copies are built instead.

## [4.0.0] — 2026-11-28

4.0.0 splits the daemon into services that each own their state. The sync engine, the mounted
files, Drive access, the database and the admission of background work each have a crate of
their own (`pdfs-sync`, `pdfs-vfs`, `pdfs-drive`, `pdfs-store`, `pdfs-sched`), and the daemon
builds them in `pdfs-daemon` (see [Architecture](development/services.md)).
A sync pass now keeps track of what each side owes: it lists only what changed on Proton Drive,
trusts the watcher for the folder on disk, resumes a walk a restart cut short, and records every
effect it sends until the result is in. Small files go up in one request.

**Upgrading:** the database moves from schema 47 to 52 on first start. 3.10 and older refuse to
open it, so going back to 3.10 means removing the cache and letting it build again. Files in
`staging/` and `recovery/`, and synced folders on disk, are not touched by this. Nothing else
needs doing: configuration, sign-in and synced folders carry over.

Schema: **52**. New tables save a mirror folder's walk of Proton Drive (48). A finished walk is
kept, with a list of the folders that changed on Proton Drive since (49). Each mirror folder
counts the deletions it made in the last day (50). Each upload, download or folder a mirror pass
sends is recorded until its result is in (51), and an upload that heard no answer keeps the
digest of what it sent (52).

### Added
- **Small files go up to Proton Drive in one request.** A file whose encrypted size is under
  128 KiB, and a new revision of one, is now sent in a single request instead of a draft, its
  block and a commit. This covers synced folders and the drive mount. On a test account, a first
  sync of 200 small files ran 58% faster, and 50 edits of them 97% faster. Larger files go up in
  blocks as before. `proton-sdk` and `proton-drive-rs` are now 0.12.7.
- **`small_uploads` in `config.json` turns off the one-request upload for small files.** It is
  on by default. Set it to `false` to send every file as a draft, its blocks and a commit, as
  before. The service reads it at start. See [Configuration](reference/configuration.md#small_uploads).
- **`pdfs diagnostics` says which of the daemon's background services are running.** If one
  ends while the drive is mounted, for example the sync engine after a crash, the journal says
  so once, by name, instead of saying nothing until a restart. It also lists the jobs running
  in the background, such as a cache check, an import, a folder being pinned or a refresh of
  the trash or the photo timeline, and how long each has run.
- **`PDFS_INSTANCE` runs a second client next to your own.** With a name set, the client keeps
  its own directories, keyring entry, kernel keys and mountpoint, so a test account can run
  alongside the account you use. `scripts/live-bench.py` uses it to time one edit, from the
  write to the new revision on Proton Drive.
- **`pdfs diagnostics` lists the sync effects that have not settled.** An upload, download,
  folder or deletion a synced folder's pass sent and has not heard a success for is listed,
  oldest first, with how many times it was sent, how long ago, and its last error. Deletions on
  either side are now recorded like the other effects, so one that keeps failing says so in the
  journal too. The JSON report has them as `effects`.
- **`pdfs diagnostics` says how many uploads went up in one request.** It counts the uploads
  since start that took the one-request path for small files and those that went up in blocks,
  with their failures and times. If small files stop taking the one-request path, because
  `small_uploads` is off or Proton Drive refuses it, this shows it. The JSON report has them as
  `upload_paths`.
- **`pdfs diagnostics` counts every call the daemon makes to Proton Drive.** Per kind of call it
  shows how many were made since start, how many failed, and their total and longest time. The
  JSON report has them as `drive_calls`.
- **`pdfs diagnostics` and the journal say where a sync pass spends its time.** Each pass over a
  synced folder records how long it took to walk this computer's copy, list Proton Drive, plan
  and apply. It also records how many calls to Proton Drive it made of each kind, how long they
  took, and which folder on Drive was slowest to list. The trace shows the running pass and the
  last pass over each folder, in the journal as `sync: pass trace` (B294).
- Files and folders drag out of My files into a file manager, the desktop or any app
  that takes files, as the real files under `~/ProtonDrive`. Dragging a selected row
  drags the whole selection. The drag offers a copy only, so a file manager can never
  move a file out of the mount, which would delete it from Proton Drive.
- Files dragged in from a file manager that is browsing `~/ProtonDrive` are copied
  inside Proton Drive instead of uploaded again.
- Files and folders uploaded in My files, dropped in or picked with Upload Files or
  Upload Folder, show in their folder at once, faded, until Proton Drive lists
  them. One that never arrives (a failed upload) goes once nothing is transferring
  any more.

### Changed
- **The tray has its own icons.** They are the app's folder, solid when everything is up to date,
  with a badge for syncing, paused, a failing change or an expired sign-in, and hollow when
  offline or stopped. They used to be stock icons from the desktop theme. They take the panel's
  text colour like other tray icons, and the packages install them into the hicolor theme.
- **An upload into a folder and an edit of a synced file make fewer requests.** The key that
  hashes a folder's file names is now read once per folder, not once per upload. A synced
  folder no longer reads a file again before it sends an edit. It checks that nobody else
  changed the file through the read the upload already makes, and it still sends nothing over
  a revision it has not seen. `proton-sdk` and `proton-drive-rs` are now 0.12.8.
- **A sync pass over a quiet folder no longer reads the whole folder on disk.** While the
  filesystem watcher has been running without a break, a pass reads again only the folders and
  files it reported changed, and takes the rest from the pass before. The whole folder is still
  read at least once an hour, after a start, after a pass that downloaded or removed files, and
  whenever the watcher may have lost a change. `pdfs diagnostics` shows how many paths a pass
  took over as `local reused`.
- **Deletions in a mirror folder add up across passes.** A sync pass already refuses to delete
  nearly every file of a folder at once. Now a folder lost a little at a time is stopped too:
  once nine in ten of its synced files would have been deleted within a day, on either side,
  the pass is refused and the folder shows the error. Emptying one large subfolder of a healthy
  folder still goes through.
- **A sync pass over a large folder picks up where a restart stopped it.** A pass lists the
  folder on Proton Drive before it changes anything, and on a folder of hundreds of thousands
  of files that takes hours. A restart used to throw the listing away, so a large enough folder
  never finished syncing. Each listing is now saved as it comes in, and the next pass lists only
  the folders that are left. A saved listing is dropped whenever what it was read against
  changes (B294).
- **A sync pass lists only the folders that changed on Proton Drive.** Every pass used to list
  the whole folder on Proton Drive to find a few changes, so its cost grew with the size of the
  folder. Now the last full listing is kept. The daemon already follows Proton Drive's change
  feed, and it marks the folders each change touches. A pass lists those folders again and
  takes the rest from the kept listing. A change made on another device also starts a pass at
  once, instead of at the next two-minute poll. A full listing still runs once a day, on the
  first pass, and whenever the change feed lost track (#53).

### Fixed
- **A file renamed just as it reached Proton Drive keeps its new name.** If the rename landed
  while the app was reading the new file back, the folder could show the old name again, and a
  later rename over the new name waited and then failed (B309).
- **A write right after another can no longer bring back old bytes or cut the file short.** When
  an upload landed just as the next edit to the same file was queued, the file could keep the
  size of the upload that landed. A write opened next then started at that size, not the queued
  edit's. If the landed size was larger, a gap the write left past the edit was filled from the
  older revision instead of zeros. If it was smaller, the file was cut at that size. Seen in
  the echoes simulation about once in 40 runs under CPU load (B308).
- **A file kept offline and then deleted can be made online only again.** Deleting or trashing a
  file left its entry under Settings → Storage → Available offline, and making it online only
  failed with "could not resolve", because its path no longer led anywhere. Deleting a file now
  drops the entry with it, and an entry already left behind is removed by the path it is listed
  under. The app also stops asking for that file's thumbnail every second.
- **A share can be stopped from Shared by me when its file was never opened here.** Stopping the
  share, or changing its people or link, failed with "node is not present in any location" for a
  file in a folder this computer had not loaded. Drive's own list of what you shared now counts as
  proof that the file is yours.
- **Stopping a sync with "Also delete from Proton Drive" says that it deletes, and says so when
  the deletion failed.** With the switch on, the dialog now reads "Stop Syncing and Delete
  Folder?" and its button "Stop Syncing and Delete". If the folder stopped syncing but its folder
  in Proton Drive could not be moved to the trash, for example while offline, the app and
  `pdfs sync rm --delete-remote` now report an error that says so. Before, they reported plain
  success, and the copy in Proton Drive stayed without a word.
- **Discarding a queued change lists every change it undoes.** A discard drops every change
  queued on the same file or folder, but the dialog spoke of one change. It now lists them all,
  says whether the item goes back to how Proton Drive has it or is removed from this computer,
  and offers "Export My Version…" when the change carries file content.
- **A file or folder changed just as its upload finishes is no longer refused with "Permission
  denied".** For a moment after Proton Drive took a new file or folder, the mount could find no
  record of it and refused the change: a write was kept in staging instead of being sent, and a
  folder made inside a new folder failed. The check now reads the database in one consistent
  view.
- **The Trash page acts on what is selected, and says so when it cannot.** Inside a trashed
  folder, its items went to the trash with it, and only the folder can be restored. Restore now
  reads "Restore Folder “Projects”" there. Delete Permanently, from the bar or the
  Delete key, no longer deletes the whole folder for a selected item inside it. It explains that
  only the whole folder can be deleted, from the top of the trash. Restore on a row that groups
  the items deleted from one folder now shows how many items it restores.
- **Stopping sharing or leaving several items says which ones did not go through.** The app
  sent one request per item and stopped at the first failure, with a generic error, so the items
  before it had already stopped sharing and the ones after it were never tried. Now every item is
  tried. If any did not go through, a summary names it, with the reason or "not tried yet", and
  offers to try only those again. If the service stopped answering, the page is reloaded first,
  so it shows which items really changed.
- **Sign Out says what it could not finish.**
  - If the service did not answer, the confirmation no longer reads as if no changes were waiting.
    It says that this is not known.
  - If your sign-in could not be removed from the keyring, a dialog says so and offers to try
    again. Before, the sign-in page appeared while the sign-in was still saved.
  - If Proton did not confirm that the session ended, a notice says where in your Proton account
    you can end it.
- **A public link's settings change only when you save them.** Before, choosing Editor changed
  the link at once, so anyone holding a viewer link could edit before the password you were about
  to add was set. Removing the password also took effect at once. Now the role, the password and
  the expiry are sent together by "Save Link Settings". Above that button is a line that says how
  the link will work. Closing the dialog sends nothing. When you create a link, Enter in the
  password field moves on to Expires instead of creating the link.
- **The Share dialog no longer shows a public link's address until you ask.** The row is titled by
  what the link does, for example "Public viewer link", with how it works below. The eye button
  shows the address, and reopening the dialog hides it again. An expired link offers no Copy;
  "Edit Expiry" opens its settings instead. In Shared by me, an expired link's menu leads with
  "Edit Link Expiry…".
- **Find Similar Photos counts files as well as photos.** A shot stored as a RAW and a JPEG moves
  both to Trash. The footer now reads, for example, "Move 1 photo (2 files) to Trash", and each
  card shows what its shot is stored as, such as "RAW + 1 more file". Each card says whether the
  photo stays or moves to Trash, and each set's heading says how many of the set stay. A set wider
  than the window still shows what happens to it.
- **The search window shows recent Drive files only to the account that opened them.** Before, an
  empty search listed the last files opened from any account signed in on this computer. Now
  each Drive file is remembered with its account. Recent Drive files from before this change are
  no longer shown, because nobody can say whose they are. Preferences → Apps adds "Remember
  recent files" and "Clear recent files", and a clear takes effect the next time the window
  opens. See [Configuration](reference/configuration.md#prompt) for `remember_recent`.
- **Dragging onto a folder in Files says what the drop will do.** A label over the view reads, for
  example, "Move 3 items to “Receipts”" for rows dragged within the app, and "Copy 3 items to
  “Receipts”" for files dragged from a file manager browsing the drive. Files from elsewhere read
  "Upload…". It also says how many items can't go there, such as the folder itself in a
  selection.
- **A mirrored file whose upload went unanswered no longer gets a conflict copy of its own
  edit.** Proton Drive can make a file and lose the answer. If the file was then written again
  before the next sync, for example while the daemon was stopped, that sync saw two different
  files under one name. It kept this computer's newer edit as a conflict copy next to its own
  first upload. Now an upload that hears no answer keeps the digest of the bytes it sent. When
  Proton Drive holds exactly those bytes, the newer edit goes up as a new version of that file.
- **A stop ends the loops that follow Proton Drive's change feed before the daemon exits.**
  The loops that read the Drive and photos event streams, and the gallery refresh, kept
  running after every other service had stopped, and could still write to the database while
  the process exited.
- **A synced folder whose folder on Drive is in the trash no longer blocks attaching another.**
  Until it was removed, every `pdfs sync attach` failed with "remote sync folder is in the trash",
  whatever folder it named (B299).
- **An edit in a synced folder whose upload lost its answer is no longer kept as a conflict copy
  of itself.** When the file on Drive has the same size and content as the local one, the
  next sync records it as in step instead (B298).
- **A busy database no longer stalls reads or piles up threads.** A read that cannot get its own
  connection fails instead of waiting behind a long write. `pdfs diagnostics` reports the
  number of queued operations as unknown when the database does not answer in time, and no
  longer starts a new thread for every report while it waits (B296).
- Files dragged in from a file manager on Wayland upload. The compositor offers
  such a drag as a move at first, and My files, answering only to a copy, refused
  it without a word. It now asks for a copy, which the compositor then picks.
- Files dropped from a file manager onto a row of My files no longer fail: dropped
  onto a folder they upload into that folder, and dropped onto a file they upload
  into the folder on screen, as a drop onto empty space always did. Moving rows
  onto a folder inside the app works as before, and now takes the whole selection.
- A cold mount whose account keys cannot open My Files waits for Retry or a fresh sign-in (#40).
- Sign-in failures with Proton code 2028 now give consistent recovery guidance in the desktop app and CLI (#39).

[4.4.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.4.1
[4.4.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.4.0
[4.3.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.3.1
[4.3.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.3.0
[4.2.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.2.0
[4.1.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.1.0
[4.0.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.0.0
