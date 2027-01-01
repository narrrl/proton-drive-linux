# Changelog

All notable changes to the Linux client since the 1.0.0 release. Format follows
[Keep a Changelog](https://keepachangelog.com/1.1.0/); versions follow semver, and every
release is tagged `vX.Y.Z` with `Cargo.toml` and `packaging/PKGBUILD` in agreement.

`Schema:` lines record the SQLite `SCHEMA_VERSION` (`pdfs-store/src/db/migrations.rs`) a
release ships. Migrations are forward-only — a database written by a newer client is a hard
refuse-to-open, not a downgrade, so rolling back a release means restoring the cache from
scratch (user data in `staging/` and `recovery/` is never touched by this).

## [Unreleased]

### Added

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
  file was built ([Check a download](INSTALL.md#check-a-download), B65).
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
  [Service managers](INSTALL.md#service-managers) has the details.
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
  Windows adapter can read a range without a FUSE handle ([WINDOWS.md](WINDOWS.md) step 3).
  Reads through the mount behave as before.
- **Folder listings and exact file sizes move into `pdfs-vfs`.** What a folder lists, merged
  with what the queue has not sent yet, and the exact plaintext size of each file are a
  `pdfs-vfs` service now, so a Windows adapter can make placeholders from them
  ([WINDOWS.md](WINDOWS.md) step 4). Listings through the mount behave as before.
- **Remote changes come from a `pdfs-vfs` feed.** The Drive event cursor, the skipping of an
  event seen twice and what each event means for the files shown are a `pdfs-vfs` service now,
  so a Windows adapter can catch up after a restart from the same stored cursor
  ([WINDOWS.md](WINDOWS.md) step 5). The mount applies remote changes as before.
- **A whole local file becomes a revision.** `pdfs-vfs` takes a closed local file and the remote
  revision it was made from and queues it as the file's next revision, with the same conflict
  check and the same supersede of an edit still queued as a close through the mount. Cloud Files
  sees only whole files changing on disk, so this is what a Windows adapter uploads local edits
  through ([WINDOWS.md](WINDOWS.md), what `pdfs-vfs` still lacks, item 4). Nothing changes on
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
  Cloud Files API ([WINDOWS.md](WINDOWS.md)). CI runs `pdfs-vfs`'s tests on a Windows runner.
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
  [`server_url`](CONFIGURATION.md#server_url).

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
builds them in `pdfs-daemon` (see [Architecture](ARCHITECTURE.md#40-from-one-daemon-to-composed-services)).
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
  before. The service reads it at start. See [Configuration](CONFIGURATION.md#small_uploads).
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
  opens. See [Configuration](CONFIGURATION.md#prompt) for `remember_recent`.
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

## [3.10.0] — 2026-11-22

Schema: **47**. The trash table gets an index on the original folder, and its stored rows are
dropped once so they are read again with real deletion times.

### Added

- `pdfs sync flush` waits until every queued change is on Proton Drive, retrying
  failed ones at once. It exits 3 when what is left needs you and 4 on `--timeout`.
- While changes are queued that only this computer has, the daemon holds off a
  shutdown through logind, and desktops show "Sending N changes to Proton Drive" in
  their power-off dialog. Changes waiting on you never hold it up (B66).
- Signing out, in the app or with `pdfs logout`, says how many changes are not on
  Proton Drive yet. They stay on this computer and are sent after the next sign-in.

### Changed

- The Trash page shows the folders things were deleted from. Open one to see what
  was deleted there, and open a deleted folder to see what it held. A switch in
  the header goes back to one list, and a search box finds anything in the trash
  by name. Restore and Delete Permanently work on a whole folder row. `pdfs trash`
  takes `--by-folder`, and `--folder UID` for a deleted folder.
- The trash loads faster: a refresh reads only what is new, without unlocking file
  keys, and shows the time each item was deleted as Proton Drive reports it.
- The Places map draws an offline basemap, the one Proton Gallery shows: seas by
  depth, lakes, rivers, built-up areas, borders and town names, in light and dark,
  rendered in the background through `proton-map-rs`. It ships with every package
  (about 25 MB, fetched by `scripts/fetch-basemap.sh` against a pinned SHA-256) and
  sends no request. The street map stays opt-in and replaces it when turned on.
  Without the file the map falls back to the coarse outlines.
- A Google Photos import uploads two photos at once instead of one, while the next
  photo is read out of its archive. Live-photo videos still go after their stills, and
  cancelling still lets the uploads in flight finish.
- proton-sdk 0.12.4: thumbnails need fewer requests to Proton (0.12.3), and the SDK
  can list photos that have no thumbnail (0.12.4).
- Signing in runs through `proton_sdk::login` (proton-sdk 0.12.2), the sequence Proton
  Gallery and Proton Stream use too. The stored session, the lock/unlock choice for two-password
  accounts, the three mailbox-password tries and the messages stay as they were.
- An account whose only second factor is a security key now gets a clear message at
  sign-in instead of a code prompt that could only fail.
- Block fetches shared by concurrent readers now use `SingleFlight` from
  `proton-media-rs`, the same code Proton Stream uses. Same behaviour: one
  download per block, every reader gets its result, and a reader whose fetch was
  cancelled downloads the block itself.
- The shared Gallery engine now comes from the `proton-gallery-rs` and
  `proton-gallery-app-rs` crates on crates.io instead of a pinned Git revision of
  Proton Gallery. Builds, vendoring and the Nix package no longer fetch from Git.
- RAW+JPEG grouping, Google Takeout reading, EXIF capture times, look-alike
  detection and the offline town lookup now come from `proton-gallery-rs`,
  shared with Proton Gallery. No behaviour change.
- The keyring code (one Secret Service connection that reconnects after the provider
  restarts, B285, and replacing the session item instead of editing it, B291) now comes
  from `proton-auth-rs`, shared with Proton Gallery and Proton Stream. No behaviour change.
- Config, machine-id and mount-failure files are written through `proton-base-rs`'s
  atomic writer (temporary file, sync, rename, directory sync). The mount-failure file
  is now synced before the rename too, so a crash cannot leave it empty.

### Fixed

- A resize of an open file in the mount that the disk refused, for example a grow on a full disk,
  failed with nothing changed. It used to succeed, and the file then had a length and content the
  disk never held (B295).
- A large trash listed only its first items and never refreshed, and Empty Trash
  never emptied it (B293). Empty Trash no longer reports the server's "Accepted"
  answer as an error. Needs proton-sdk and proton-drive-rs 0.12.6.

## [3.9.0] — 2026-11-19

Schema: **46**. Photos adds a local database migration for incremental metadata sync.

### Added

- Open **Drive galleries** in Photos → Albums to browse saved My files folders and their
  subfolders, choose album covers, and manage public links. Saved galleries and
  covers sync with Proton Gallery on desktop and Android.
- Unlock hidden albums from the Albums view with your Linux sign-in.

### Changed

- Photos uses Proton Gallery's justified row planner. The Photos viewer starts
  and seeks through supported videos without caching the whole original.
- Gallery-hidden albums and their contents are filtered from Photos and Drive
  Galleries until unlocked.
- Photo grids defer work for off-screen tiles and keep the viewed photo anchored
  during zoom.

### Fixed

- Unlocking Hidden albums keeps the private view open while its albums load.
- Hovering over an album highlights its card without shading the surrounding grid cell.

## [3.8.1] — 2026-11-19

Schema: **45**. No database migration in this release.

### Changed

- Refreshed the application icon and project artwork, and updated the documentation screenshots.

### Fixed

- The cache skips pinned files when looking for space to reclaim and reapplies the configured
  limit when the service starts. Pinned files and recovery data are preserved.
- Trashing a folder waits for queued moves out of it, including moves from nested subfolders.
  If a move is blocked by an item or folder already in Trash, Sync and `pdfs sync issues`
  identify what to restore before retrying.
- The system tray displays a warning icon when sync needs attention or the session has expired.
- Updated the Proton SDK to 0.12.1 so a fast local clock no longer causes Proton to reject
  uploads of new files and photos.

## [3.8.0] — 2026-11-14

Schema: **45**. Synced folders now tell device backups apart from folders attached to My files.
Existing folders stay device backups. Older builds cannot open the upgraded database.

### Added

- **Excluded files, opening files and the search launcher in Preferences** (#99). Settings that
  could only be changed in `config.json` now have a place in the app:
  - **Sync → Excluded Files**: the patterns every synced folder leaves out. Add your own, such as
    `*.db` or `build/`, and turn each built-in pattern on or off. A change applies at once.
  - **Sync → Conflict Copies**: whether identical conflict copies are only reported, moved to the
    trash, or not looked for.
  - **Apps → Open Files With**: which program opens which kind of file, in order, optionally in a
    terminal, for example `nvim` for text files. A change applies to the next file opened.
  - **Apps → Search Launcher**: whether `pdfs-prompt` opens its own window, your dmenu-style
    launcher (rofi, wofi, fuzzel, bemenu) or fzf in a terminal.

  The Sync page's Folders view lists **Excluded Files** under the folders: how many patterns
  apply to all of them and to each one, and **Add Pattern** to add one for all synced folders or
  for a single folder. A folder's own rules (its `.pdfsignore`) open in an editor, also from the
  folder's menu. It checks every line as you type, tells you whether a path is synced and which
  pattern decides, and asks before replacing rules that changed on another computer meanwhile.
  `pdfs sync ignore list|add|remove|reset|check` does the same from a terminal, and `--folder`
  picks a single folder.
  `pdfs-app --page preferences-sync` (or `-apps`, `-storage`, plain `preferences`) opens
  Preferences at that page.
- **More clutter left out of synced folders by default**: `desktop.ini`, `.directory`, trash
  folders, `.fuse_hidden*` and `.nfs*` leftovers, partial downloads (`*.part`, `*.crdownload`),
  Kate swap files and office lock files. This only changes folders where you never set your own
  list. Leaving a file out never deletes its copy on Proton Drive.
- **An install without a package, for immutable distributions** (#99). The release `.tar.gz` now
  carries everything around the programs and an `install.sh` that installs them into your home
  folder, no root needed: `~/.local` for the programs, menu entry, icon, translations and shell
  completion, `~/.config` for the service and the tray's login entry. It checks the libraries
  first and names the packages to install, refuses to install next to a package of the client,
  updates in place (restarting a running service) and removes itself with `--uninstall`, leaving
  settings and data alone. The app finds its translations and the tray beside its own program, so
  nothing has to be on the `PATH`. [Installation](INSTALL.md) also shows how to layer the COPR
  package on Fedora Atomic (Silverblue, Kinoite, Bazzite, Bluefin).
- **Sync a local folder with a folder you already have in My files** (#67, #77).
  `pdfs sync attach ~/Work --to Work` keeps `~/Work` an ordinary local folder and syncs it both
  ways with My files/Work. The first sync uploads files that are only on this computer, downloads
  files that are only on Proton Drive, and keeps both versions of a file that differs: the one on
  Proton Drive keeps its name, and the local one becomes a conflict copy next to it and is
  uploaded too. Attached folders are always kept on this computer, never online only. They are
  listed apart from device backups and are not part of the device profile used to restore another
  computer. Stopping one keeps both copies, and `--delete-remote` is refused for it. If the folder
  on Proton Drive is trashed or moved out of My files, syncing stops with an error and the local
  files stay. Attaching a folder is done from a terminal for now.

- **Tab completion for `pdfs`** in bash, zsh and fish, installed by every package. Besides
  commands and options it completes paths in My files (`pdfs pin Doc<Tab>`) and what the running
  service knows, each with a description: synced folders, queued changes, computers, trash, albums,
  items shared with you, invitations, bookmarks and conflict copies, and once a path is typed, the
  file's versions or the share's members and link. Without the service it still completes commands
  and options. Elvish and PowerShell load it from `pdfs completions SHELL`, and so does a source
  build; the [command-line reference](CLI.md#shell-completion) has the line for each shell.
  `pdfs share` and `pdfs share-role` now check the role (`viewer`, `editor` or `admin`) before
  sending the request, and `pdfs public-link` does the same for `viewer` and `editor`.

- **Video thumbnails in My files, Shared, Trash and the launcher**, as in Photos, with a play
  badge in the grid. A video's thumbnail is the one its uploader attached when it has one.
  Otherwise the daemon takes a frame with ffmpeg from the start of the file, plus an MP4's
  index, and never downloads more than about 16 MiB of a video for it, however large the
  video is. **Build Thumbnails** covers videos too (B283).

- **A new layout for Photos.**
  - The grid shows every photo at its own shape, in rows that fill the width (portraits
    are no longer cropped to squares). **Square Tiles** in the page menu brings the even
    grid back, and the Year zoom stays square.
  - Timeline, Albums and Places switch in the header. The filters take one row, which
    scrolls sideways in a narrow window.
  - The section you are in floats over the top of the grid once its heading has scrolled
    away. Headings are larger, and a check beside each one selects the whole day, month or
    year.
  - Selection mode works as in other GNOME apps: the header shows the count and
    **Cancel**, and a bar along the bottom has these actions:
    - **Add to Favorites**, or remove them when every selected photo is already one;
    - **Add to Album**;
    - **Remove from Album**;
    - **Save Copies**, into a folder you pick, never overwriting a file;
    - **Move to Trash**.
  - Favorites carry a star on their tile, and a video waiting for its thumbnail shows a
    video glyph.
  - New icons for Photos, albums and the slideshow.
  - **Upload** takes several photos and videos at once, and you can drop files onto the
    timeline to upload them.
  - The zoom level and the tile shape are remembered between runs.
  - In the photo viewer, the details panel lies over the photo when the window is
    narrow instead of squeezing it.

- **Larger icons in My files.** The icon size slider goes up to 256 px, big enough to
  tell photos apart by their thumbnail. Ctrl+scroll, Ctrl+plus, Ctrl+minus and Ctrl+0
  change it too, and the size is remembered between runs.

- **Back takes you to where you were.** Back, Forward and Up in My files return to a folder
  scrolled where it was left, with the same items selected, and closing the photo viewer scrolls
  the grid to the photo it was showing. Alt+Left and Backspace go back a level in Shared with me
  and Computers and leave an open album or place in Photos, as Escape does too.

- **Share photos, and more in the photo viewer.**
  - **Share…** in a photo's menu and in the viewer's ⋮ menu opens the usual Share dialog: invite
    people or make a public link. It is not offered for a photo in an album someone else shared.
  - **Copy Image** (Ctrl+C) puts the photo on screen on the clipboard.
  - A strip of thumbnails along the bottom of the viewer shows the photos around the one on
    screen; click one to jump to it. It fades with the other controls and stays hidden during a
    slideshow.
  - The line under the date names the town the photo was taken in, when it is known.

- **Drag photos out of Photos.** Select photos, then drag one of them into a file manager, a chat
  or any app that takes files. The photos download when dropped and arrive under their own
  names. A drag that starts on a photo that is not selected still selects, as before.

- **Upload progress in Photos.** Uploading several photos at once shows "Uploading 3 of 12
  items…" with a progress bar above the timeline, instead of a single toast at the start.

- **Videos and music play in the app.** Opening a video or a song in My files, by a double-click
  or **Open**, plays it in a player window, streamed from the mount like before. **Open With…**
  still hands it to another player, and the separate **Play** item is gone. When the file can't
  be played (a codec GStreamer lacks), the window says so and offers **Open With…**. Both this
  player and the one in Photos gained a fullscreen button, fullscreen on a double-click,
  **Repeat** in the ⋮ menu, `K` to play and pause, `J` and `L` (or Shift+←/→) to jump
  10 seconds, and `M` to mute. The volume carries over from one video to the next, and the
  thumbnail strip in Photos stays off a video, where it covered the seek bar.

- **Album covers for songs.** A song in My files, in search and in Shared shows its cover as its
  thumbnail, and the player shows it above the controls instead of a music note. The cover is the
  picture in the song's tags (MP3, FLAC, Ogg, Opus, M4A, WAV, AIFF, WavPack, Monkey's Audio), or
  else a `cover`, `folder`, `front` or `album` image (`.jpg`, `.png`, `.webp`) in the same folder.
  Only the song's tags are downloaded for it, not the whole song. Songs uploaded from this computer
  carry their cover as their thumbnail, so they show it at once on other devices too. A cover
  image added to a folder later is picked up once the song changes or the service restarts.

- **Resume a Google Photos import** (B288). The archives and the outcome of the last import are
  kept, so an import cut short by a restart or a reboot no longer has to be set up again. The
  Import page offers **Resume**, and `pdfs import-google-photos --resume` does the same. Photos
  that are already uploaded are skipped as before.

- **More pages to open the app on.** `pdfs-app --page` also takes `albums`, `places`,
  `places-map` and `sync-folders`.

### Changed

- **`proton-sdk` and `proton-drive-rs` 0.12.0.** Timestamps are converted where they enter
  from the SDK, and a photo keeps its own modification time now that it no longer follows the
  capture time. 0.12.0 fixes the photo duplicate check and failed-upload drafts below.

- **The Google Photos import brings more of the export along** (B289).
  - Places from Google Photos are kept, so imported photos show up under **Places**.
  - Live photos and Pixel motion photos stay one photo: the video is filed with its still and
    takes its date. The `.MP` half of a motion photo is no longer skipped.
  - Only the Google Photos part of an export is imported. Files from Google Drive, YouTube and
    other services in the same Takeout stay out of the timeline.
  - A photo without a date of its own is dated by its file name and then by its EXIF before
    the day it reached Google Photos.
  - Favorites are also set on photos that were already in Proton Photos.

- **The import reports what it is doing** (B288). The Import page shows the current step
  (reading, checking for photos you already have, uploading, sorting into albums), the counts
  so far, and a progress bar that reaches the end. A scan says how many photos and how much
  data an import would upload. `pdfs import-google-photos --wait` prints its progress, and
  `pdfs import-status` shows the step.

### Fixed

- **Two programs changing settings at once no longer lose one of the changes** (B292). The app,
  the tray and the service now change `config.json` under a lock, so for example a new cache
  size saved by the service and the window size saved by the app both stay.
- **Resuming a Google Photos import no longer fails at once** (#94, B286, B287). A photo upload
  that was cut short left a draft behind, and every later run stopped with
  `check for existing photos: serialization error: invalid type: null`. Such drafts are now
  skipped by the duplicate check and replaced by the next upload of that photo, also after
  signing in again. A failed upload removes its draft.

- **One bad archive or error no longer ends the whole import** (B288). An archive that cannot be
  read is left out and named in the report, and the rest of the export imports. When an import
  stops early, it keeps the counts of what it did and still files the uploaded photos into their
  albums. A restart of the service while importing is reported as an interruption, not as a
  finished import.

- **Photos zoomed all the way out shows the whole timeline.** The first 200 photos fit on one
  screen there, and with nothing to scroll no more were loaded. More now load whenever the photos
  don't fill the window, also after a zoom or a resize.

- **Signed out after every reboot on Fedora 45** (issue #78, B284, B285, B291). Fedora 45 replaced
  the GNOME keyring with oo7, and the oo7 build it ships keeps a changed keyring entry only in
  memory: every refreshed sign-in the client saved was gone after a reboot, and the next start
  found one Proton had already retired. The client now saves the sign-in as a new entry that
  replaces the old one, which that oo7 does write to disk. It also no longer drops a refreshed
  sign-in when oo7 reports the entries of a locked keyring as missing, and it reconnects to a
  keyring service that restarted.

- **Thumbnails appear in the folder you are looking at as soon as they are made.** During
  **Build thumbnails**, the folder on screen kept its file icons until you left it and opened it
  again. Its tiles now fill in while the build runs, and the same goes for any tile whose
  thumbnail is made while it is on screen.

- **My files comes back after the service was killed for hanging** (B279). A killed service left
  its folders behind as dead mounts, and every restart then failed with `File exists` and retried
  forever without opening anything, until the mounts were cleared by hand. The service now clears
  a dead mount before it opens the folder. On a large account a restart that did open My files was
  killed again, because loading the account took longer than the 2 minutes the service has to
  report in. Startup now gets 10 minutes, and the 2 minutes apply again once the service answers.

- **Uploading many large photos no longer runs the computer out of memory** (B280). Every image
  upload decodes the whole picture to make its thumbnail, and up to 16 did so at once. A batch of
  100-megapixel photos took about 9 GiB, filled the swap, and the service was killed on every
  restart. Thumbnails now share 512 MiB between them: phone photos are still made side by side,
  and a very large photo waits and is made on its own.

- **Keep a file offline in an on-demand synced folder** (B281). `pdfs pin` and `pdfs unpin` now
  accept a path in a synced folder such as `~/Pictures`. Before, they only took paths under the
  Proton Drive mount, so the copy in the synced folder was downloaded again by every program that
  read it.

- **Files kept offline stay on this computer when they change elsewhere** (B282). A change from
  another device, even a rename, deleted the copy of a file kept offline, and nothing downloaded
  it again, so the next read downloaded it or failed without a network. Files added to a folder
  kept offline from another device were never downloaded. The copy now stays until the new
  version is downloaded, which happens on its own. Files kept offline are also checked at
  startup and when the connection returns, and failed downloads are tried again.

- **Large `.ts` recordings show and open as videos** (B283). An MPEG transport stream got the
  text icon, no thumbnail, and the `@text` open rule. It now gets the video icon, a thumbnail
  and the `@media` rule. A `.ts` of 1 MiB or more counts as a video, a smaller one stays
  TypeScript source, and the daemon checks the stream's sync byte before it takes a frame.

- **Videos over 256 MiB get a thumbnail** (B283). They never got one, and a smaller video was
  downloaded whole into memory for one frame.

- **A folder opens at the top.** A folder opened in My files, Shared with me or Computers could
  open scrolled to where its parent was left, often at the bottom. Another folder, a new search
  and a new Photos filter, album or place now start at the top, and a refresh keeps its place.

- **Closing a photo opened from the Places map goes back to the map**, not to the town's
  timeline.

- **Albums and Places stay on screen.** They could switch to the timeline by themselves when a
  timeline page arrived late, after an upload or after a trash Undo. Coming back to Photos no
  longer reloads the timeline and loses its scroll position, unless photos changed while it was
  out of sight. After an album or a place, the timeline came back unfiltered while the kind tab
  and the date still showed the filter.

- **A search in My files stays.** It was replaced by the folder's listing whenever files
  changed, on refresh and on coming back to the page, while the query stayed in the box.

- **The photo viewer's buttons are readable on any photo.** They were white on a see-through
  white, and vanished over a bright photo. The bar now keeps only the favorite star, the details
  and a menu, which names Slideshow, Save a Copy, Open With, Add to Album, Show on Map and Move to
  Trash in words where eight icons stood. A shot stored as more than one file shows a "RAW" or
  "Live" switch, or "2 of 3" for a burst, where an unlabelled icon was. The title reads
  "Wednesday, October 7, 2026, 13:42" rather than a timestamp. Delete asks first, as it does in
  the grid, and Alt+Left closes the viewer.

- **A date jump in Photos stops when you look elsewhere.** A jump still loading the timeline
  kept going after another filter, album or place was opened.

## [3.7.0] — 2026-11-02

Schema: **44**, unchanged.

### Added

- **The app and the tray say why your Drive does not open** (B263, #40). When the service runs
  but its mount keeps failing, the app shows **Can't open your Drive** with the last error and a
  **Retry** button, instead of "Connecting…" for as long as it lasts. The tray says "can't open
  your Drive", `pdfs diagnose` reports `mount: failing for …`, and
  `systemctl --user status proton-drive` shows the error as the unit's status.

- **`pdfs diagnostics` shows what the sync engine is doing**, in a new `sync engine:` line:
  idle, the folder it is on and for how long, or stopped. The journal warns when the engine has
  stopped, or when a pass makes no progress for 15 minutes (B259, #53).

- **`pdfs diagnose` reports more problems** (B268, #53): writes that keep failing, data that has
  waited a day or more to be sent, a paused sync, synced folders in error or conflict, and a
  control socket file that nothing listens on.

### Changed

- **A mount that keeps failing retries less often**, doubling from 5 seconds to every 2 minutes,
  instead of every 5 seconds forever (B263).

- **`proton-sdk` and `proton-drive-rs` 0.10.1.** Dependencies are updated, among them
  `rusqlite` 0.41 with a newer bundled SQLite.

### Fixed

- **My files no longer opens over a folder that already has files in it** (#67, B277). The files
  were hidden under it, not uploaded, and came back only when the service stopped, so they looked
  deleted. The service now waits until the folder is empty, and the app says why and offers to
  open the folder or choose another one. The folder picker in Preferences refuses a folder with
  files in it. **After upgrading:** if your `~/ProtonDrive` has files underneath, for example
  saved there while the service was stopped, My files does not open until you move them out.

- **The sidebar no longer says "Proton Drive isn't running" while the service is running**
  (B263, B277). When the service runs but cannot open My files, for example because its folder
  has files in it, the status at the bottom of the sidebar and on the Sync page now reads
  "Can't open your Drive" with the reason, like the page itself.

- **A synced folder stops instead of deleting when nearly all of it vanishes at once** (B270).
  The guard against a lost folder, such as a disk that is not mounted, stopped a pass only when
  every synced file was gone. One file left over was enough to clear it, and the next pass
  trashed everything else on Proton Drive, and on every other computer syncing the folder. A
  folder with 20 or more files and folders now also stops when nine in ten of them are missing,
  on this computer or on Proton Drive. **Sync From Scratch…** brings them back.

- **My Files opens for accounts whose address keys depend on an inactive account key** (B265,
  #40). The mount retried `missing key` forever. Address key tokens are now decrypted with every
  account key the password opens, and one address whose keys do not open no longer breaks the
  others.

- **A new folder starts its first sync at once** (B260, #53), instead of waiting until every
  other folder was walked again. A folder watch that failed partway is retried every 10 minutes
  instead of never (B262), and a folder removed and added again keeps its watch (B272).

- **A crash in one folder's sync no longer stops all syncing until a restart** (B259, #53). That
  folder shows a sync error, and the next pass tries it again.

- **A folder reads "waiting for first sync" until its first sync finishes**, instead of "up to
  date", on **Sync → Folders** and on the Computers page (B261, #53).

- **A large first sync goes on when one folder on Proton Drive fails to list** (B271, #46). It
  used to start over from nothing. The folder that failed is tried again on the next pass, and
  nothing under it is deleted.

- **A restore that skipped folders is reported as failed**, with the reason for each, instead of
  "restored 0 folder(s)" as a success (B269).

- **`pdfs sync list` and `pdfs devices list` show when a folder last synced as a time**, such as
  `synced: 11-01 22:07` in UTC like `pdfs activity`, instead of seconds since 1970 (B278, #46).

- **"You're offline" no longer appears for a cache or database error** when pinning, unpinning,
  searching or loading a folder (B266, #38). The app shows the actual error.

- **A save no longer fails with "Input/output error"** when the file is opened for writing just
  as its last change finishes uploading (B274).

- **`journalctl --user -u proton-drive.service -p warning` shows the service's warnings and
  errors** (B258, #53). Every line was stored at info level, so the filter showed nothing.

- **Stopping the service no longer ends with a panic in the journal** (B276).

- **A failed mount attempt stops the workers it started** (B264). They kept running beside the
  next attempt and held the database.

- **A new file reads without the network as soon as `pdfs status` shows nothing queued**
  (B257). A new file's upload counted as done before its bytes were cached, so a script that
  waited for an empty queue and then went offline could not read it. A new file deleted while
  open in that moment could also lose the bytes its open handle reads, which made a write or
  read through that handle fail with "Input/output error". The cache also removes leftover
  tags of evicted files when it opens.

## [3.6.0] — 2026-10-27

Schema: **44**, unchanged.

### Added
- **`pdfs diagnose` names the key that keeps My Files closed.** When you are signed in and the
  service does not answer, a new **Keys** section asks Proton which account and address keys
  open, which account key each address key depends on, and which address key the My Files share
  is encrypted to. It shows key IDs only, no secrets (#40).
- **A COPR repository for Fedora**, so `dnf upgrade` brings each new release:
  `sudo dnf copr enable narl-rs/proton-drive-linux`. Every release also ships the vendored crates
  as `proton-drive-linux-vendor-<version>.tar.xz`, which the COPR build uses offline (#42).
- **The app can tell you about a new release.** Turn on **Check for updates** in Preferences, and
  the app asks GitHub once a day and shows a banner with a **Download** button when a newer
  version is out. It is off by default, and not offered for packages that a package manager
  updates (COPR, the AUR, Nix) (#42).
- **Copy files and folders on Proton Drive**, without downloading or uploading them. In My files,
  right-click an item and choose **Make a Copy** to copy it next to itself, or **Copy To…** to pick
  another folder; **Copy To…** also works on a selection. From a terminal:
  `pdfs copy ~/ProtonDrive/report.pdf ~/ProtonDrive/Archive`. A folder is copied with everything
  in it, and a name already taken gets a " (1)" suffix. A file or folder with changes that have
  not synced yet is refused until they have.
- **Change a public link without getting a new one.** In **Share…**, open **Link settings** under
  the link to switch between Viewer and Editor, set, change or remove the password, and change or
  remove the expiry. The address stays the same, so people who already have the link keep it.
  From a terminal: `pdfs public-link update PATH ID [--role] [--password | --no-password]
  [--expires EPOCH | --no-expiry]`. `pdfs members` now also shows when a link expires.
- **Folder sizes.** **Details** shows how much a folder holds and how many items are in it, as
  Proton Drive counts it, including items in the trash. From a terminal: `pdfs du PATH`.

- **Sync a folder from scratch.** In a synced folder's menu on **Sync → Folders**, **Sync From
  Scratch…** forgets what was synced before and compares the folder with Proton Drive again. A
  file on one side only is copied to the other, and a file that differs keeps both versions.
  Nothing is deleted. From the terminal: `pdfs sync reset ID`.

- **`--json` for `pdfs members`, `pdfs du` and `pdfs public-link create` / `update`**, so scripts
  can read a link's id, role, password flag and expiry, and a folder's size and item count.

### Changed
- **Copying a file inside the mount is faster** when the computer already has the file, for
  example with `cp` or a file manager: the copy is made on this computer, about four times
  faster for a 256 MiB file, instead of going through the mount page by page. A file that is
  only on Proton Drive is copied as before. The copy is then uploaded as usual.
- **Reorganised documentation, now also on the
  [wiki](https://github.com/narrrl/proton-drive-linux/wiki).** A new
  [Getting started](https://github.com/narrrl/proton-drive-linux/wiki/Getting-Started) page and
  an [FAQ](https://github.com/narrrl/proton-drive-linux/wiki/FAQ). The user guide is split into
  pages for files, synced folders, Photos, sharing, computers, and the launcher and tray.
  Installation puts the COPR repository first for Fedora and explains updating and uninstalling
  for each kind of package. Each release publishes `docs/` to the wiki.
- **Acceptance cases for the 3.6.0 features:** `copy_file_range` over several calls and at
  offsets, `pdfs copy` (including B256), `pdfs du`, `pdfs public-link update`, Sync From Scratch,
  and the switch of an emptied mirror folder to on-demand (B255). `docs/TESTING.md` lists what to
  check by hand in the app.

### Fixed

- **A synced folder whose files were all gone from this computer no longer gets stuck** (#46).
  The sync still refuses to delete everything on Proton Drive, but a switch to online only now
  goes ahead and shows what Proton Drive has, instead of waiting for good. This includes a
  switch asked for right after the files went, which was refused with "… was deleted here but
  not on Proton Drive yet". To download the files again instead, sync the folder from scratch.
  Restoring folders also logs why it skipped a folder.

- **The first sync of a folder shows how far its scan got** (#46). Before anything downloads,
  the first pass reads every item on Proton Drive, which takes many minutes for a large folder.
  The folder showed only "checking for changes…" all that time, and `pdfs sync list` only
  `scanning…`, which looked stuck. Both now count the items checked so far.

- **Saved public links show the name of what they point at**, in the app and in `pdfs bookmarks`,
  instead of "Shared link". For a link with a custom password, the address no longer has the custom
  password stuck to its end, so it matches the link the web shows and the page asks for the
  password.

## [3.5.0] — 2026-10-16

Schema: **44**. Queued changes get an index by kind and name, and each synced file remembers the
version on Proton Drive it was synced at. Nothing is rewritten, and the upgrade takes a moment.

### Added
- **Several computers can sync the same folders.** On the Computers page, **Sync With This
  Computer…** on another computer, or `pdfs devices join`, makes this computer sync into that
  computer's backup alongside it, then offers its folders for syncing here. Both computers keep
  them in step, deletions included. Each computer now keeps its own settings backup in the
  shared backup, so they no longer overwrite each other (B252).
- **The app remembers its window size**, and whether it was maximized, between runs.

### Fixed
- **The app's window could not shrink to fit a small or scaled screen**, so the minimize,
  maximize and close buttons ended up off-screen. Below about 760 pixels the sidebar and the
  page now take turns, and every page fits in a window 480 pixels wide.
- **The app showed the sign-in page when the system keyring was locked or not running yet**, as
  if the sign-in had been lost. It now says that the keyring could not be read, and opens on its
  own once the keyring answers (B253).
- **A new version saved on another computer in the same second as an upload from here could
  be missed for good** when Drive had not listed the uploaded file yet. The first sync pass
  after upgrading reads each file's size from Drive once more to close this (B254).
- **An edit in a synced folder could replace one another computer had just saved.** The newer
  version from the other computer was left only in the version history. The edit is now kept as
  a conflict copy (B249).
- **A version saved on another computer while this one downloaded the previous version never
  arrived.** (B250)
- **Syncing a folder into one that already held a file of the same name and size took the two
  for the same file**, even when their content differed. The content is now compared, and a
  different file is kept as a conflict copy (B248).
- **Conflict copies now name the computer that made them**, for example
  `notes (sync-conflict laptop 1700000000).txt`, so two computers no longer make the same name
  (B251).
- **A folder deleted on another device took files with it that had never reached Drive.** A new
  file, an edit or an ignored `.git` in a synced folder was deleted along with the folder. Such a
  folder is now kept and created on Drive again (B211).
- **Files on Drive that could not be decrypted were deleted from the synced folder.** They read
  as deleted on Drive. They are now left alone and named in the activity feed, and a pass in which
  nothing synced is left on Drive is refused (B212).
- **An edit made while a synced folder was being checked could be deleted** when another device
  had deleted the file. It is now kept and uploaded (B213).
- **Deleting a synced folder sent another device's new files in it to the trash.** The folder now
  stays on Drive with them (B214).
- **A file name on Drive containing `/` or `..` could write outside the synced folder**, and made
  its folder in the mount fail to list. Such names are left out (B215).
- **A damaged database lost the changes still waiting to upload.** It is still moved aside and
  rebuilt, but queued changes, synced folders' state and files kept offline are copied out of it
  first (B216).
- **Search slowed down over time, and the database grew far larger than needed.** The search
  indexes are now compacted once a day; on one machine that took the local index from 317 MiB to
  20 MiB (B217).
- **`pdfs diagnose` and `pdfs cache inspect` froze the drive while they checked the database**,
  for half a minute on a large one. They no longer hold up anything else (B218).
- **Listing a folder shared with you could freeze the whole drive on a slow connection**, and so
  could folders of photos asking for thumbnails while the connection stalled (B219, B220).
- **Opening a large folder for the first time held up every other file operation on the drive.**
  (B221)
- **A full disk while saving a file was not reported.** The program saving it now gets the error
  when it closes the file. Copying a large file into the drive no longer stalls everything else at
  the end, `fsync` on a file opened for reading no longer fails, and `fallocate` modes the drive
  cannot honour are refused instead of corrupting the file (B222, B224, B227).
- **A damaged settings file was replaced with defaults at the next settings change**, losing the
  mount location and the ignore rules. Settings are no longer saved over a file that cannot be
  read (B223).
- **Google Photos import gave some photos another photo's name and date.** A photo without its
  own metadata file took a similarly named one's, and an edited copy took its original's name. An
  edited copy now takes its original's date and keeps its own name (B225).
- **Thumbnails of portrait photos lay on their side**, here and in Proton's own apps (B226).
- **A write could be lost to a power cut after the program saving it had closed the file.** Saving
  a change into the upload queue is now written through to disk (B229).
- **A partly written file whose upload answer was lost came back as a conflict copy of itself.**
  The retry now recognises its own upload (B228).
- **A file or folder created offline could merge with another device's of the same name** made
  while this computer was offline (B230).
- **A large upload under a low upload limit never finished.** It ran out of time on every try,
  took the drive offline and started over. Its time limit now allows for its share of the limit
  (B231).
- **Every reconnect sent all failed uploads again at once,** including those Proton had refused
  for a full quota or missing access, and failed uploads were retried no later than every two
  minutes. Refused uploads now keep their wait, which grows to five minutes, and retries are
  spread out (B237).
- **Signing out left the session valid on Proton.** It is now ended there too; `pdfs logout` says
  so when Proton cannot be reached (B233).
- **Any folder could be synced, the home folder included,** which uploaded the app's own cache
  and walked into the drive itself. The root of the file system, the home folder and the folders
  above it, the Proton Drive folder, the app's own data and folders inside or around another
  synced folder are now refused, also when restoring another computer's folders (B234).
- **Names with `&` or `<` showed as empty rows in the app**, and some names were drawn as
  formatting, for example shared items, computer names and link addresses (B232).
- **Photos imported from Google Photos, re-dated, or uploaded from the app had no thumbnail** in
  Proton's apps (B236).
- **Photos with no other date were filed under the day they were uploaded.** Their own EXIF date
  is now used, for Google Photos imports and for uploads from the app (B244).
- **Scanning a Google Photos export with a large folder took up to half a minute.** 10,000 photos
  now take a tenth of a second (B235).
- **Every photo opened in the viewer stayed in memory**, with its full-size image, until the app
  quit. The Share dialog leaked the same way (B241).
- **Opening a large photo froze the app** while it was decoded (B242).
- **The app froze when opening a file while the drive did not respond.** It now falls back to
  downloading the file after two seconds. Applications the app started also no longer linger as
  zombie processes (B243).
- **`pdfs import-google-photos --wait` and `pdfs redate-photos --wait` succeeded when the run
  failed.** They now exit with an error when the run failed, was cancelled or left photos failed,
  and the app shows why an import failed (B239).
- **`pdfs mount`, `login`, `unlock` and `logout` could be core-dumped with the account's keys in
  memory.** Only the background service was protected. A file named like an option, such as
  `--json`, also broke the file manager's "Keep offline" script (B240).
- **Signing in while the system keyring was locked froze the app window** until the keyring was
  unlocked (B246).
- **A program the background service started could keep it from being restarted when it hung**
  (B245).
- **The tray's transfer line was not translated** (B247).

### Changed
- **Draining a large batch of offline changes no longer slows down with its size.** The queue is
  indexed by name (schema 43, B238).
- **Release binaries are stripped of their symbols**: `pdfs` goes from 43 to 35 MB, `pdfs-app`
  from 24 to 19 MB and `pdfs-tray` from 12 to 8 MB.

## [3.4.1] — 2026-10-16

Schema: **42**, unchanged.

### Fixed
- **After a password reset, the drive never mounted and the app stayed on "Connecting…".** A
  reset gives the account new keys, and Proton locks the Drive volume that was encrypted to the
  old ones. The service then failed every start with `failed to decrypt: missing key`. It now
  starts a new My Files volume, as the web app does. The files in the locked volume can still be
  restored from [drive.proton.me](https://drive.proton.me) with the previous password
  (B210, [#40](https://github.com/narrrl/proton-drive-linux/issues/40)).
- **A blocked sign-in said the app version was no longer supported.** Proton refuses sign-in for
  a while after it suspects abuse, and its message then asks you to update. The app and
  `pdfs login` now say that Proton is refusing sign-in for now and that waiting helps
  (B209, [#39](https://github.com/narrrl/proton-drive-linux/issues/39)).
- **`pdfs diagnose` failed the `database` check on a fresh install.** The daemon creates the
  database after the first sign-in, so a missing one is now a warning.

## [3.4.0] — 2026-10-12

Schema: **42**, unchanged.

### Added
- **A binary cache for the Nix flake.** Every release and every build of `main` is uploaded to
  `proton-drive-linux.cachix.org`, so NixOS installs download the client instead of compiling
  it. See [Install → Binary cache](INSTALL.md#binary-cache).
  ([#37](https://github.com/narrrl/proton-drive-linux/issues/37))
- **Folders can be made available offline in the app.** The context menu, the details pane and
  the selection bar now offer it for folders too. Every file in the folder and its subfolders
  downloads in the background with its progress in the tray and the app, and pinned folders carry
  the offline badge. A file kept through its folder shows as available offline but cannot be
  made online only on its own. `pdfs pin` on a folder now returns at once instead of timing out
  on a large folder, and pinned files download to disk instead of into memory.

### Fixed
- **Removing the package left the drive mounted, and deletes there still reached Proton Drive.**
  The service kept running from the removed program, so deleting `~/ProtonDrive` afterwards moved
  its files to the Proton Drive trash. The .deb, .rpm and Arch packages now stop the service of
  every logged-in user before they are removed. Upgrades are not affected.
- **`pdfs move` between two locations could move a folder with a file open for writing in it**,
  when the file had been opened just after it first reached Proton Drive. The write then landed
  after the move. Such a move is refused now, as it always was meant to be (B207).
- **The Fedora package installed KDE packages on GNOME.** Its recommendation of KWallet is now
  only for Plasma, the GNOME keyring only for desktops other than Plasma, and the AppIndicator
  extension only for GNOME.

## [3.3.0] — 2026-10-11

Schema: **42**, unchanged.

### Added
- **A Nix flake for NixOS.** `nix build github:narrrl/proton-drive-linux` builds the client, and
  the flake's NixOS module installs it and runs the mount in every graphical session. Pin the
  input to a release tag such as `github:narrrl/proton-drive-linux/v3.3.0` to stay on releases.
  See [Install → NixOS](INSTALL.md#nixos-flake).
  ([#37](https://github.com/narrrl/proton-drive-linux/issues/37))

### Fixed
- **A failed photo upload said "You're offline" while everything else worked.** Only a failed
  connection now reads as offline. Other failures show what went wrong, and Upload is greyed out
  on an account without a photo library.
  ([#38](https://github.com/narrrl/proton-drive-linux/issues/38))
- **After an upgrade, the old version kept running in the background, and nothing said so.**
  Installing a package does not restart the service, so fixed bugs, such as an unreadable folder
  stopping a synced folder, came back until the next login. The tray, the app, `pdfs status` and
  `pdfs diagnose` now say when the service is older than the app, and the tray and the app offer
  to restart it. ([#33](https://github.com/narrrl/proton-drive-linux/issues/33))

## [3.2.1] — 2026-10-11

Schema: **42**, unchanged.

### Fixed
- **Writing to a file again soon after a partial write could fail with an I/O error.** When the
  first write changed only part of a file this client had not read, a second write, or saving
  over the file, failed until the first one reached Drive. It now fetches the rest of the file
  and goes ahead.
- **A CAPTCHA could not be solved on hardened systems.** When the verification page cannot open in
  the app, as on secureblue, the app now offers it in your browser and continues the sign-in
  once you are done. `pdfs login` now handles a CAPTCHA the same way instead of failing.
  ([#29](https://github.com/narrrl/proton-drive-linux/issues/29))
- **The daemon kept several CPU cores busy while offline with changes queued.** Its upload
  workers checked the queue in a tight loop for as long as the outage lasted. They now sleep
  until the connection comes back. ([#35](https://github.com/narrrl/proton-drive-linux/issues/35))
- **An expired sign-in was shown as "offline" for good.** When Proton refuses the session, the
  tray now says "Session expired — sign in again" with a Sign In Again… item, the app shows the
  same with a button, and `pdfs status` and `pdfs diagnose` tell you to run `pdfs login`. Cached
  files stay readable and changes stay queued until you sign in.
  ([#35](https://github.com/narrrl/proton-drive-linux/issues/35))
- **The sign-in could be lost after `pdfs login`, `pdfs unlock` or a slow network.** The old
  daemon wrote its spent tokens over a new sign-in when it stopped, a timeout could drop a token
  refresh halfway, and a refresh was retried with a token Proton had already used. Each process
  now writes only into its own session, a refresh always finishes, and it is never repeated.
  ([#35](https://github.com/narrrl/proton-drive-linux/issues/35))
- **A sign-in refreshed while the keyring was locked was lost on the next restart.** The client
  now keeps retrying, holds the new tokens in the kernel keyring meanwhile, and the tray says
  "Sign-in not saved — unlock your keyring" until it is written.

## [3.2.0] — 2026-10-08

Schema: **42**, unchanged.

### Fixed
- **One unreadable folder stopped a synced folder from syncing at all.** A folder you may not
  read, such as a cache a container created, failed every pass, so nothing else in the synced
  folder reached Drive. Such a folder is now left out and named once in the activity feed, and
  everything around it syncs. A file deleted during a scan, and a name that is not UTF-8, no
  longer fail the pass either.
  ([#33](https://github.com/narrrl/proton-drive-linux/issues/33))
- **Switching a folder to online-only could delete files that were never on Drive.** Ignored
  folders such as `.git/`, symlinks, unreadable folders and files changed after the last sync were
  deleted with the local copy. The switch now refuses and names what is only on this computer.
- **Switching to online-only trashed synced files that had become ignored.** Adding a synced path
  to `.pdfsignore` and then switching moved it to the Drive trash. Ignoring never deletes now, as
  the user guide says.
- **A stopped share stayed on the Shared by me page for minutes.** Stop Sharing now takes it off
  the page at once, and an emptied share no longer shows with no people and no link.
- **The tray icon showed syncing every two minutes.** The routine check of a synced folder no
  longer counts as syncing. Only work that changes files spins the icon. An edit in one synced
  folder also no longer rescans all the others.
- **Right-click menus sometimes opened too short and had to be scrolled.**
- **The Share dialog looked unfinished.** Its buttons now sit under their sections instead of in a
  row of their own. The role is chosen beside the addresses, people show with avatars, and both
  sections show that they are loading.
- **Breadcrumbs spaced the "›" unevenly, and grid file names were broken with hyphens they do not
  have.**

### Changed
- **One main menu.** The menu button beside "Proton Drive" is gone. Preferences, Keyboard
  Shortcuts, About and Sign Out are all in the account row at the bottom of the sidebar. F10 opens
  it.

### Added
- **Move another computer's backup to this one.** **Move to This Computer…** on the Computers page,
  or `pdfs devices migrate UID`, moves every folder another computer backs up, for example an old
  Windows PC, into this computer's backup on Proton Drive. Then it offers them for syncing here. The
  folders move on Proton Drive itself, so nothing is uploaded again. The other computer stays in the
  account, without those folders.

## [3.1.2] — 2026-10-08

Schema: **42**, unchanged.

### Fixed
- **The app crashed when Proton asked for a CAPTCHA on hardened systems.** On secureblue, WebKit
  cannot start the sandbox for the verification page and ends its process, which took the app
  down with it. The page now opens in a separate window process: if that process fails, the
  sign-in stops with a message that says why, and TROUBLESHOOTING.md has a workaround.
  ([#29](https://github.com/narrrl/proton-drive-linux/issues/29))
- **On a fresh install the tray icon did not start.** The tray and the app now create their state
  directory themselves instead of waiting for the service to do it. This also lets the Takeout
  page remember staged archives before the first mount.
  ([#29](https://github.com/narrrl/proton-drive-linux/issues/29))

## [3.1.1] — 2026-10-07

Schema: **42**, unchanged.

### Changed
- **The client identifies itself with its release.** Sign-in and every API call used to send the
  fixed `external-drive-linux@0.1.0-alpha` and `proton-drive-linux/0.1.0`. If Proton retired that
  version, every release would fail to sign in at once and no update could fix it. The client now
  sends `external-drive-linux@<version>-stable` and `proton-drive-linux/<version>`. `app_version`
  and `user_agent` in `config.json` are optional overrides now. The fixed values that releases up
  to 3.1.0 wrote there count as unset and are removed on the next save. A value you set by hand is
  kept.
- The About dialog shows the release version, and its debug info shows the identity that is
  actually sent.

## [3.1.0] — 2026-10-07

Schema: **42**, unchanged.

### Added
- **Two-password accounts.** An account with a separate mailbox password now signs in: the app
  and `pdfs login` ask for it after the login password and check it against the account, so a
  typo is a retry and not a daemon that never mounts. The mailbox password is never stored.
  What it unlocks is kept in kernel memory for the login session, so it is asked for once per
  session and is gone after a reboot or when you log out of the machine.
- **`pdfs unlock` and `pdfs lock`.** `pdfs unlock` enters the mailbox password of a locked
  account and starts the daemon's mount; `pdfs lock` forgets it again. `--remember` on `login`
  and `unlock` (and the "Keep unlocked on this computer" switch in the app) keeps the unlock in
  the system keyring instead, so the daemon starts without asking; `pdfs lock --forget` removes
  it. Off by default: it gives up the separation a second password is for.
- **Locked state.** `pdfs status`, `pdfs diagnose` and the tray say when the account is waiting
  for its mailbox password, and the app asks for it when it opens.

### Changed
- **The keyring no longer holds a password.** The session blob keeps the keys' passphrases
  instead of the mailbox password, and a blob written by 3.0.x is converted on the first start.
  A stored password the account rejects (a two-password account that was signed in with only
  its login password) leaves the account locked instead of failing every start.
- **The daemon is not dumpable.** It holds the unlock in memory, so core dumps and same-user
  `ptrace` are off for it.
- **The offline cache is re-keyed** from the new secret, so the first start after the update
  reads it as cold and fetches the tree again once.

### Fixed
- **systemd killed a daemon that was only retrying.** `WatchdogSec` was answered only once a
  mount existed, so a daemon waiting for a login or retrying a failed mount was aborted after
  two minutes and restarted in a loop, hiding the error it logged. It now answers the watchdog
  while it waits. ([#26](https://github.com/narrrl/proton-drive-linux/issues/26))
- **A refreshed token could overwrite a newer unlock or revive a signed-out session.** Token
  rotation now updates only the tokens in the stored blob.

## [3.0.0] — 2026-10-05

Schema: **42**. The queue table is rebuilt so an id is never given out twice; queued changes
are kept. Queued changes get a column for the reason Drive refused them, and two for the
content a new file was sent with and where, and name their file and folder by local id as well
as by Drive's id. Stored files and folders name their parent
folder by local id too. A file or folder made on this machine that Drive does not have yet goes
by its local id, in the queue, the stored tree and pins alike.

### Added
- **Sync issues.** A change Drive refuses because the storage is full, access was taken away,
  its folder is gone, a folder limit is reached or Drive rejected it shows up at once as needing
  attention, with what it means and what to do, instead of after six failed attempts. The
  change stays queued and is still retried.
- **Export a queued file.** The Sync page's Export button and `pdfs sync export <id> <dest>`
  save a copy of a queued upload's content. The upload stays queued.
- **`pdfs sync issues`** lists the changes that need attention; `pdfs sync queue` shows the
  issue next to each change.
- **Discard a queued change.** The Sync page's Discard button and `pdfs sync discard <id>` drop
  a change Drive will not take and undo it here: a new file or folder goes, anything else goes
  back to what Drive has. Export a file first to keep its content.
- **Sync issues show on the file.** A file or folder with a change Drive refused carries a
  warning badge in the file browser, and its tooltip says what it means and what to do.

### Changed
- **Making, renaming and deleting through the mount no longer waits for Drive.** A new folder,
  a new file, a rename or a delete is recorded locally and the call returns at once; the queue
  sends it, as it does offline. `"local_first": false` in `config.json` brings back the old way
  for this release.
- **The queue sends up to 16 changes at once instead of 3.** A thousand new files in a hundred
  folders reach Drive about three times as fast on a LAN, and four times as fast on Wi-Fi.

### Fixed
- **A file made under the name of a file whose upload is still going out keeps its name.** It
  no longer lands as a conflict copy, and the mount no longer shows that copy's name (B154).
- **A change to a file no longer lands as a conflict copy of itself when the link loses Drive's
  answer to its upload** (B155).
- **A file written again while its upload was being retried no longer lands as a conflict copy
  of itself when the link lost Drive's answer to the first try** (B156).
- **Writing to a file twice in a row no longer fails with "Input/output error" when the link
  lost Drive's answer to reading back the file's last upload** (B157).
- **A file renamed twice in a row, while the first name was still taken, keeps the second name**
  (B158).
- **Opening a file right after the daemon restarts no longer fails with "Resource temporarily
  unavailable"** (B159).
- **A new folder, or a new empty file, reaches Drive at once**, not up to half a minute later
  (B160, B192).
- **A file moved while it was still being uploaded keeps its new name in the mount** on a slow
  link (B161).
- **A folder removed and made again at once keeps what goes into it.** It used to be created
  inside the removed folder and was trashed along with it (B162).
- **A new file no longer reads as empty just after it is uploaded.** Drive can list it a moment
  before its contents are committed, and the mount took that answer (B163).
- **A folder no longer lists a new file twice while it is uploaded.** A listing taken as the
  upload landed showed it both as Drive had it and as the queue did (B164).
- **Stopping the daemon no longer hangs until systemd kills it.** A stop waits up to 10 s for
  work in progress, then exits and logs what was still running (B165).
- **A folder no longer drops or empties a new file while others are uploaded.** A file whose
  upload landed while the folder was being listed was missing from that listing, or listed as
  empty (B166).
- **The mount comes up faster on a large Drive.** Rebuilding the folder listings from the cache
  took close to 2 s with 37,000 files at every start (B167).
- **Files deleted with their folder while uploading stay deleted.** The mount no longer tries
  to upload them to the top of your Drive instead (B168).
- **Stopping the daemon during a folder sync no longer waits for the sync.** The uploads in
  progress finish, and the rest waits for the next start (B169).
- **Writing to a file again just as its upload finishes no longer fails.** A write right after
  it failed with "Input/output error" (B170).
- **A file deleted while its upload was retrying is removed from Drive right away.** It no
  longer waits for the upload's next retry (B171).
- **A file deleted just as it reached Drive is removed from Drive too.** It no longer stayed
  there, and the next file with that name no longer became a conflict copy (B173).
- **Renaming a file just as it reaches Drive no longer fails with "Permission denied"**
  (B174).
- **A file replaced by a rename just as it reached Drive is removed from Drive too.** It no
  longer stayed there, and the next rename of its name no longer moved it instead (B175).
- **A write closed just as its file reached Drive is no longer lost** (B176).
- **Opening a folder just as it reaches Drive no longer fails with "Input/output error"**
  (B177).
- **Deleting a folder while sync is paused no longer leaves a queued change behind** for a
  file in it that was never uploaded (B178).
- **A file read just as it reaches Drive no longer reads empty** (B179).
- **Stopping the daemon no longer takes 10 seconds more than it needs** when an idle upload
  worker missed the stop (B180).
- **A folder made while offline or with sync paused no longer fails with "Input/output
  error"** once it is refreshed or the connection comes back (B125).
- **The daemon no longer hangs when a file being read changes on Drive** (B130).
- **The Activity page says in your language why an edit was kept as a conflicting copy**,
  instead of the daemon's English (B181).
- **A file written after a restart no longer lands as a conflict copy of itself** when the
  connection dropped just as it first reached Drive (B182).
- **A file deleted after a restart is removed from Drive too** when the connection lost Drive's
  answer to its upload and the file was written again meanwhile. It no longer stayed there and
  turned the next file under its name into a conflict copy (B183).
- **A file renamed while the connection lost Drive's answer to its upload lands once.** It no
  longer stayed on Drive under its old name too, or, when deleted, under its old name alone
  (B184).
- **A new file written again just as it starts uploading no longer waits out a retry** before
  it reaches Drive (B185).
- **A file deleted while open can still be read and written until it is closed**, offline too.
  A write into it no longer failed with "Input/output error" (B186).
- **An uploaded file no longer leaves a copy of itself in the cache** until the next start
  (B187).
- **Changes that failed during a short outage go out soon after the connection is back**, not
  after a retry delay of up to five minutes (B189).
- **A file saved just before the daemon stops reaches Drive** with what was written. It could
  keep its old content, or stay empty (B190).
- **A file renamed just as its upload finished keeps its new name.** The mount no longer showed
  the old name, and a second rename no longer failed with "No such file or directory" (B152,
  B172).
- **A change that waits for a name to be freed no longer waits seconds after it is.** A rename or
  upload over a file being deleted goes out as soon as the delete lands (B153).
- **A file deleted right after it was made no longer stays on Drive when the link lost Drive's
  answer.** The node Drive made is trashed (B151).
- **A new file no longer lands twice when the link loses Drive's answer to its upload.** The
  file Drive made is taken as it is, instead of a second upload as a conflict copy (B127).
- **A change to a file deleted elsewhere, together with its folder, no longer retries forever.**
  The conflict copy that keeps it now lands in the location's root (B150).
- **`pdfs rename` and `pdfs move` right after a change through the mount are no longer undone.**
  They are queued behind it, and they work on a file that has not reached Drive yet (B149).
- **A folder kept offline before it reached Drive stays kept offline.** Its pin was lost when the
  folder landed (B148).
- **A queued change no longer holds up the queue forever on a link that stops answering.**
  Sending a new folder, a delete or a file waits at most 20 seconds for Drive, plus time for
  the file's size, and then the queue treats the link as down and tries again.
- **A file deleted while its first upload is on the wire no longer stays on Drive.** The node
  the upload made is trashed as soon as it lands, so its name is free again (B129).
- **A delete queued while a rename is sent is no longer lost.** The rename landing could remove
  the delete from the queue, leaving the file on Drive (B137).
- **A file made offline over one deleted offline is no longer lost.** Its upload could take
  over the deleted file, and the delete then took the new bytes along with it (B128).
- **A file deleted while its upload is on the wire no longer comes back as a `recovered-…`
  copy** when another file is made right after (B133).
- **A file made where another one is leaving no longer lands as a conflict copy.** Its upload
  waits for the rename or trash that frees the name (B126, B138).
- **A file closed just as its first upload lands keeps its last write.** The write was refused
  and left in staging (B139).
- **Files made in a new folder are still there after a restart.** A folder that landed as the
  daemon stopped, or one listed from Drive while files in it were queued, came back empty
  (B132, B140).
- **A file renamed twice in quick succession ends up under the second name.** The first rename
  could land after the second and undo it (B141).
- **Renaming a new file just as its upload lands no longer fails with "Device or resource
  busy".** The rename goes to the file Drive made (B142).
- **A file whose upload landed just as the connection dropped no longer gets a conflict copy at
  its next save.** The daemon reads the file back once the connection returns (B143).
- **A rename whose target name was just freed no longer lands as a conflict copy.** The rename
  is sent once more under the name it asked for (B144).
- **Saving a download under its final name no longer fails with "Device or resource busy".**
  A file made a moment before was taken for deleted and dropped from the queue (B145).
- **A file renamed just as its upload lands keeps its new name.** The tree could take back the
  name Drive still had (B146).
- **A new file made under a name another file just left no longer takes that file's place on
  Drive.** Both could land on one node, and one file's content was lost (B147).

## [2.10.0] — 2026-10-03

Schema: **36**. Every node row gets a local id that never changes; existing rows keep their
row number as that id. Going back to 2.9 means rebuilding the cache. Requires `proton-drive-rs`
**0.7.2**.

### Added
- **Migration tests on real databases.** A database 2.8.2 wrote, with queued changes due,
  parked, failing, waiting for access and in flight, migrates with every change intact.
  `PDFS_MIGRATE_DB=<path> cargo test -p pdfs-core a_copy_of_a_real_database -- --ignored` runs
  the same check on a read-only copy of any database.

### Changed
- **A file keeps its inode number across daemon restarts.** Inodes are now the node's local id
  instead of a counter that started over on every run.
- **Every mount serves from one tree.** An on-demand sync folder used to keep its own copy of the
  nodes it showed, which background work had to visit one by one and could miss (B74). It now
  shares the tree with My files; only the root it starts at is its own.

### Fixed
- **A file renamed or moved while its first upload is on the wire keeps its new name and folder.**
  It landed under the old name and the rename was lost (B136).

## [2.9.0] — 2026-10-03

Schema: **35** (unchanged). Requires `proton-drive-rs` **0.7.2**.

### Added
- **Seeded simulation runs.** `cargo test -p pdfs-fuse --lib sim:: -- --ignored
  --test-threads=1` mounts one or more real FUSE daemons against an in-memory Drive that lags,
  drops, reorders and echoes like the real one. Each seed draws syscalls, link flaps and restarts,
  checks every answer against a POSIX model, and at the end checks that nothing was lost and the
  clients converged. CI runs them on pushes to main. They found B122 to B135.
- **More acceptance cases.** Regressions for B48, B80, B86, B88, B94, B95, B98, B102, B111, B113
  and B114 to B121, and a check that `pdfs` output into a closed pipe stays quiet. The console
  report has one line per case and a summary table, and `--journal-check` also fails on a
  conflict copy, a FUSE job held for long, or an authority re-read.

### Fixed
- **A new file moved or renamed before its first upload no longer lands as a conflict copy**
  next to its own empty original (B113).
- **`pdfs rm`, `pdfs rename` and `pdfs mkdir` take paths in on-demand folders.** They answered
  "is not under the mountpoint" for a path `pdfs move` took. `rm` and `rename` refuse a path that
  names a mount's root (B88).
- **`pdfs ls | head` no longer panics** with "Broken pipe". A closed stdout exits 0; any other
  write error exits 1.
- **A file removed, renamed or moved with `pdfs` stops resolving under its old name at once**,
  instead of for up to 30 seconds (B114).
- **`pdfs ls` and the app's file browser show a file's real size**, not its encrypted one
  (B115).
- **Trashing a folder also drops the creates queued in its subfolders.** One could stay queued
  with its bytes, or land in the root (B116).
- **An upload queued for a file `pdfs move` moved keeps its path** in `pdfs sync queue` and is
  no longer put off once after the resume (B117).
- **Creating a file or folder through the mount no longer fails with `ENOENT`** when Drive is
  slow to list what it made. The mount asks again, and queues the create if it still cannot see
  it (B118).
- **A file just written can be read without the network.** Its uploaded bytes stay cached, and
  `pdfs status` counts the upload as pending until they are (B119).
- **A file queued inside a folder that just landed is no longer put off** for five seconds
  (B120).
- **A move right after a rename lands.** It failed with `Input/output error` through the mount
  and with "out of date" from `pdfs move`, and a rename across folders took up to 10 seconds
  (B111, B121).
- **A rename across folders no longer fails with `Input/output error`** when the source folder
  holds the new name (B122).
- **A second write open on a file just written no longer fails** with `Input/output error`
  (B123).
- **After a replacing rename fails, the file it was replacing stays in the mount** (B124).
- **A write to a file whose create could not be read back no longer lands as a conflict copy**
  (B131).
- **A file just moved is found by its new path.** A lookup right after the rename could miss it
  (B135).

### Notes
- The simulation runs found bugs that are still open: B125 to B130 and B132 to B134 in
  `docs/BUGS.md`. The worst are B127 and B128 (a file created offline can land twice, or be lost
  when created over one deleted offline), B129 (a file deleted while its create is on the wire
  stays on Drive) and B130 (a read that a remote change invalidates can hang the daemon).

## [2.8.2] — 2026-10-01

Schema: **35** (unchanged). Requires `proton-drive-rs` **0.7.2**.

### Fixed
- **Folders shared with you no longer go missing when one person shared several.** When
  several accepted shares came from the same owner's volume, only the first appeared under
  Shared with me, and the rest were skipped with `missing key`. `proton-drive-rs` 0.7.2 resolves
  each shared root with its own key (B112, #25).

## [2.8.1] — 2026-09-30

Schema: **35** (unchanged). Requires `proton-drive-rs` **0.7.1**.

### Fixed
- **The service no longer starts before the desktop session.** `proton-drive.service` was
  wanted by `default.target`, which is reached before the desktop hands `DISPLAY` /
  `WAYLAND_DISPLAY` to the user's systemd. The first keyring call then started the Secret
  Service without a display; on KDE `ksecretd` crashed at every login and the first start of the
  service failed. The unit is now wanted by `graphical-session.target`. Existing installs switch
  over on the next sign-in or "Start on login" toggle, or with
  `systemctl --user reenable proton-drive.service` (#23).

## [2.8.0] — 2026-09-30

Schema: **35** (unchanged). Requires `proton-drive-rs` **0.7.1**.

### Added
- **`pdfs trash --json`** prints the trash listing as JSON.
- **The FUSE acceptance suite tests the signed-in account by default.**
  `scripts/fuse-acceptance.sh` with no arguments creates test folders in My files and new
  on-demand and mirror sync folders, runs every case in each, and removes all of it afterwards,
  also on a failure or interrupt. A run that dies is cleaned up by the next one. New cases cover
  block boundaries, unusual names, a deep tree, a wide directory, rename patterns, handle coherency,
  throughput and B100. `--offline-only` runs the account-free suite as before.

### Changed
- **The mount keeps working through a network drop.** When Drive stops answering, the daemon
  now marks itself offline within about 20 seconds instead of failing every call for up to two
  minutes. While offline, creating, renaming and deleting files and folders is queued instead of
  failing with `Input/output error`, folders list from the local cache, and a read that needs
  data from Drive waits up to 30 seconds for the connection. The daemon checks every few seconds
  for the connection to return, then uploads the queued changes. A file whose creation timed
  out but reached Drive anyway is taken over rather than uploaded again as a conflict copy.
- **A dead connection is noticed sooner.** `proton-drive-rs` 0.7.1 sends TCP keepalives, so a
  connection that died silently fails instead of waiting for its request timeout.

### Fixed
- **Truncating and then writing past the end no longer brings old bytes back.** The gap
  between the new end and the write now reads as zeros, as it should, instead of the file's
  earlier content. When that earlier content had not been uploaded yet, the file failed with
  `Input/output error` and its upload retried forever (B101).
- **A write made while a new file is first uploading is no longer lost.** Drive could keep an
  empty or older copy of a file written right after it was created, and closing a file held open
  across its first upload could fail (B101).
- **Removing a folder also cancels the pending uploads of the files inside it.** Before, an
  edit that had not reached Drive yet kept retrying against the trash forever and kept its
  staged copy on disk. `pdfs rm` now also drops what was queued for what it removes (B102).
- **A program reading a file keeps its data when another program replaces the file.** Saving
  over a file by renaming a new copy onto it (what most editors and `os.replace` do) made
  reads through handles already open on the old file fail with `Input/output error` (B104).
- **Short-lived files no longer come back as conflict copies.** A file deleted right after it
  was written, such as a SQLite journal, could be uploaded as a `recovered-…` conflict copy in
  the Drive root (B105).
- **Editors can save over a file several times in a row.** The fix for B104 could leave the
  upload of a replaced file queued, and the next save onto the same name failed with
  `Input/output error` (B106).
- **Renaming a file back right after renaming it no longer fails.** Drive can briefly call the
  second rename out of date, and the daemon now waits it out instead of returning an I/O error
  (B111).
- **Reading a freshly listed file no longer hangs.** When a read had to fetch the file's real
  size first, the daemon could wait on the read it was serving, and the program froze until
  the daemon restarted (B110).
- **Databases and other files kept open while written no longer read back empty.** When the
  folder was listed again while a file was still open, its size dropped to what Drive held,
  often 0 bytes, and SQLite reported `database disk image is malformed` (B109).
- **Deleting files during a mirror pass no longer marks the folder as failed.** A file removed
  after the pass planned its upload was counted as an error, so the folder showed `error` until
  a later pass (B108).
- **A read no longer hangs when the connection stalls.** A read that gets no answer from Drive
  within two minutes now fails with `Input/output error` instead of blocking the program for
  as long as half an hour (B107).
- **The trash no longer freezes after a server call hangs.** Until the daemon restarted, the
  trash kept showing the same entries, and a folder just deleted could not be found there to
  delete permanently (B103).
- **Freshly listed files read correctly.** A file whose real size had not been fetched yet
  reported its encrypted size, about 53 bytes too big, and reading it failed with
  `Input/output error`. This happened most often right after copying a large folder. Reads and
  write opens now fetch the real size first, and a big folder walk no longer skips size lookups
  (B100).

## [2.7.0] — 2026-09-29

Schema: **35** (unchanged).

### Added
- **Moves between locations without transferring content.** `pdfs move` and the app's
  **Move to…** now take a file or folder from My files into a synced folder, or between two
  synced folders, on-demand or mirrored. The move happens on Proton Drive, so nothing is
  downloaded or uploaded again. `mv` between two locations still copies, because the kernel
  refuses a rename between two mounts. The app's Move dialog lists every location at its top
  level. A move is refused, with the reason, when the source still has changes that are not on
  Proton Drive, when the two locations are on different volumes, or when a synced folder stays
  busy with a sync pass.
- **`pdfs move` takes several sources.** `pdfs move a b c DEST` moves all three and
  reports each one that could not move.
- **Moving into a mirrored folder reuses cached content.** A file already cached by
  an online-only folder is copied into place instead of downloaded again.

### Changed
- **New project homepage: [proton-drive.narl.io](https://proton-drive.narl.io).** The About
  dialog's website link, the README, and the package metadata (Cargo, PKGBUILDs, `.deb`,
  `.rpm`) point there. The source code link stays on GitHub.

## [2.6.2] — 2026-09-28

Schema: **35** (unchanged).

### Fixed
- **Photos remembers the Albums and Places views.** Leaving Photos from Albums or Places and
  coming back showed the timeline while the Albums or Places toggle stayed selected. The page
  now reopens on the selected view, and Places keeps its Grid or Map layout.
- **The Sync page keeps a steady width.** A long file name in Transfers no longer widens the
  page. Overview and Folders now fill the width next to the sidebar.

## [2.6.1] — 2026-09-28

Schema: **35** (unchanged).

### Added
- **`pdfs-prompt --preload`.** Starts the launcher hidden, for session autostart such as
  Hyprland's `exec-once`, so the first shortcut opens it as fast as later ones. It does nothing
  when the launcher is already running.

### Fixed
- **Launcher invocations no longer pile up.** Each shortcut press after the first used to leave
  a `pdfs-prompt` process behind after handing the request to the running launcher. It now exits.

## [2.6.0] — 2026-09-28

The search launcher (`pdfs-prompt`) is rebuilt around a preview pane, and it now looks like the
app it belongs to.

Schema: **35** (unchanged).

### Added
- **Launcher preview pane.** The selected result shows a large thumbnail, its type, size,
  modified date, location and whether it is on this computer, with Open (Enter), Show in Folder
  (Ctrl+Enter) and Copy Path (Ctrl+C, or Ctrl+Shift+C while text is selected in the search box).
  Show in Folder selects the file in the file manager through `org.freedesktop.FileManager1`
  and falls back to opening the folder.
- **Recent files.** With an empty search box, the launcher lists the last files opened from it
  above the pinned ones. Files opened often and lately also rank higher in search results. The
  history lives in `prompt-history.json` in the state directory and forgets local files that
  no longer exist.
- **Thumbnails in the launcher.** Images show a thumbnail in the result list and the preview,
  from the desktop's thumbnail cache, decoded locally (and written back to that cache), or
  fetched by the daemon for Drive files.
- **Drag and drop from the launcher.** A result can be dragged into a file manager or another
  application as a file.

### Changed
- **The launcher follows the app's theme.** It uses the system accent colour, light and dark
  style, and the opt-in Proton theme, instead of always pinning Proton purple. Changes to the
  theme or to `open_with` apply the next time the launcher opens.
- **Launcher layout.** Results are grouped into Recent, Pinned in Proton Drive and Best matches;
  matched characters are bold, and each row shows its sync state, size and age. A click selects
  a row and a double-click opens it; the search box keeps the keyboard focus throughout.
- **Faster search as you type.** The launcher searches 80 ms after the last keystroke instead
  of 120 ms.

### Fixed
- **The launcher no longer freezes on a stuck mount.** Checking whether a Drive file is in the
  mount runs off the main thread and gives up after 2 seconds, falling back to the daemon.
  Escape cancels a Drive file that is still opening.

### Documentation
- **Rewritten user documentation.** New pages for installation, the user guide, the command-line
  reference, configuration and troubleshooting, and a documentation index in `docs/README.md`.
  The README is shorter and points to them.
- **Recovery** describes the current restore flow (adopting a computer, `pdfs sync restore`, the
  machine profile) instead of the old manual runbook.
- **Architecture** covers push events, remote event streams, the revision block geometry, the
  thread layout of 2.5.0 and the machine profile. The development page is now a developer guide,
  and open work moved to `docs/ROADMAP.md`.
- `scripts/publish-wiki.sh` publishes the user pages to the GitHub wiki.

## [2.5.0] — 2026-09-28

A polish pass over the desktop app: the daemon pushes changes instead of being polled, pages
stay up while they reload, Trash and the shared pages use the same file list as My files, the
Sync page is split into views, the Computers page can browse another computer's backup, and
Photos gains a timeline scrubber.

Schema: **35**. The daemon notes when it first sees an item in the trash, since Proton does not
report the trash time to this client yet.

### Added
- **Browse other computers.** Opening another computer on the Computers page shows its backup
  read-only, in the same list and grid as My files, and files open with a double-click.
- **Trash shows where items came from and when they were deleted.** The date is when this client
  first saw the item in the trash until Proton reports the exact time. Restoring offers a Show
  action, and opening a trashed item explains that it must be restored first.
- **Shared with me** shows who shared each item, with a warning for unverified senders, the
  access it gives and when it was shared. Pending invitations wait in a banner, several items can
  be left at once, and saved links have their own view.
- **Shared by me** gains a filter (links, people, expired links), columns for location, people
  and link state, a copy button for live links, and stopping several shares at once.
- **Sidebar badges** count sync problems and waiting invitations.

### Changed
- **The app and the tray no longer poll.** The daemon pushes its status, its transfers and what
  changed over one control connection (`Request::Subscribe`), and the window reloads the page on
  screen when that page's data changes, including changes made with the `pdfs` CLI. A hidden
  window keeps the changes and catches up when it is focused. Front-ends fall back to polling a
  daemon that predates subscriptions until its service restarts.
- **Refresh buttons are gone** from the page headers now that pages follow the daemon. F5 and
  Ctrl+R still reload the page from the server.
- **Photos timeline scrubber.** A strip along the right edge of the timeline shows the years
  and appears when the pointer comes near or the timeline scrolls. Hovering names the month
  under the pointer, and dragging jumps to it. It replaces the slider above the grid and the
  scrollbar.
- **Upload is a split button** on the Photos page. Its menu holds "Import from Google Photos…",
  and the page menu keeps "Find Duplicates…".
- **Quieter photo tiles.** Hovering enlarges the thumbnail slightly instead of lifting the tile
  with a shadow, and tiles no longer show a tooltip. Tiles are reused while scrolling rather than
  rebuilt for every row.
- **Newer libadwaita widgets where available.** On libadwaita 1.8 or newer the app uses its
  spinner, toggle groups, button rows and shortcuts dialog, and on older releases it keeps
  look-alike stand-ins. The choice is made at run time, so every package gets them and the app
  still builds and runs on libadwaita 1.5. Set `PDFS_STAND_IN_WIDGETS=1` to see the stand-ins
  on a newer system.
- **Sync page views.** Overview holds the status, conflicts, transfers and queue; Folders holds
  the folder list, with a short explanation of the sync modes; History is the former Activity
  page. A banner points back to Overview when changes fail or conflict. Each folder is one card
  with a Synced / Online only switch, and switching either way asks first.
- **Activity reads better.** Temporary files that editors save through are hidden (a menu shows
  them again), runs of similar events fold into one expandable row, entries are full translated
  sentences, and "Show Older" reaches further back.
- **Computers** lists every computer in one group, this one first. "Use This Computer's
  Identity" is now "Continue This Backup Here", with an explanation in its dialog, and "never
  synced" reads "no backups yet".
- **Pages stay up while they reload.** A loading state shows only when a reply takes longer than
  300 ms, and a refresh keeps the selection, scroll position and thumbnails.
- **One glossary.** "Proton Drive service" replaces "mount service" and "daemon", and "Online
  only" replaces "On-demand"; dialogs use title case, and dates and sizes are formatted one way.
- **Bundled icons** replace glyphs that stock icon themes lack or draw ambiguously.

### Fixed
- **Enabling, disabling or restarting the service no longer freezes the window.**
- **A daemon that runs but doesn't answer** reads as "Not responding" instead of disconnected,
  and requests to it give up after 5 s instead of 120 s.
- The Sync and share-link icons drew only half of themselves on recent GTK versions.

## [2.4.0] — 2026-09-28

Schema: **34**. Photos gain a `similar_hash` column for the similar-photo finder. It stays
empty until the finder is first opened, so updating reads and downloads nothing.

### Added
- **Similar photos.** The duplicate finder gains a Similar switch that also finds resized or
  re-encoded copies and shots of one moment, by comparing the thumbnails. The first search
  hashes every thumbnail the server has, with a progress bar; photos without one are not
  downloaded and are counted as not compared. Every photo in a set starts ticked Keep, since
  photos that look alike can be different shots, and a photo not kept goes to Trash with the
  rest of its shot.
- **Photos on the map.** Every town is marked with one of its photos and a count, and nearby
  towns merge into one marker until you zoom in. Zoomed in on a town, each photo gets its own
  marker where it was taken; clicking one opens it in the viewer, and clicking photos taken
  on one spot lists them all. "Show on map" in the photo viewer now goes to that spot on the
  Places map instead of a web browser.
- **Street map for Places.** An opt-in setting under Appearance draws the map from
  [OpenFreeMap](https://openfreemap.org/) (OpenStreetMap data), with streets, water, parks and
  town names in your language. It is off by default because the tile server learns which parts
  of the world you look at. Tiles are cached under the cache directory (at most 256 MB), and
  the built-in outline shows wherever they haven't loaded.
- **Proton theme.** The "Proton purple accent" preference is now a whole Proton theme: the
  Proton web apps' light and dark colours, not just the accent. It also holds when `gtk.css`
  imports another GTK theme (Catppuccin, Fluent, ...), whose own colours used to show through
  almost everywhere. Folders get Proton's purple folder icon rather than the icon theme's.
  Anyone who had the accent turned on gets the theme.
- **Country borders on the Places map.** The offline map draws country borders, with sea and
  land in their own colours.

## [2.3.0] — 2026-09-28

Schema: **33**. Photos gain their location; the first timeline refresh after updating reads
the metadata of the whole library once (nothing is downloaded), and the Places view shows how
far it has got.

### Added
- **Places.** A third Photos view groups photos by the town they were taken in, as cards or on a
  world map. Towns are looked up offline in bundled GeoNames data (CC BY 4.0), and the map is
  drawn offline from Natural Earth land outlines (public domain), so no map tiles are fetched.
  Install `iso-codes`, a new optional dependency, for country names in your language.
- **On this day.** A strip at the top of the timeline shows a card for every earlier year with
  photos taken on today's date.
- **Find duplicates.** Photos can list every set of byte-identical copies and move the copies
  you don't keep to Trash. The copy in the most albums is kept by default.
- **Photos in no album.** A filter narrows the timeline to photos no album holds yet.
- **One Filters popover.** Favorites, "in no album" and the month jump now share a Filters
  button, which shows how many filters are on and can clear them all at once.
- **Zoom-level grouping and range select.** Zooming out groups the timeline by month, then by
  year. Shift+click selects a range, and dragging across the timeline selects what it sweeps.
- **Slideshow.** The photo viewer plays the loaded photos full screen, with F5 or a top-bar
  button.
- **App icon in the app.** The sidebar header and the login page show the app's own icon.

### Fixed
- **Photos grid.** The timeline is laid out as square tiles that fill the window's width
  exactly, and a theme's own `gtk.css` can no longer pad the tiles. It stays at its top, and at
  the photo you were looking at, when the window is resized or zoomed.
- **Timeline shaking near the top.** Scrolling up to the "On this day" strip no longer makes the
  whole page jump between two heights.
- **Filters while loading.** Changing a filter while a page was still loading could leave the
  timeline showing the old filter.

## [2.2.2] — 2026-09-27

Schema: **32** (unchanged).

### Fixed
- **Conflicts in synced folders.** A conflict copy inside a synced folder is now listed under
  Needs attention and can be resolved there or with `pdfs conflicts`. It used to be logged again
  after every restart and marked "Resolved" while it was still on disk (B99).

## [2.2.1] — 2026-09-24

Schema: **32** (unchanged).

### Added
- **Legal information in About.** The About dialog now links to the source code and to Proton's
  terms of service and privacy policy, and its Legal page carries the full disclaimer: this client
  is unofficial, not affiliated with or endorsed by Proton AG, and comes without warranty.

## [2.2.0] — 2026-09-23

Schema: **32**. Videos that earlier got no thumbnail are tried again.

### Added
- **Video thumbnails.** Videos without a thumbnail from Drive now show a frame from the clip in
  Photos. This needs `ffmpeg`, a new optional dependency.
- **Uploads carry a thumbnail.** Photos and videos uploaded from this client now include one, so
  they show a preview in Proton's own apps as well, without downloading the whole file.

### Fixed
- **The Photos gallery no longer jumps** while thumbnails load, when zooming, or when switching
  tabs and back.
- **The month scrubber no longer collides with the scrollbar.**
- **The photo details panel is no longer empty.**
- **Photo details read like a camera's:** "Google Pixel 6" instead of quoted EXIF values, shutter
  speeds such as 1/19 s, and a labelled ISO.

## [2.1.1] — 2026-09-23

Schema: **31** (unchanged).

### Fixed
- **Uploads no longer get stuck at 0 bytes.** When a file changed again while its previous
  version was uploading, such as a browser download that is still growing, the old upload could
  hang forever. It kept one background thread busy at full CPU and showed as "Uploading" in the
  Transfers list until the daemon restarted.

## [2.1.0] — 2026-09-23

The desktop app, the tray and the search prompt speak German, British English, Spanish, French,
Italian, Dutch, Polish and Brazilian Portuguese, picked from the system language or chosen in
Preferences.

Schema: **31** (unchanged).

### Added
- **Translations.** The desktop app, the tray and the search prompt are translated into German,
  British English, Spanish, French, Italian, Dutch, Polish and Brazilian Portuguese, and follow the
  system language. Counts use each language's plural rules, and dates use its own formats. The
  desktop files carry translated descriptions and search keywords. The `pdfs` CLI and messages
  from the daemon stay in English. [docs/TRANSLATING.md](TRANSLATING.md) describes how to improve a
  translation or add a language. A few labels on the Photos page (the filter tabs, the gallery
  subtitle and the heading shown when a filtered timeline is empty) are still in English.
- **Language preference.** Preferences → General → Appearance → Language overrides the system
  language for the app, the tray and the prompt, from their next start.

### Changed
- **Packages install translations.** The Arch, AUR, Debian and Fedora packages install the compiled
  catalogs under `/usr/share/locale`, and the release tarball carries them in `locale/`. Building
  the source packages now needs `gettext`.

## [2.0.0] — 2026-09-23

A redesign of the desktop app: a new shell with a Preferences dialog, keyboard-driven context
menus, a docked details pane, a rewritten photo viewer with infinite scroll, album management,
stop sharing and link expiry, a redesigned Shared with Me page, per-device restore, a tray that
shows the sync state, and a new app icon.

Schema: **31** (unchanged).

### Added
- **Pause and resume sync.** The Sync page, the tray and `pdfs sync pause [--for 1h]` /
  `pdfs sync resume` hold back queued uploads and mirror-folder reconciles. Reads through the mount
  keep working, writes keep being accepted and staged, and a timed pause ends by itself. The pause
  survives a restart.
- **See what is waiting to upload.** The Sync page lists the queue with each item's last error and
  next retry, with Retry now per item and Retry All; `pdfs sync queue` and `pdfs sync retry [id]`
  do the same from the CLI. Nothing in the queue is ever dropped from here.
- **Resolve sync conflicts.** `(sync-conflict …)` copies under My Files are listed on the Sync page
  next to the file they conflict with, with sizes, times and whether the content differs. Keep the
  original, keep the copy or keep both under a new name; whatever is not kept goes to Trash.
  `pdfs conflicts` and `pdfs conflicts resolve <path> --keep original|copy|both` do the same from
  the CLI. Files that are open or still uploading are refused until they settle.
- **Pause one folder.** A mirrored folder on the Sync page has its own pause button; while paused
  it is not reconciled in either direction and its mode cannot be switched, and resuming syncs it
  straight away. `pdfs sync pause --folder <id>` / `pdfs sync resume --folder <id>` do the same, and
  `pdfs sync list` marks paused folders. The pause is kept across restarts. On-demand folders
  upload through the shared queue, so only the global pause holds them back.
- **Bandwidth limits.** Preferences → General → Network caps upload and download speed in MiB/s,
  shared by every transfer and applied to running ones from their next block; downloads include
  reads through the mount. `pdfs sync limit --up 2M --down 0` does the same, and `pdfs sync limit`
  on its own prints the current caps. The caps are kept in `config.json` across restarts.
- **Tray states and menu.** The tray icon shows whether the drive is synced, syncing, paused,
  offline or needs attention. It asks the panel for attention while changes keep failing, and
  its tooltip gives the same line as the menu. A left click opens the app. The menu gains
  "N issues — View", which opens the Sync page, and "Sign In…" when signed out. "Hide Tray Icon"
  is remembered across logins (`tray_hidden` in `config.json`), and Preferences → Appearance
  → Show tray icon brings the icon back. "Stop Proton Drive…" asks for confirmation in the app,
  then stops the service and the tray. `pdfs-app` accepts `--page <name>` and `--confirm-stop`.
  A second launch raises the running window instead of opening another one.
- **Stop sharing.** Shared by Me → item menu → "Stop Sharing…" and `pdfs unshare <path>` (with no
  id) remove the public link, every invitation and every member in one go. Each step is tried even
  if an earlier one fails, and a partial result names what is still shared.
- **Restore another computer's folders.** Every computer's menu on the Computers page has
  "Restore to This Computer…", which syncs that computer's backed-up folders down to paths you
  pick; they keep syncing with that computer's copy, and this machine keeps its own identity.
  This computer's own restore moved from the header into its row's menu. `pdfs sync restore
  --device <uid>` does the same from the CLI.
- **Public link expiry.** The Share dialog's create-link form has an "Expires" choice (Never,
  1 day, 7 days, 30 days), and an existing link shows when it expires or that it has expired.

### Changed
- **New app shell.** Every page has its own header bar; the sidebar ends in a footer with sync
  state, storage and the account; the Settings page became a Preferences dialog (Ctrl+,), with
  transfers on the Sync page and developer details in About. The app follows the system accent
  colour; the Proton purple accent is a preference.
- **My Files header.** New folder and both uploads sit in one **New** menu; the view button switches
  grid and list, and its menu sorts by name, size or date, reversed or not, folders first or not.
  The choice is remembered. Build Thumbnails and Open in File Manager moved to the folder menu.
- **Browsing history.** Back and forward buttons (Alt+Left/Right, mouse back/forward) replace the
  single Up button; Alt+Up goes to the parent folder. Back leaves a search first.
- **Move to…** picks the destination from a folder browser instead of a typed path, and works on a
  whole selection. Rename selects the name without its extension.
- **Drop to upload.** Files and folders dropped on My Files upload into the folder on screen. The
  upload toast links to the Sync page.
- **Photos.** The main view is called Timeline. Right-clicking a photo opens a menu to open it,
  favourite it, select it or move it to Trash; Ctrl+A selects every loaded photo. An empty filter
  says what it filtered ("No videos in June 2024") instead of the first-run hint. A banner shows
  while a Takeout import runs and links to it. Pages load 200 photos at a time and keep loading
  until the window is full.
- **Trash.** Select several items (click, Shift/Ctrl+click, Ctrl+A) to restore or permanently
  delete them together; the permanent delete still asks first, with the count.
- **Shared by Me.** A row opens the item. Copy link stays one click away; Open, Show in My Files,
  Open Link and Manage Access… are in the row's menu.
- **Computers.** Rename, Use This Computer's Identity and Remove are in one menu per computer.
  Removing a computer deletes its backups, so the dialog now asks for its name to be typed. The
  page says which computer this machine backs up as, and says "computer" throughout.
- **Sign in.** Failures read as sentences — wrong password, too many attempts, no connection, no
  keyring, a skipped two-factor or verification step — instead of the raw error. The button spins
  while signing in, and the page links to account creation and password reset. The two-factor
  dialog mentions recovery codes.
- **Real menus.** Right-click menus in My Files, Photos, Shared by Me and Computers are GTK menus:
  arrow keys, Enter and Escape work, and the Menu key or Shift+F10 opens the one for the selection
  in My Files. Items follow one order — Open, Open With…, Play · Available offline · Share…,
  Copy Link · Rename…, Move To…, Versions… · Move to Trash. Right-clicking empty space offers New
  Folder, the uploads, Select All, Refresh and Open in File Manager. Open With… asks which
  application to use.
- **One selection in My Files.** The grid and the list share their selection, so switching views
  keeps what is selected, and dragging across empty space draws a selection box in both.
- **Details pane.** On a window at least 1000 px wide the details pane docks beside the files
  instead of covering them. It has Info, Offline, Sharing and Versions sections: who has access or
  whether there is a public link, how many versions there are, and Share…, Copy Link and
  Versions… buttons.
- **Search in this folder.** Inside a folder, a folder button beside the search box limits the search
  to that folder and everything below it. `pdfs search --in <folder>` does the same from the CLI.
  In the list view a Location column shows which folder each hit is in. Pinned files listed by the
  search prompt and `pdfs-query` show whether they are on disk, instead of always showing them as
  not downloaded.
- **Album management.** The Albums view has a New Album button, and an album's right-click menu
  offers Rename… and Delete Album…. Deleting an album keeps its photos in the timeline. A photo's
  menu and the selection bar offer Add to Album…, and inside an album, Remove from Album takes a
  photo out without trashing it. Albums shared with you only open. The CLI gains `pdfs new-album`,
  `rename-album`, `delete-album`, `add-to-album` and `remove-from-album`. This needs
  proton-drive-rs 0.6.6.
- **Albums view fixes.** The timeline's filter row no longer shows over the album grid. The header
  counts albums. Back from an album returns to the grid where you left it instead of reloading it,
  and going from Albums back to Timeline keeps the timeline's scroll position unless an album was
  opened in between.
- **Photo viewer rewrite.** The lightbox's controls fade out after two seconds without pointer
  movement. Photos zoom with Ctrl+scroll, a pinch, `+`/`-`, `1` for 100 % and double-click, and
  pan by dragging; `0` fits them again. The details panel docks beside the photo instead of 120 ms
  covering it. Stepping past the last loaded photo loads the next page, and the counter shows the
  library's total rather than the loaded count. A video plays inline. Save a Copy uses the photo's
  real name and reports failures, and Open With… offers the app chooser.
- **Photos scroll without a Load More button.** The timeline loads the next page while you are
  still a screen and a half from the end, with a spinner under it while a page is on its way. A
  month scrubber on the right edge of the whole timeline, marked by year, jumps to the month you
  drag it to and follows the scroll otherwise.
- **Activity log redesign.** The feed is grouped by day (Today, Yesterday, weekday, date), with
  a time column and filter chips for All, Transfers, Changes, Sharing and Problems. A conflict the
  daemon logs again on every run now shows once, with a count. A "Needs attention" section on top
  lists the conflicts still waiting for a decision. Each logged conflict has a Resolve… button that
  opens the same dialog as the Sync page, and reads as resolved once the copy is gone.
- **Share dialog.** The Invite button stays off until every address looks like an email; a
  malformed one marks the field red and names the entry in a tooltip. Buttons show a spinner
  while their request runs, so a slow invite or link removal can't be sent twice.
- **New app icon.** A white cloud with the download arrow cut out of it, on a rounded Proton
  purple tile with a darker lower edge, drawn to the GNOME app-icon grid. It stays legible down to
  16 px on light and dark panels.
- **Shared with Me redesign.** Only sections with something in them are shown, and a page
  with nothing shared says so in one place. Pending invitations sit at the top, with an Accept
  button beside each. A row reads as the name over who shared it, when, and its size; what the
  share allows is a tinted pill ("Can view", "Can edit", "Can manage") rather than a bare
  role word that looked like a button. Open, Show in My Files and Leave… are in the row's ⋮
  menu, and folders show a chevron. Inside a shared folder the header shows the path from the
  share down, with a back button. Add Bookmark is an icon in the header.
- **US spelling throughout.** The app, the CLI and the docs say "Favorite" and "color", matching the
  `pdfs favorite` command.

## [1.11.1] — 2026-09-19

Schema: **31** (unchanged).

### Fixed
- **Double-click opens folders reliably.** Selecting a file no longer slides the details pane in
  by itself: the pane moved the files under the pointer between the two clicks of a double-click,
  so the folder did not open. The pane now shows on request, from the header's Details toggle,
  Alt+Enter or the item menu's Details, and then follows the selection. Closing it keeps the
  selection.
- **The details pane opens only when asked.** On a wide window it used to show at start, empty,
  and close again whenever you entered a folder. It now follows the header toggle alone. With
  nothing selected it says so instead of closing, so opening a folder no longer moves the files.
- **Context menus no longer have wide margins under some themes.** A menu opened on a file tile
  was placed inside the tile, so a theme's rules for tile contents (Catppuccin's
  `gridview > child box { margin: 12px }`) spaced out every section.
- **My Files behaves more like a file manager.** A click on empty space between the files clears
  the selection; Ctrl or Shift held keeps it. Backspace goes back while the focus is on the files.
- **An upload parked behind a temp-file rename no longer stays parked forever.** A create for a
  name that looks like a writer's temporary file waits for the rename to the final name. If that
  rename never came — the writer crashed, the file was deleted, or the name was never temporary —
  the upload sat in the queue permanently, holding its staged bytes. The queue now sweeps parked
  creates while it is idle: one whose file is gone is dropped, and one that has been parked for
  over an hour with nobody holding it open is uploaded under the name it has. An open file is
  left alone however old it is (B94).
- **A file whose real name ends in `.tmp` uploads normally.** `.tmp` and `.temp` were treated as
  writer temp-file suffixes, so ordinary files — a Google Photos Takeout `index.tmp`, for
  instance — were parked waiting for a rename that was never going to happen (B95).
- **Staged bytes that belong to nothing are cleaned up.** A staged blob that matches no queued
  upload and names no node used to be kept forever and warned about once per blob on every mount.
  Blobs older than 30 days are now retired with their size logged; younger ones are kept, but
  reported as a single line instead of one per blob (B96).
- **Refreshing the gallery repeatedly no longer wedges the control socket.** Each refresh scope
  now runs one at a time; asking again while one is running is answered immediately rather than
  repeating work that contends with it for the database. `pdfs diagnostics` also names the scope
  of a running refresh (B97).
- **Shutting down during a photo refresh no longer logs a wall of "undecryptable photo"
  warnings.** The metadata pass stops when teardown begins instead of running into the cancelled
  runtime. Nothing was wrong with those photos; the next refresh reads them again (B97).

## [1.11.0] — 2026-09-19

Schema: **31** (V30 `photos.content_hash` / `main_uid` / `group_key`, V31 `photos.resolved_at`); SDK bumped to `proton-sdk` /
`proton-drive-rs` **0.6.5**.

### Changed
- **The gallery lays photos out in justified rows.** Every tile is now its own photo's shape:
  photos are taken in capture order until they no longer fit the target height, and the row is
  then scaled to land exactly on the right margin. Nothing is cropped and nothing is
  letterboxed, which is what the square centre-cropped tiles used to do to portraits and
  panoramas. The last row of a day stays at the target height rather than being stretched, and
  Ctrl+scroll / Ctrl+± now changes that target height. Gaps and tile corners are smaller, so the
  page reads as photos rather than as cards.
- **Thumbnails stay on screen while you scroll.** A decoded thumbnail now lands in the texture
  cache even when the tile that asked for it has already been recycled, the cache is a real LRU
  holding 1500 textures instead of 600, and the rows just past the edge of the window are
  fetched ahead of the scroll direction. Scrolling fast through a large timeline no longer
  leaves a screen of blank tiles behind.
- **Refresh on the Photos page really refreshes.** Instead of only clearing the freshness stamp
  and letting the next read serve the stale page, it starts the timeline re-read and follows it:
  the page paints from what the daemon holds, then paints again when the new timeline lands. The
  timeline is also considered stale after 60 s rather than 5 minutes. `pdfs refresh photos`
  blocks until the re-read is done, as it reads.

- **Restore puts back the whole tree.** The trash is a flat list, but you delete a shape: a
  folder, and often things you had already deleted inside it. Restoring a folder now also
  restores the items that were trashed inside it, and restoring one of those items first
  restores the trashed folders above it — otherwise the file came back into a folder that is
  still in the trash, which is to say nowhere you can see it. Parents are restored before their
  children, and each node is still restored individually, so one node the server refuses does
  not cancel the rest.

### Added
- **A RAW and its JPEG are one photo.** A camera that writes both put two tiles of the same shot
  in the timeline; now it puts one, badged `RAW`, and the lightbox has a control that switches
  between the files. The Raw tab still lists every raw file individually, because that is what
  the tab is for. Grouping follows the server's own photo relation where it has one — which
  also collapses live photos and bursts — and otherwise pairs files with the same name taken on
  the same day where one is raw and the other is not. Deleting the tile deletes the whole shot,
  and the confirmation says how many files that is.
- **Delete from the gallery.** Select photos with the Select button, with Ctrl+click or with
  Shift+click, then Move to Trash — or press Delete in the lightbox. The tiles leave the grid
  immediately with an Undo toast, and the photos land in Proton's trash, where they stay
  recoverable. A photo the server refuses to trash comes back into the grid.
- **A photo deleted on your phone disappears here.** The daemon now follows the photos volume's
  own event stream, so a photo trashed on another device leaves the gallery within about ten
  seconds instead of waiting for the timeline to go stale.

- **`pdfs diagnostics`.** Reports what the daemon is doing right now: every worker thread with the job
  it holds and for how long, queue depths per lane, the control requests still in flight, resident
  size and the pending-op count. Answers even while the daemon is wedged, which is the only time
  anyone asks (B91).
- **A stall watchdog.** The daemon warns in the journal when a worker has held one job for two
  minutes, when a control request has run that long, or when a queue is not draining — and it now
  answers the systemd watchdog, but only after a real round trip over its own control socket. A
  daemon that stops answering is restarted instead of sitting there looking healthy (B91).

### Fixed
- **A Pixel raw capture groups with its JPEG.** Pixel names the two files of one shot
  `PXL_….RAW-01.COVER.jpg` and `PXL_….RAW-02.ORIGINAL.dng`, so their stems differ and the pairing
  rule never saw them as one shot. The part-of-a-shot marker is now cut off before the names are
  compared, and the grid shows the cover JPEG once. The grouping is computed by a timeline
  refresh, so an existing library pairs up after the next one.
- **The Raw tab no longer decodes a raw it does not have to.** A raw file that was written next
  to a JPEG of the same shot is now given that JPEG's thumbnail, which the server usually already
  has. No raw download and no raw decode for those tiles.
- **Photos can be moved to Trash from the gallery again.** Photos live on the photo volume, which
  the mount never holds, so the write check found no node to consult and refused every photo with
  "trash access: not allowed". Membership of our own timeline now answers for them; an album photo
  on someone else's volume is still refused.
- **A photos refresh no longer fails with "Resource temporarily unavailable" (B92).** Re-reading a
  twelve-thousand-photo library resolves the nodes in batches of 200 and takes minutes, but the
  daemon held the control reply until it had finished — well past the client's 120 s read bound.
  The caller therefore saw `io: Resource temporarily unavailable (os error 11)` for a refresh that
  was running perfectly, and the gallery reloaded from the old timeline. The daemon now answers as
  soon as the refresh is running, and the new `PhotosRefreshStatus` request reports when it is
  done. Each refresh also logs its photo count, batch count and duration.
- **A worker no longer panics during shutdown (B91).** The FUSE worker pool is joined before the
  tokio runtime is dropped, so a worker still inside a job does not find a runtime that is going
  away underneath it.
- **A permanently rejected block upload is no longer retried (SDK 0.6.5).** The SDK now knows
  which API errors are worth replaying: 4xx is permanent, except 404, 408 and 429.
- **Long downloads no longer fail on expired block URLs (SDK 0.6.5).** A download whose block
  URLs lapse mid-transfer re-mints them once instead of failing, on the whole-file path and on
  public links, as reads already did.
- **A long rate-limit answer can no longer look like a hang (SDK 0.6.5).** A server-supplied
  `Retry-After` is now capped at 120 s.

## [1.10.2] — 2026-09-16

Fixes a daemon that could not be stopped or restarted. No schema change.
Schema: **28**; no SDK change.

### Fixed
- **A dead network mount in your home directory no longer wedges the daemon (B90).** The
  "This computer" file indexer walked `$HOME` and descended into other FUSE mounts — an sshfs
  whose server had gone away, an unresponsive rclone. Stat'ing one of those blocks
  uninterruptibly, so the indexer thread stopped responding to SIGKILL, the daemon could never
  exit, `systemctl --user stop` timed out, and the half-dead process kept the cache database lock
  that the next start needed: every restart then failed with "another Proton Drive daemon is
  already using cache.db". The indexer now skips mountpoints below your home directory by path,
  without touching them. Nothing changes about which files are indexed — those mounts were always
  excluded from the results, just not before they had been stat'ed.

## [1.10.1] — 2026-09-15

Dependency upgrade release, clearing both open Dependabot advisories. No schema change.
Schema: **28**; SDK bumped to `proton-sdk` / `proton-drive-rs` **0.6.4**.

### Security
- **`lru` IterMut Stacked Borrows advisory.** The SDK now depends on `lru` 0.18.
- **`atty` unaligned read advisory.** The tray moved to `ksni` 0.3, which no longer pulls
  `dbus-codegen` → `clap` 2 → `atty`.

### Changed
- **Keyring backend is `keyring-core` + `dbus-secret-service-keyring-store`** (keyring 4's split).
  Same libdbus Secret Service as before; stored sessions written by earlier releases are still
  found, so no re-login is needed.
- **The tray waits for a late StatusNotifierWatcher** instead of failing to start when it beats
  the desktop's tray host onto the session bus.
- Upgraded `gtk4` 0.11, `libadwaita` 0.9, `webkit6` 0.6, `rusqlite` 0.40 (bundled SQLite),
  `fuser` 0.18, `directories` 6, `sha1`/`sha2` 0.11, `base64` 0.23.

## [1.10.0] — 2026-09-15

One-request move-and-rename in the drain, and who shared an item with you. No schema change.
Schema: **28**; SDK bumped to `proton-sdk` / `proton-drive-rs` **0.6.3**.

### Added
- **Shared with me says who shared an item, and when.** The GUI row subtitle and `pdfs
  shared-with-me` show the inviter and invite date for a share root. The invitation's signature is
  checked against the claimed inviter's keys; when it does not verify, the GUI shows a warning
  and the CLI prints one, since the sender may be forged. `DirEntry` gains `shared_by`,
  `shared_at` and `shared_by_unverified` (defaulted, so older front-ends and daemons interoperate).

### Changed
- **A queued move-and-rename lands as one request.** `drain_rename` used to rename in the source
  folder and then move, with a rename-out-of-the-way step when the destination held the name. It
  now calls `move-multiple` with a target name, so there is no half-applied state between the two
  halves and no second call for the encrypted-name requirements to go stale against (B46). A
  rename that stays in the same folder still uses the rename endpoint.

### Fixed
- **Moving a node with no signature email no longer fails.** Such nodes (created anonymously, e.g.
  through a public link) need the passphrase signed by the mover; SDK 0.6.3 sends that signature.
- **A node trashed through the newer API field is recognised as trashed.** The SDK now reads
  `TrashTime` as well as the legacy `Trashed` field, so the drain no longer tries to rename a node
  that is already in the trash.

## [1.9.3] — 2026-09-01

The daemon's wait-for-login loop, and the latency that fixing it introduced. No schema change.
Schema: **28**; SDK unchanged at `proton-sdk` / `proton-drive-rs` **0.6.2**.

### Fixed
- **An enabled service with no saved session no longer polls the keyring 28,800 times a day.**
  `wait_for_session` slept a flat 3 s between checks, and a check is not just a sleep — `auth::load`
  builds a fresh `keyring::Entry`, so every iteration opened a new D-Bus connection to the Secret
  Service and negotiated a session on it. The wait now backs off, and "not logged in" is said once
  at `info` instead of on every pass, which also stops the journal filling with tens of thousands
  of identical lines (`#21`).
- **Signing in wakes the parked daemon instead of leaving the mount up to an interval late.** The
  backoff had no wake-up path: a unit started at boot reaches the ceiling within ~90 s, and
  `enable --now` is a no-op on an already-active unit, so the GUI login and the tray's Connect left
  it sleeping. `service::enable_start` now runs `enable` + `restart`, which interrupts the sleep and
  still starts a unit that is down, and `pdfs login` restarts the unit when it is already active —
  deliberately without touching `enable`, so a headless setup driving `pdfs daemon` by hand is left
  alone. The ceiling also drops from 60 s to 15 s, still an 80% cut in keyring/D-Bus wakeups
  (28,800/day → 5,760/day), bounding the worst case for paths that never reach systemd.

### Changed
- The wait is extracted into `wait_for_session()`, taking the load and sleep calls as parameters,
  so the schedule is testable without a keyring and without real time passing.

## [1.9.2] — 2026-08-28

Repair for photos a Takeout import filed under the day they were imported, an `fzf` launcher front
end, and a gallery that survives 1,600 photos on one date. No schema change. Schema: **28**; SDK
`proton-sdk` / `proton-drive-rs` **0.6.2**.

### Added
- **`pdfs redate-photos`: repair photos filed under the day they were imported.** A Takeout whose
  metadata sidecars did not match imports with no capture time at all, and the SDK then seals
  "now" into every revision — a decade of photos lands on one date. The date is still in the file
  name, so this finds photos whose name disagrees with their stored capture time by more than a
  day and rewrites them: download, re-upload at the right time, carry favourites and album
  memberships across, then **trash** (never delete) the original — Proton has no API for editing a
  sealed capture time. `--dry-run` reports without touching anything, `--from`/`--to` aim the run
  at the days an import landed on, and `--limit` caps it. Followed with `pdfs redate-status`,
  stopped with `pdfs cancel-redate`.

- **`pdfs-prompt --fzf`: launcher search that updates as you type.** A dmenu-style launcher
  (fuzzel, rofi, wofi, …) is handed one static list and filters it itself, which is why `--dmenu`
  has to make searching two steps — type, Enter, *then* results. `fzf` can re-run a command on
  every keystroke, so the new mode re-queries the daemon per keystroke (debounced to match the GTK
  prompt) and keeps `--disabled` on so the daemon's ranking, not fzf's matcher, decides the order.
  Abbreviation and typo tolerance therefore work here exactly as they do in the built-in window.
- Started without a tty — from a WM keybinding — `--fzf` spawns a terminal for itself (foot,
  ghostty, kitty, alacritty, wezterm or xterm, whichever is installed), each with the app-id/class
  `pdfs-prompt` so a single window rule floats it. Override with `"prompt": { "terminal": [...] }`,
  where a `{cmd}` token places the command and its absence appends it. `"prompt": { "mode": "fzf" }`
  makes it the default front end for an existing keybinding.

### Fixed
- **Google Photos Takeout: sidecars with a localized suffix are matched again.** Google localizes
  the `.supplemental-metadata` it appends to a photo's JSON sidecar — a German export writes
  `.ergänzende-Metadaten` — and the scanner only knew the English spelling. No sidecar matched, so
  no photo had a capture time, so every photo in the export was stamped with the moment it was
  uploaded. Matching now hangs on the photo name in front of the suffix rather than on the suffix
  itself, which is locale-agnostic, and covers the misspelt variants Google has also shipped.
- **A photo with no usable sidecar now takes its date from its file name.** `PXL_20260818_171030868.jpg`,
  `IMG_20230219_171030.jpg`, `Screenshot_20230101-102950.png`, `IMG-20230219-WA0001.jpg` and
  `Screenshot from 2023-01-01 10-29-50.png` all carry the date the photo was taken. Read as UTC, so
  it can be hours out — but never the years out that "the moment it was imported" is. A sidecar
  still wins.

- **An opened file or folder no longer dies with the window that opened it.** Everything launched
  through `open_with` was started in the caller's process group with the caller's stdio, which was
  invisible from a resident GUI but fatal from `--fzf`: the prompt exits the moment you choose
  something, its terminal closes, and the pty hangup killed the application it had just started —
  so an `@dir` rule like `alacritty --working-directory {}` opened nothing at all. Opened children
  now get their own process group and no inherited stdio. Affects every front end; only `--fzf`
  could observe the bug.

### Changed
- **The gallery virtualises at the row, not the day.** The Photos ListView had one item per day,
  and a bind built every one of that day's tiles — fine for a normal day, ruinous for the ~1,600
  photos a Takeout import drops onto a single date, which was 1,600 widgets constructed on the main
  thread before the section could be shown. Days are now flattened into heading rows and grid rows,
  so a bind is a handful of widgets whatever the day holds. A resize or a zoom step rebuilds the row
  model (the column count decides which photos share a row) and scrolls back to the photo that was
  at the top.
- Updated to `proton-sdk` / `proton-drive-rs` 0.6.2 (photos save-to-timeline, `enumerate_events`).

- The daemon side of both launcher front ends — search, pins, mountpoint lookup and the
  open-a-result policy — moved out of `pdfs-gui/src/dmenu.rs` into a shared `pdfs-gui/src/query.rs`,
  so `--dmenu` and `--fzf` cannot drift on what a result set is or what "open" means. No behaviour
  change to `--dmenu`.

## [1.9.1] — 2026-08-21

Thumbnails everywhere the GUI lists files, a status bar under the Files browser, and the
repository's contribution/branding files. No schema change. Schema: **28**; SDK unchanged at
`proton-sdk` / `proton-drive-rs` **0.6.1**.

`exiftool` (`libimage-exiftool-perl` / `perl-image-exiftool` / `perl-Image-ExifTool`) is a new
runtime dependency, declared in the `.deb`, `.rpm` and `PKGBUILD` packaging. It is only used to
pull the embedded preview out of a camera RAW; without it every other image format still gets a
thumbnail.

### Added
- **Thumbnails for ordinary Drive files**, not just the Photos timeline — painted in Files (both
  the grid and the Name column of the list), Shared, Shared by me, and Trash. Standard raster
  formats (`bmp`, `gif`, `jpeg`, `png`, `tiff`, `webp`) are decoded in the daemon; camera RAWs
  (`arw`, `cr2`, `cr3`, `dng`, `nef`, `orf`, `raf`, `rw2`, and the rest of the concrete list) are
  served from their embedded preview via `exiftool`. Previews are cached beside the existing photo
  thumbnails, outside the cache-budget scan, and tagged with the node's modification time — so a
  new revision of an image can never be shown with its predecessor's thumbnail.
- Thumbnails for visible rows are requested opportunistically as tiles scroll in, and the daemon
  drops work for listings the user has already navigated away from. The listing generation is
  issued by the daemon (`ReserveFileThumbGeneration`), not seeded from the front-end's clock.
- **Build a whole folder tree ahead of time** from the Files toolbar: one recursive local-thumbnail
  job per daemon, with live scan/found/completed/failed progress and a Cancel that appears only
  once the daemon has acknowledged the start. The job outlives navigation — it is deliberate work,
  separate from the opportunistic per-tile requests.
- **A Dolphin-style status bar under the Files browser**: the current listing's counts, a Zoom
  slider for the icon grid, and account storage usage. Zoom resizes the realised grid cells rather
  than rebuilding the model, so dragging the slider does not tear down the selection; the default
  size reproduces the previous fixed 72 px tiles. Capacity stays out of the bar until a real
  reading lands, and the quota fetch (60 s TTL) now also runs while Files is on screen instead of 120 ms
  only in Settings.
- Repository housekeeping: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, issue and pull
  request templates, a project logo, and workspace crate metadata (`repository`, `homepage`,
  `readme`, `keywords`, `categories`).

### Fixed
- A remote thumbnail miss no longer suppresses local generation. The two negative results are now
  held in separate bounded caches: "Proton has no thumbnail for this node" and "this exact revision
  was decoded locally and could not be read" mean different things, and only the second is a
  permanent verdict for that revision.
- A RAW whose preview could not be extracted because of the *environment* — `exiftool` missing, a
  failed download — is retried instead of being remembered as undecodable. Only bytes conclusively
  outside the supported formats are cached as a negative.
- A recursive build that finds a uid an opportunistic tile job already owns waits briefly for it
  rather than either duplicating the work or blocking on it forever, and a cancellation racing a
  waiter's registration is caught by a backstop instead of leaving the waiter parked.
- Starting a build for a root that is already building attaches to that job; starting one for a
  *different* root is refused explicitly rather than silently reporting the running job's progress
  as the caller's.
- Decrypted camera RAWs are staged for `exiftool` in an owner-only (`0700`) directory of their own,
  removed as soon as the preview is out and swept at cache open after an unclean shutdown.
- The RAW extension list had `rw` (not a format) and was missing `raw`; both classification helpers
  now read from one shared table instead of two hand-maintained `matches!` arms.
- The tray and desktop-entry icons were wrong/missing; `.desktop` files and the packaged SVG were
  corrected.

## [1.9.0] — 2026-08-18

Google Photos import, and a pass over the desktop app's interaction gaps. No schema change.
Schema: **28**. Builds against the published `proton-sdk` / `proton-drive-rs` **0.6.1** — the album
writes this release needs are in the registry crates, so the local `[patch.crates-io]` shim the
feature was developed against is gone and no local path dependency remains.

### Added
- **Import a Google Photos Takeout export into Proton Photos** — `pdfs import-google-photos
  takeout-*.zip` (add `--dry-run` to see what it would do, `--wait` to follow it), or the import
  button in the Photos header, which multi-selects the export's zips. Albums in the export are
  recreated as Proton albums and their photos filed into them; year folders and `Archive/` import
  into the timeline; `Trash/` is skipped. Capture times and favourites come from Google's per-photo
  JSON sidecars, including the truncated and `(N)`-swapped sidecar names Google produces.
- Photos already on the account are **not re-uploaded**: the import asks the photos volume which of
  the export's names exist (batched, 150 per request), reads and SHA-1s only those files, and skips
  the ones whose content digest matches too — Proton's own duplicate rule. A library already partly
  synced by Proton Photos on a phone therefore imports only what is missing, and an interrupted
  import resumes by being run again. Google keeps a full copy of a photo in every album folder it
  appears in; those fold into one upload that joins several albums.
- The import streams each photo straight out of its zip, so an export needs no scratch space to
  unpack into, and reports as a job in `pdfs transfers` and the GUI's activity view. `pdfs
  import-status` shows the counts, `pdfs cancel-import` stops it — a cancelled run still files what
  it uploaded into its albums.
- **An Import page in the GUI** (Settings → *Import from Google Photos*, or the import button in
  the Photos header). Archives are staged by drag-and-drop onto the page or through the file
  chooser, listed with their sizes so the set can be checked before anything is sent, and launched
  as either a Scan (dry run) or a confirmed Import. The page shows live progress off the import's
  job, keeps the finished run's report on screen, and can stop a run in flight; because the import
  outlives the page, it is polled wherever the user navigates and its completion is reported as a
  desktop notification.

- SDK (`proton-sdk-rs` **0.6.1**): album **writes** — `ProtonPhotosClient::create_album` and
  `add_photos_to_album`, ported from the TypeScript SDK (upstream C# has no album write API), plus
  batch duplicate detection (`find_duplicates_many`, `name_collisions`). The workspace deps moved
  `"0.6.0"` → `"0.6.1"` and `Cargo.lock` re-resolved to the registry crates. Adding a photo from an
  album *shared with us* (a different volume) is still unported and fails that photo's outcome.
- **Multi-select in Files.** Both views select a batch (click-drag, Ctrl-click, Shift-click); a bar
  slides in reporting the count and offering Move to Trash and offline on/off for the whole
  selection. Delete acts on everything selected, Esc clears it, and right-clicking inside a
  selection offers the batch actions rather than the one row under the pointer. Actions that need a
  single subject — rename, move, share, revisions — stay single-entry, and the details pane steps
  aside for a batch instead of speaking for it.
- **Undo on trash.** "Moved *X* to Trash" now carries an Undo that restores the batch, single files
  included.
- **The empty states are a place to act**: an empty folder offers Upload files / New folder, and an
  empty photo timeline offers Upload photos / Import from Google Photos, instead of describing what
  the user could go and do elsewhere.
- **Ctrl+F works from any page**, navigating to Files and focusing the search box, rather than being
  silently inert everywhere but Files.
- Staged Takeout archives survive closing the window; archives that have since been moved or deleted
  are dropped from the restored set.

### Fixed
- Settings showed the local cache as "X of 0 B used" when no cache budget was set. An unset budget
  means *unlimited*, so it now reads "X cached — no limit set" rather than implying a zero cap.
- The cache-budget editor fired a `SetCacheBudget` round-trip — and a toast — on every step, so a
  run of `+` clicks applied a series of caps the user never asked for and stacked a column of
  toasts. It now waits for the value to settle.
- A long pin list pushed everything below it off the end of Settings. It shows the first six with a
  "Show all N" row for the rest.

## [1.8.2] — 2026-08-17

Closes the two findings 1.8.1's live verification produced (B85, B86) and finishes the data-safety
audit entries that had been sitting as "fixed in code, verification pending" since 1.0 (B49–B55).
No schema change. Schema: **28**.

The read path no longer assumes a revision is a series of 4 MiB blocks; it takes the geometry from
the revision. The B85 investigation also **contradicted its own bug report** — see Notes, because
the conclusion recorded there was that reads of such files were losing data, and they were not.

### Fixed
- A folder switched from mirror to on-demand now shows the files the mirror pass itself uploaded.
  The sync engine created nodes on the remote without invalidating the parent's cached child
  listing, and that listing is a database flag rather than an in-memory cache — so it survived a
  daemon restart, and the files stayed invisible until the folder was switched back. Every remote
  mutation the engine makes (folder create, file upload, and the three trash paths) now drops the
  parent's cached listing by uid, which reaches a folder that no mount has resident — the case a
  mirror folder always is (`docs/BUGS.md` B86).
- `pdfs ls` and `pdfs refresh` accept a path under any mount the daemon owns, not only the primary
  one. Both previously answered "is not under the mountpoint" for anything inside a secondary
  on-demand mount, which left a folder serving a stale listing with no manual way to re-enumerate
  it. A path under nothing this daemon has mounted still gets the same error as before.
- A file whose blocks are not 4 MiB is no longer read twice over. Block offsets came from
  `index * 4 MiB`, so on a revision laid out differently every block the client asked for
  straddled two of the revision's own, and each was fetched and decrypted to answer for one — then
  cached at boundaries the next read would not ask about. Offsets now come from the revision's
  recorded block sizes, and the on-disk cache, the in-memory ring and the in-flight fetch key
  address a block by the byte range it covers rather than by its index (`docs/BUGS.md` B85).

### Changed
- The block cache records each block's plaintext start alongside its `(mtime, size)` tag, and each
  revision's block table in a small sidecar beside its blocks. Blocks cached by an earlier release
  carry no start; they are honoured wherever the old 4 MiB assumption and the new plan agree on
  the offset, which is every file this client uploaded — so the existing cache survives the
  upgrade intact and is quietly refetched only for the files it was placing wrongly.

### Notes
- **B85's diagnosis was wrong, and the entry has been corrected rather than closed.** It read a
  set of journal lines as proof that this client was requesting wrong byte ranges and being saved
  only by B84's repair path. `RevisionReader::read_at` does not work that way: it plans over the
  revision's real block sizes and clamps every block to the range asked for, identically in the
  0.6.0 the client builds against and in every earlier version. A read can therefore never return
  more bytes than it requested — yet every quoted line shows exactly that (`blen=4194304
  got=4939506`), and the one place in the client that logs that shape can only reach it on the
  opposite condition. The numbers were either transcribed with two fields swapped or captured from
  a build not in the history; they want re-capturing from the journal before anything is concluded
  from them. What was real is the assumption itself, and that is what this release removes — a
  cost fix, not a correctness one. Nothing here changes what a read returns.
- The first read of a file still plans on the 4 MiB assumption, and learns the real geometry as a
  side effect of opening the reader it needs anyway. Resolving a reader merely to *plan* would
  reintroduce the per-read key derivation the block cache exists to avoid, so the first read of a
  non-4-MiB file pays one straddling fetch and then self-corrects.
- Seven data-safety audit entries (B49–B55) moved from "fixed in code, verification pending" to
  verified. The fixes were all genuinely present and needed no change; what they lacked was the
  injected-failure testing each entry asked for, and that is what was written — unwritable
  directories and `chmod 000` subtrees for permission failures, a real `/dev/shm`↔`/tmp` device
  boundary for the cross-filesystem fallbacks, SQLite's `max_page_count` for a full disk, an abort
  trigger for a failed insert, and truncated and unpublished sidecars for the crash boundaries.
  Two seams were added to make failure arrangeable at all: `stage_write_at`, mirroring the
  `preserve_write_at` that already existed, and `walk_local_tree` lifted out of the sync engine so
  the local scan can be driven against a real tree without a daemon.
- **Two of those entries are not fully closed, and say so.** B51 and B52 concern crash consistency,
  and nothing short of a machine actually losing power tests that; the crash *boundaries* are
  covered by reconstructing on disk exactly what a crash at each point leaves. B54 also diverges
  from its required fix on purpose: it has no "deliberate delete" confirmation path, so a total
  local wipe is refused outright rather than offered for confirmation. That is stricter than asked
  for, and the cost is that a user who really did delete everything must remove and re-add the
  sync folder.
- B86's fix routes only `ls` and `refresh` to the owning mount. The other path-addressed control
  requests — pin, rename, move, delete, sharing — still resolve against the primary mount only.
  That is a larger change and was not what blocked the repro; it is recorded as an open follow-up
  (`docs/BUGS.md` B88).
- Three findings were opened rather than fixed: the geometry above is learned one read late, so a
  non-4-MiB file pays a single wasted fetch on its first read (B87); the remaining path-addressed
  control requests are still primary-only (B88); and the container-level `CLAUDE.md` still
  describes the SDK dependency as 0.1.11 when 1.7.1 bumped it to 0.6.0, which is what sent the
  B85 investigation to the wrong source tree to begin with (B89).

## [1.8.1] — 2026-08-16

Some files read short through the mount and reported success — an application got a truncated
copy with nothing anywhere saying so (`docs/BUGS.md` B84). Found because GNOME's file indexer
kept complaining that PNGs under `~/ProtonDrive/Pictures` were corrupt; it was right. The rest
of this release is the long-standing architectural backlog from the July concurrency audits
(B25, B32, B39, B40, B43, B44), each verified against the current code before being fixed.
Schema: **28** — migration V28 adds `sync_entry.local_mtime_ns`.

### Fixed
- A read no longer trusts a revision whose recorded block sizes disagree with the file's size.
  Such a file leaves the block/range path entirely: it is fetched through the whole-file,
  manifest-verified download — the same path `pdfs pin` uses, and the reason pinning was the
  workaround — and served from the resulting cached blob. One download per file however many
  reads discover the problem at once, and files above 512 MiB fail `EIO` with a note to pin
  them rather than pulling down gigabytes for one read.
- A block that comes back shorter than the file's size implies is never served, cached or kept
  in memory. Assembling a read out of short blocks is what quietly produced the truncation:
  the missing bytes were simply not appended, the kernel handed userspace a short read, and
  every tool reads a short read as end-of-file.
- A synced folder no longer reports the same deletion as an error on every pass. Deleting a
  local file that something else had already deleted counted as a failure, which kept its
  baseline and made the next pass try again — forever. A path that is already gone is the
  state the sync pass wanted (`docs/BUGS.md` B42).
- A mirror folder no longer misses an edit made in the same second as its last sync. Change
  detection compared whole seconds, so rewriting a file in place without changing its length
  read as "unchanged" and never uploaded — the remote silently stayed behind until something
  else about the file moved. Baselines now record the modification time to nanoseconds
  (`docs/BUGS.md` B25).
- A sync download no longer overwrites an edit that finished while it was running. The
  destination is re-checked in the last moment before the download is published, and a local
  file that has moved on since the pass planned for it is kept as a conflict copy — the same
  resolution a both-sides-changed conflict gets (`docs/BUGS.md` B39).
- An upload interrupted by a writer no longer reports itself as synchronized. The baseline now
  records the content that actually went up rather than whatever is on disk when the transfer
  ends, so a revision torn by a concurrent write is replaced by a clean one on the next pass
  instead of standing as the file's content on Drive (`docs/BUGS.md` B40).
- Listing a directory that changes while it is being read no longer skips or repeats entries.
  `readdir` resumed by index into a listing rebuilt on every call, so a create or a trash
  between two pages shifted everything after it. The listing is now frozen for the life of the
  directory handle (`docs/BUGS.md` B43).
- Opening a file for writing while a previous close is still publishing no longer discards that
  close's revision. The base is re-checked at the moment the write handle is installed, rather
  than trusted across a copy that can be the size of the whole file (`docs/BUGS.md` B32).
- Unmounting now stops and joins the daemon's background workers instead of leaving them
  running. The drain, sync engine, conflict sweep, online probe, local indexer and control
  listener share a stop signal and interruptible waits, so an in-process remount no longer
  starts a second set on top of the first (`docs/BUGS.md` B44).

### Notes
- The size `stat` reports was always the correct one; it is the reader's belief about where
  blocks end that was wrong, so nothing about reported sizes changes.
- Verified live on the affected account: four multi-block PNGs that had been reading short now
  deliver their full size, and the journal shows each one repaired. The diagnostics also
  answered the open question, and not as expected — the revision metadata is fine; those files
  simply do not have 4 MiB blocks, and this client assumes they do. Filed as `docs/BUGS.md`
  B85. Until that is fixed, a file with non-4-MiB blocks is downloaded whole on its first read.
- Migration V28's new column is nullable rather than converted from the existing seconds. A
  baseline row written before this release has no sub-second time to recover, and inventing
  zero for it would make every already-synced file compare as changed and re-upload an entire
  mirror on first start; `NULL` keeps those rows comparing exactly as they did, and each gains
  a real value the next time its path syncs.
- Three audit entries closed without a code change, having been fixed already or being correct
  as they stand: sync-folder removal is serialized against reconciliation (B41), the drain's
  database contention was removed by the read-only connection pool and the claim column (B30),
  and the refusals for symlinks, hard links, device nodes and `chmod` are deliberate — Drive
  cannot represent them, and a local-only representation no other Proton client can read would
  be worse than a clean refusal (B31).
- Six of this release's fixes were then driven live against the installed 1.8.1 on a real
  account: the same-second edit uploads (B25), three rapid rewrites of a 64 MiB file publish the
  third one byte for byte (B32), a write racing a download survives as a conflict copy (B39), an
  upload torn by a concurrent write heals itself on the following pass (B40), a `getdents64`
  walk with a 160-byte buffer against a directory mutated between pages returns every entry
  exactly once (B43), and a restart of a daemon with six mounts and a busy drain stops in 110 ms
  and comes back at the same thread count (B44). B42 could not be driven from a single machine —
  see B86 below.
- One new bug came out of the verification: an on-demand mount serves a folder listing that
  predates the sync engine's own uploads, so files the mirror pass created are invisible until
  the folder is switched back (`docs/BUGS.md` B86). Nothing is lost — they are on the server and
  come back on the next mirror pass — but they cannot be seen or named while the folder is
  on-demand, which is also what blocks B42's live verification.

## [1.8.0] — 2026-08-16

A queued write whose node had left the local tree was retried every five seconds forever and
counted as an ordinary pending upload — 28 of them, holding 18.4 GiB, had been doing that for
30 days on the machine that found it (`docs/BUGS.md` B83). Schema: 27 — migration V27 adds
`pending_op.access_deferred_since`.

### Fixed
- The drain no longer reads "I have never heard of this node" as "you may not write this
  node". A missing authority is now resolved against the remote: the node is re-interned if
  it is still there, and reported as a real failure if it is gone. Ops that had been stuck
  invisibly for weeks now say what is wrong with them on the first pass.
- A create or mkdir resolves its *parent* as the authority, so the refetch asks about the
  folder rather than the node it has not made yet.

### Added
- Access deferrals are bounded. A deferral still costs no attempt and records no error for
  the first five minutes — the case it exists for is a share downgraded mid-queue and undone
  a moment later — but past that window each recheck records a failure, so the op enters the
  ordinary backoff and appears in `failing_ops` and the `pdfs status` error text like any
  other stuck operation. The first deferral of a run is logged at `warn` rather than `debug`.

### Notes
- No staged data is touched by any of this. A reported failure keeps its `pending_op` row and
  its staged blob exactly as before; the change is in what the user is told, and in the queue
  no longer waiting on a permission change that was never coming.

## [1.7.1] — 2026-08-16

Write-back throughput follow-up to 1.7.0, same audit
(`docs/plans/audit-2026-08-15-perf-locks.md`). Schema: 26 — migration V26 adds
`pending_op.claimed_at`.

### Added
- Parallel write-back drain: three workers share the queue through a `pending_op.claimed_at`
  claim column (migration V26), so a large upload no longer holds every queued rename, trash
  and small write behind it. Ordering is preserved per node — the claim query never offers
  two workers ops for the same uid — and claims left by a crashed run are cleared at open.
- An upload already on the wire is cancelled when a newer write, a trash or a discard
  supersedes it, instead of spending the uplink on a revision the next operation replaces.

### Changed
- The revision debounce is adaptive: it widens toward how long that node's last upload
  actually took (bounded to 2–60 s), so a file saved faster than it can be sent supersedes
  in the queue rather than mid-upload.
- Workspace deps bumped to `proton-sdk` / `proton-drive-rs` 0.6.0.

## [1.7.0] — 2026-08-16

Performance and robustness pass over the mount, from the architecture audit in
`docs/plans/audit-2026-08-15-perf-locks.md`. Schema: 25.

### Added
- Sequential-read prefetch (`Core::prefetch_ahead`): per-file sequential detection, depth
  doubling 2→8, reset to 0 after a seek, skipping blocks already cached, and bounded by its
  own permit budget so it can never queue ahead of a demand read.
- Single-flight block fetching (`BlockFlight`) keyed on `(uid, mtime, size, block)`, so a
  demand read, kernel read-ahead and prefetch of the same block share one download+decrypt.
- In-memory block LRU (`BlockRing`) in front of *both* block paths; a block read off disk is
  promoted into it, so the following ~31 kernel reads of that 4 MiB block cost nothing.
- Read-only SQLite connection pool (`ReadPool` / `Db::read`) with every `SELECT`-only method
  routed at it, so a read no longer waits on the write connection.
- `nodes.path` persisted and backfilled, replacing the recursive `path_of` walk.
- Single-writer `flock` on the database; a `SQLITE_CORRUPT`/`NOTADB` file is quarantined as
  `cache.db.corrupt-<ts>` (WAL sidecars too) and rebuilt rather than failing the mount.
- `VACUUM` and the deep `integrity_check` now ack immediately and run as background jobs;
  `pdfs doctor` polls for the verdict.
- Staging reconcile at mount: staged blobs no queued operation refers to are re-queued, or
  named in the log when they cannot be addressed.
- Queue/staging visibility — `Status` gained `parked_uploads`, `failing_ops`,
  `failing_error`, `staged_bytes`, `staged_oldest_secs`; `pdfs status` prints them when
  non-zero.
- `statfs` implemented against the account quota; FUSE `init` negotiates `max_readahead`,
  `max_background`, `PARALLEL_DIROPS` and `CACHE_SYMLINKS`; `blksize` raised to 1 MiB.

### Changed
- `State` no longer writes to SQLite under the inode lock — mutations queue into an outbox
  applied after the lock is released, so interning a 5000-child listing no longer commits a
  transaction with the whole mount frozen.
- Re-listing an unchanged folder no longer touches its subtree; when a subtree really moved,
  one recursive walk carries both the new path and the inherited trashed flag.
- `release(2)` no longer gap-fills from the network: it stages an incomplete blob from local
  caches only and the drain thread finishes it off the dispatch loop.
- A partial write over an undrained one is merged instead of refused.
- Size-upgrade waiters park on a queue instead of occupying a worker thread, capped at 8
  folders in flight; past the cap `stat` answers provisionally.
- Block-cache disk writes moved off the read's critical path; no more fsync per cached block.
- Cache LRU touches buffered in memory and flushed in one transaction.
- Search: sync-folder list and pin lookups hoisted out of the per-hit loop.
- SQLite tuned (`cache_size`, `mmap_size`, `temp_store=MEMORY`, `wal_autocheckpoint`) and
  three new indexes added.
- Mount registry lock released before FUSE teardown/join; kernel notifications batched under
  the state lock and flushed after it.

### Fixed
- **Data loss:** `ENOSPC` is now propagated from `write`/`fsync`/staging instead of being
  swallowed, with emergency eviction wired up and scratch marked durable before any staging
  error; a failed `record_pending_write` fails `release` rather than dropping the write.
- **Data loss:** the conflict sweep no longer discards queued operations after the trash
  round trip.
- **Data loss:** `rescue_scratch` moves a blob with an unreadable sidecar to `recovery/`
  unaccompanied instead of fabricating a sidecar for it.
- Own-sealed revisions are persisted (7-day TTL), so a restart no longer reopens the
  transient-download fork window fixed in 1.1.0.
- Depth-capped `is_pinned` (cycle-safe), daemon write timeout, and every client-supplied
  `limit` clamped.
- `recover_fsynced_writes` no longer scans the recovery directory on every idle pass.

## [1.6.0] — 2026-08-12

Search-index correctness and ranking (`docs/plans/search-index.md`). Schema: 21 —
migration V21 rebuilds `nodes_fts`.

### Fixed
- **B80** — 29% of the account was missing from the search index. `node_is_indexable_tx`
  required a null-parent ancestor, which only the My Files root has, so every node under a
  device folder was dropped from `nodes_fts` on its first upsert after the v16 backfill
  (2,705 of 9,252 nodes on the account this was diagnosed against). The rule now matches the
  backfill, migration V21 replays it, nodes under a trashed folder stay out, and the walk is
  depth-capped.
- **B81** — the prompt labelled every Drive hit "My files", including device folders; pin
  rows also took `is_dir` from `Pin::recursive`.
- **B82** — a `parent_uid` cycle hung the daemon on any short search: the recursive CTEs in
  `path_of` and the pin walk use `UNION ALL`, which does not deduplicate. `path_of` is now
  depth-capped at 256 and returns the truncated path.

### Changed
- Local search ranking: whole-query prefix matches get their own lane (newest first) ahead
  of trigram rank, which on a home directory full of dependency trees was burying the
  obvious answer — 73% of the 500 best-ranked candidates for "test" came from one Go module
  cache. The single-character lane, which recovers a typo that destroys every trigram, stays
  behind it.

## [1.5.0] — 2026-08-11

Schema: 20.

### Added
- **`pdfs-prompt --dmenu`** — the same search through an external dmenu-style launcher
  (fuzzel, rofi, wofi, tofi, bemenu, dmenu) instead of the built-in GTK HUD, so the prompt
  matches a tiling-WM desktop. A launcher filters a fixed list rather than re-querying per
  keystroke, so searching is a two-step loop; `--query` skips the first step, fuzzel and rofi
  get file-type icons. Configurable as `"prompt": { "mode": "dmenu", "menu": [...] }`, with
  `--gtk` overriding for one invocation.
- **Configurable open-with rules** (`pdfs-core/src/opener.rs`): an ordered list of name/class
  patterns in `config.json` under `open_with`, each mapped to argv and optionally wrapped in
  a terminal, first match wins, falling back to `xdg-open`. Lets "open a text file" mean
  `nvim` in a terminal without breaking every graphical caller. Absent config reproduces the
  old behaviour exactly.

### Fixed
- The prompt and dmenu openers hand applications the cached file while matching rules
  against the *original* Drive filename, so e.g. `.md` files stop being routed by their
  cache-path extension.

## [1.4.0] — 2026-08-10

Schema: 20.

### Added
- **File version history** (`pdfs-fuse/src/revisions.rs` + a GTK versions dialog): list a
  file's revisions, restore one, delete one, or write an old one out to a local path. A
  restore re-points the file server-side, so no content crosses the wire and nothing enters
  the drain queue; the daemon drops its cached content and repopulates on the next read.
- **Persistent SDK entity cache** (`pdfs-core/src/sdkcache.rs`): the SDK's decrypted node
  metadata now survives a daemon restart instead of re-walking the tree. It lives in its own
  `sdk_cache.db`, deliberately off the daemon's hot `cache.db` mutex, holds no key material,
  needs no migrations, and is cleared on logout.
- Per-node outcomes for batch operations (`pdfs-core/src/batch.rs`): `trash`/`restore`/
  `delete`/`move` report one result per node, so a node the server rejects no longer fails
  the whole batch.
- Photo viewer page in the GUI and richer photo metadata in the details pane.

### Changed
- SDK telemetry routed into `tracing`, so its transfer/block-storage/request spans land in
  the daemon log instead of a no-op sink.
- A file that fits in one block uploads as a single atomic request rather than the
  draft/block/commit sequence.

## [1.3.0] — 2026-07-31

Schema: 19.

### Added
- **Photo albums** — `PhotoAlbums` / `AlbumPhotos` control requests, daemon-side `albums.rs`
  and a GUI albums page (the former gallery view, renamed). Albums other people share with
  you are included; their photos are persisted per album because a shared album's photos
  never appear in your own timeline. Served stale-while-refreshing like the timeline.
- **GUI "Locations" page** — one row per mount spec: the primary `~/ProtonDrive` mount
  alongside every folder this computer backs up, mirrored or on-demand. Called *Locations*
  rather than *Mounts* because a mirror folder is a plain directory with no FUSE session.
  It absorbs the old Computers page's actions and the mountpoint chooser from Settings.
- `role` on shared-node metadata (`viewer`/`editor`/`admin`), defaulted for wire-compat with
  older clients and daemons.
- FUSE acceptance coverage for the permission-based mounts.

## [1.2.1] — 2026-07-31

Schema: 18.

### Fixed
- Migration bug that could leave the `ProtonDrive` mount unwritable after upgrade.
- Permission error on on-demand mounts.
- B78.

### Changed
- Release pipeline: `.deb` signing added and `.rpm` signing fixed.

## [1.2.0] — 2026-07-29

Sharing and multi-mount release. Schema: 18.

### Added
- **Shared with me**: shares others sent you are listed, verified and mountable, including on
  the primary mount.
  They appear under a synthetic `Shared with me` directory on a virtual volume
  (`pdfs-fuse/src/virtual.rs`), with name collisions and over-long components resolved by
  its own naming rules.
- Per-share access model (`db/share_access.rs`): the effective role of each shared root is
  persisted and kept resident in mount state, so interning an inode never costs a query. The
  database stays the restart/offline authority — every role change is written through before
  the cache updates. A share you cannot write is presented POSIX read-only.
- Unified location model (`pdfs-core/src/mounts.rs`, `db/mounts.rs`): one presentation shape
  for every local Proton Drive location, joining device sync state with a new `mount` table.
  `MountMode` is `Mirror` (full local copy, reconciled both ways) or `OnDemand` (FUSE session
  fetching on access), with an `Unknown` fallback so a mode written by a newer client does
  not break an older one.

## [1.1.1] — 2026-07-27

Schema: 16.

### Fixed
- Trash refresh did not pull updates.
- Packaging: `PKGBUILD` was left at 1.1.0 by the 1.1.1 version bump, failing the release
  workflow's tag/manifest/PKGBUILD agreement check.

## [1.1.0] — 2026-07-26

Conflict-handling and concurrency release. Schema: 16.

### Added
- Conflict sweep (`pdfs-fuse/src/sweep.rs`, 5-minute cadence): removes conflict copies proven
  identical by size + `content_sha1`, surfaces divergent ones once as an activity entry, and
  never removes what it cannot prove.
- Sweep mode and `.pdfsignore`-driven conflict handling; ignore rules are rebuilt per sync
  pass so edits take effect without a restart.
- Substantially extended FUSE acceptance suite.

### Fixed
- **B69** — spurious `(sync-conflict)` copies. Revision identity now uses the server's
  `revision_id` rather than `(mtime, size)`, which the server re-stamps on seal; the planner
  gained `AdoptBaseline` so an equal-size no-baseline pair is recorded instead of forked on
  first reconcile.
- **B70** — browser downloads into an on-demand mount had their in-flight temporaries sealed
  as canonical revisions. Transient names are recognised and held until the name is finalized.
- Assorted race conditions and concurrency bugs on the write/drain paths.

### Changed
- Workspace deps bumped to `proton-sdk` / `proton-drive-rs` 0.2.2.

## [1.0.0] — 2026-07-22

First stable release: FUSE files-on-demand mount, sync daemon under `proton-drive.service`,
`pdfs` CLI and the GTK4 app, on top of the pure-Rust Proton Drive SDK. Schema: 16.

### Fixed
- The outstanding FUSE defects tracked in `docs/BUGS.md`, plus a truncate defect, validated
  by a new POSIX compliance suite for the filesystem.

[4.4.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.4.1
[4.4.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.4.0
[4.3.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.3.1
[4.3.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.3.0
[4.2.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.2.0
[4.1.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.1.0
[4.0.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v4.0.0
[3.10.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.10.0
[3.9.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.9.0
[3.8.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.8.1
[3.5.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.5.0
[3.4.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.4.1
[3.4.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.4.0
[3.3.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.3.0
[3.2.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.2.1

[3.2.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.2.0

[3.1.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.1.2

[3.1.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.1.1

[3.1.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.1.0

[3.0.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v3.0.0

[2.10.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.10.0
[2.9.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.9.0
[2.8.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.8.2
[2.8.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.8.1
[2.8.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.8.0
[2.7.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.7.0

[2.6.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.6.2
[2.6.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.6.1
[2.6.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.6.0
[2.5.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.5.0
[2.4.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.4.0
[2.3.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.3.0
[2.2.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.2.2
[2.2.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.2.1
[2.1.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.1.0
[2.0.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v2.0.0
[1.11.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.11.1
[1.11.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.11.0
[1.10.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.10.2
[1.10.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.10.1
[1.10.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.10.0
[1.9.3]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.9.3
[1.9.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.9.2
[1.9.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.9.1
[1.9.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.9.0
[1.8.2]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.8.2
[1.8.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.8.1
[1.8.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.8.0
[1.7.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.7.1
[1.7.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.7.0
[1.6.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.6.0
[1.5.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.5.0
[1.4.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.4.0
[1.3.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.3.0
[1.2.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.2.1
[1.2.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.2.0
[1.1.1]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.1.1
[1.1.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.1.0
[1.0.0]: https://github.com/narrrl/proton-drive-linux/releases/tag/v1.0.0
