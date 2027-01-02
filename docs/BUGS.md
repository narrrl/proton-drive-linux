# Bug ledger

Every defect and side finding tracked for this client: how it was found, what caused it, how it
was fixed, and how the fix was checked. The entries are in [`bugs/`](bugs), fifty to a file. The
[index](#index) sorts them by status and links to each.

To report a problem, [open an issue](https://github.com/narrrl/proton-drive-linux/issues/new/choose)
and include what [Troubleshooting](guide/troubleshooting.md#reporting-a-problem) lists. An issue that
turns out to be a defect gets an entry here.

- [Numbers](#numbers)
- [Statuses](#statuses)
- [Adding an entry](#adding-an-entry)
- [Index](#index)

## Numbers

Code comments, tests and acceptance cases refer to entries by number, for example
`docs/BUGS.md B123` or the case `regression B123`. A number is therefore permanent: an entry is
never renumbered or removed, and a number is never reused. B76 and B77 were never assigned.
Findings about the acceptance runner itself are numbered `T<n>`.

## Statuses

| Status | Meaning |
|---|---|
| **Open** | Not fixed |
| **Partly fixed** | Part of it is fixed; the entry says what is left |
| **Fixed (unverified)** | The change is in and has unit or simulation coverage, but nobody has driven the real flow against a live account since. It stays so until someone does |
| **Fixed** | Fixed and checked: on a live account, by the acceptance suite, or by the test the entry names. A date says when |
| **Won't fix** | Understood and accepted on purpose; the entry says why |
| **Not a bug** | The behaviour is correct or the report was mistaken. Kept as a record |
| **Closed** | No longer applies |

Older entries use other words for the same states, such as "fixed in code", "fixed in-tree" or
"live-validated". The index sorts each entry into one of the states above; the entry keeps its
original wording.

## Adding an entry

1. Take the next free number and add the entry at the top of the newest file in
   [`bugs/`](bugs). A file holds fifty numbers, so B501 starts `b501-b550.md`.
2. Record how the bug was **found**, not only what it is. The reproduction is the expensive part.
3. Name the test that covers the fix: a unit test, a simulation seed, or an acceptance case named
   `regression B<n>` (see [Testing](development/testing.md#regressions-and-open-bugs)).
4. Add the entry to the [index](#index). When its status changes, update the status line and move
   it in the index in the same change.

```markdown
### B196 — What the user sees, in one line

**Status:** Open
**Found:** 2026-10-06, how it was found
**Where:** `crates/pdfs-fuse/src/drain.rs`, `Core::function`

**Repro:** The steps, and what happens.

**Cause:** Why it happens.

**Fix:** What changed, and why that is the right layer.

**Verified:** The test, run or check that shows it, with its date.
```

## Index

### Open

| Entry | Title | What is left |
|---|---|---|
| [B307](bugs/b301-b350.md#b307--a-write-in-the-echoes-simulation-can-wait-20-s-for-a-drive-call-that-never-answers) | A write in the echoes simulation can wait 20 s for a Drive call that never answers | Cause not found; seen once in CI. Needs the logs of a failing run |
| [B91](bugs/b051-b100.md#b91--the-daemon-hung-overnight-and-nothing-could-say-what-it-was-waiting-on) | The daemon hung overnight, and nothing could say what it was waiting on | The cause is not diagnosed; the daemon now reports where it is stuck and is restarted. Needs a new occurrence |

### Partly fixed

| Entry | Title | What is left |
|---|---|---|
| [B64](bugs/b051-b100.md#b64--stable-publishing-lacks-data-safety-and-recovery-gates-crit-12) | Stable publishing lacks data-safety and recovery gates (CRIT-12) | Recovery approval before a release. Needs the maintainer's decision |

### Fixed, not verified live

The change is in and has unit or simulation coverage. Nobody has driven the real flow against
a live account since.

| Entry | Title |
|---|---|
| [B494](bugs/b451-b500.md#b494--an-edit-made-as-another-computer-deletes-or-renames-the-file-goes-to-the-trash) | An edit made as another computer deletes or renames the file goes to the trash |
| [B493](bugs/b451-b500.md#b493--a-new-file-under-a-name-a-rename-on-its-way-gave-away-lands-as-a-conflict-copy) | A new file under a name a rename on its way gave away lands as a conflict copy |
| [B308](bugs/b301-b350.md#b308--a-write-opened-over-a-queued-edit-took-the-trees-older-size) | A write opened over a queued edit took the tree's older size |
| [B440](bugs/b401-b450.md#b440--a-new-file-under-a-name-an-unanswered-rename-gave-away-lands-as-a-conflict-copy) | A new file under a name an unanswered rename gave away lands as a conflict copy |
| [B441](bugs/b401-b450.md#b441--the-shutdown-block-of-a-killed-daemon-stays) | The shutdown block of a killed daemon stays |
| [B446](bugs/b401-b450.md#b446--clearing-the-cache-can-delete-files-kept-offline) | Clearing the cache can delete files kept offline |
| [B447](bugs/b401-b450.md#b447--a-save-on-a-full-disk-fails-although-the-cache-then-gives-way) | A save on a full disk fails although the cache then gives way |
| [B479](bugs/b451-b500.md#b479--a-hit-found-in-pdfs-prompt---fzf-opens-as-if-it-were-a-pinned-file) | A hit found in `pdfs-prompt --fzf` opens as if it were a pinned file |
| [B480](bugs/b451-b500.md#b480--selecting-a-file-asks-drive-about-it-while-the-details-pane-is-closed) | Selecting a file asks Drive about it while the details pane is closed |
| [B481](bugs/b451-b500.md#b481--a-built-in-pattern-turned-off-and-on-again-overrides-the-users-exceptions) | A built-in pattern turned off and on again overrides the user's exceptions |
| [B482](bugs/b451-b500.md#b482--a-setting-that-could-not-be-saved-looks-changed) | A setting that could not be saved looks changed |
| [B427](bugs/b401-b450.md#b427--a-folder-read-right-after-a-change-shows-it-as-it-was-before) | A folder read right after a change shows it as it was before |
| [B422](bugs/b401-b450.md#b422--a-new-revision-whose-size-was-not-read-back-cannot-be-opened-for-writing-offline) | A new revision whose size was not read back cannot be opened for writing offline |
| [B426](bugs/b401-b450.md#b426--a-deleted-file-comes-back-when-drive-finishes-its-upload-late) | A deleted file comes back when Drive finishes its upload late |
| [B423](bugs/b401-b450.md#b423--a-file-deleted-and-made-again-around-a-restart-gets-a-conflict-copy) | A file deleted and made again around a restart gets a conflict copy |
| [B56](bugs/b051-b100.md#b56--database-schema-version-parsing-fails-open-high-13) | Database schema version parsing fails open (HIGH-13) |
| [B263](bugs/b251-b300.md#b263--a-mount-that-can-never-succeed-retries-every-5-s-and-tells-only-the-journal) | A mount that can never succeed retries every 5 s and tells only the journal |
| [B428](bugs/b401-b450.md#b428--offline-a-file-with-a-partial-edit-in-the-queue-cannot-be-changed-again) | Offline, a file with a partial edit in the queue cannot be changed again |
| [B414](bugs/b401-b450.md#b414--a-slow-start-of-ffmpeg-turns-video-thumbnails-off) | A slow start of ffmpeg turns video thumbnails off |
| [B432](bugs/b401-b450.md#b432--opening-a-photo-or-a-shared-file-holds-all-of-it-in-memory) | Opening a photo or a shared file holds all of it in memory |
| [B413](bugs/b401-b450.md#b413--a-thumbnail-just-made-is-made-again) | A thumbnail just made is made again |
| [B425](bugs/b401-b450.md#b425--a-file-deleted-while-it-uploads-is-read-back-from-drive-before-it-is-trashed) | A file deleted while it uploads is read back from Drive before it is trashed |
| [B442](bugs/b401-b450.md#b442--the-control-socket-spins-when-the-daemon-is-out-of-file-descriptors) | The control socket spins when the daemon is out of file descriptors |
| [B417](bugs/b401-b450.md#b417--what-is-written-while-a-conflict-copy-is-made-is-lost) | What is written while a conflict copy is made is lost |
| [B415](bugs/b401-b450.md#b415--a-file-saved-while-a-folder-goes-online-only-is-deleted) | A file saved while a folder goes online-only is deleted |
| [B429](bugs/b401-b450.md#b429--the-takeout-import-leaves-out-a-photo-with-the-name-and-size-of-another) | The Takeout import leaves out a photo with the name and size of another |
| [B418](bugs/b401-b450.md#b418--two-new-files-become-one-on-drive-after-a-lost-answer) | Two new files become one on Drive after a lost answer |
| [B430](bugs/b401-b450.md#b430--correcting-a-photos-date-loses-its-place-its-video-and-some-of-its-albums) | Correcting a photo's date loses its place, its video and some of its albums |
| [B384](bugs/b351-b400.md#b384--a-crash-between-two-steps-of-a-save-loses-a-synced-write) | A crash between two steps of a save loses a synced write |
| [B385](bugs/b351-b400.md#b385--a-crash-during-an-upload-makes-the-next-save-a-conflict-copy) | A crash during an upload makes the next save a conflict copy |
| [B387](bugs/b351-b400.md#b387--an-append-after-two-crashes-writes-zeros-over-the-file) | An append after two crashes writes zeros over the file |
| [B388](bugs/b351-b400.md#b388--a-renamed-file-whose-upload-was-not-answered-is-uploaded-twice) | A renamed file whose upload was not answered is uploaded twice |
| [B434](bugs/b401-b450.md#b434--a-file-moved-on-another-device-stays-in-its-old-folder-too) | A file moved on another device stays in its old folder too |
| [B389](bugs/b351-b400.md#b389--a-synced-folder-deletes-a-file-another-device-just-changed) | A synced folder deletes a file another device just changed |
| [B390](bugs/b351-b400.md#b390--deleting-a-file-can-trash-another-devices-empty-file) | Deleting a file can trash another device's empty file |
| [B392](bugs/b351-b400.md#b392--a-file-moved-away-at-the-same-moment-makes-a-new-one-a-conflict-copy) | A file moved away at the same moment makes a new one a conflict copy |
| [B437](bugs/b401-b450.md#b437--a-full-disk-can-stay-full-although-the-cache-could-give-way) | A full disk can stay full although the cache could give way |
| [B393](bugs/b351-b400.md#b393--a-killed-daemon-can-leave-a-program-hanging-for-good) | A killed daemon can leave a program hanging for good |
| [B394](bugs/b351-b400.md#b394--a-crash-right-after-a-new-file-landed-makes-the-next-save-a-conflict-copy) | A crash right after a new file landed makes the next save a conflict copy |
| [B396](bugs/b351-b400.md#b396--windows-a-move-under-a-new-name-is-refused-for-the-old-one) | Windows: a move under a new name is refused for the old one |
| [B397](bugs/b351-b400.md#b397--windows-a-file-replaced-just-before-a-restart-comes-back) | Windows: a file replaced just before a restart comes back |
| [B398](bugs/b351-b400.md#b398--a-change-queued-as-its-file-is-deleted-is-tried-for-ever) | A change queued as its file is deleted is tried for ever |
| [B399](bugs/b351-b400.md#b399--a-kill-as-a-file-is-made-leaves-an-empty-conflict-copy) | A kill as a file is made leaves an empty conflict copy |
| [B439](bugs/b401-b450.md#b439--a-file-changed-while-it-is-made-available-offline-cannot-be-read-offline) | A file changed while it is made available offline cannot be read offline |
| [B400](bugs/b351-b400.md#b400--a-kill-as-a-save-is-queued-leaves-a-small-file-in-the-cache) | A kill as a save is queued leaves a small file in the cache |
| [B444](bugs/b401-b450.md#b444--a-deleted-file-lets-go-of-a-name-an-unanswered-rename-may-have-given-it) | A deleted file lets go of a name an unanswered rename may have given it |
| [B401](bugs/b401-b450.md#b401--windows-a-kill-as-a-folder-is-made-later-takes-files-off-the-pc) | Windows: a kill as a folder is made later takes files off the PC |
| [B402](bugs/b401-b450.md#b402--a-mirror-pass-fails-on-a-folder-that-became-a-file) | A mirror pass fails on a folder that became a file |
| [B403](bugs/b401-b450.md#b403--a-file-whose-upload-was-not-answered-gets-a-conflict-copy-after-a-restart) | A file whose upload was not answered gets a conflict copy after a restart |
| [B405](bugs/b401-b450.md#b405--a-file-moved-out-of-a-folder-that-is-then-deleted-is-stuck-in-the-trash) | A file moved out of a folder that is then deleted is stuck in the trash |
| [B406](bugs/b401-b450.md#b406--a-save-is-lost-when-the-daemon-is-killed-as-the-new-files-upload-is-confirmed) | A save is lost when the daemon is killed as the new file's upload is confirmed |
| [B407](bugs/b401-b450.md#b407--a-new-file-deleted-just-before-a-kill-comes-back-empty) | A new file deleted just before a kill comes back empty |
| [B408](bugs/b401-b450.md#b408--a-file-drive-made-moments-ago-is-taken-for-deleted-after-a-restart) | A file Drive made moments ago is taken for deleted after a restart |
| [B409](bugs/b401-b450.md#b409--a-file-moved-during-an-upload-shows-in-two-folders) | A file moved during an upload shows in two folders |
| [B433](bugs/b401-b450.md#b433--a-crash-of-the-app-can-save-the-password-in-a-core-dump) | A crash of the app can save the password in a core dump |
| [B421](bugs/b401-b450.md#b421--a-new-file-waiting-for-a-deleted-ones-name-kept-that-one-on-drive) | A new file waiting for a deleted one's name kept that one on Drive |
| [B420](bugs/b401-b450.md#b420--a-kill-as-a-file-is-deleted-while-it-lands-brings-its-first-content-back) | A kill as a file is deleted while it lands brings its first content back |
| [B473](bugs/b451-b500.md#b473--a-debug-build-overflows-its-stack-when-it-checks-the-galleries) | A debug build overflows its stack when it checks the galleries |
| [B410](bugs/b401-b450.md#b410--files-that-took-each-others-names-after-lost-answers-leave-conflict-copies) | Files that took each other's names after lost answers leave conflict copies |
| [B431](bugs/b401-b450.md#b431--a-debug-build-overflows-its-stack-at-start-with-a-photos-library) | A debug build overflows its stack at start with a photos library |
| [B411](bugs/b401-b450.md#b411--a-file-renamed-just-before-a-kill-keeps-its-old-name-in-the-mount) | A file renamed just before a kill keeps its old name in the mount |
| [B443](bugs/b401-b450.md#b443--a-read-fails-when-the-connection-is-back-before-the-read-looks) | A read fails when the connection is back before the read looks |
| [B383](bugs/b351-b400.md#b383--two-stores-of-one-file-at-once-can-fail-or-cache-the-wrong-revision) | Two stores of one file at once can fail, or cache the wrong revision |
| [B380](bugs/b351-b400.md#b380--a-file-renamed-as-its-upload-finishes-stays-under-its-old-name-too) | A file renamed as its upload finishes stays under its old name too |
| [B381](bugs/b351-b400.md#b381--a-settings-change-can-give-up-while-another-process-saves-several) | A settings change can give up while another process saves several |
| [B378](bugs/b351-b400.md#b378--a-volume-that-was-closed-to-us-is-polled-forever) | A volume that was closed to us is polled forever |
| [B377](bugs/b351-b400.md#b377--an-invitee-who-joins-proton-stays-invited-as-external) | An invitee who joins Proton stays invited as external |
| [B374](bugs/b351-b400.md#b374--an-album-still-shows-a-photo-just-taken-out-of-it) | An album still shows a photo just taken out of it |
| [B435](bugs/b401-b450.md#b435--an-open-album-does-not-show-what-changed-on-another-device) | An open album does not show what changed on another device |
| [B373](bugs/b351-b400.md#b373--history-opens-with-its-first-heading-out-of-sight) | History opens with its first heading out of sight |
| [B372](bugs/b351-b400.md#b372--file-thumbnails-stay-away-after-a-folder-is-read-again) | File thumbnails stay away after a folder is read again |
| [B371](bugs/b351-b400.md#b371--markers-of-single-photos-on-the-places-map-stay-empty) | Markers of single photos on the Places map stay empty |
| [B436](bugs/b401-b450.md#b436--a-synced-folder-deletes-what-it-just-uploaded-when-the-event-feed-starts-over) | A synced folder deletes what it just uploaded when the event feed starts over |
| [B370](bugs/b351-b400.md#b370--places-reads-the-whole-library-again-after-every-change) | Places reads the whole library again after every change |
| [B369](bugs/b351-b400.md#b369--most-photos-with-a-location-are-missing-from-places) | Most photos with a location are missing from Places |
| [B368](bugs/b351-b400.md#b368--a-new-file-can-stay-empty-when-the-database-is-busy-for-a-moment) | A new file can stay empty when the database is busy for a moment |
| [B367](bugs/b351-b400.md#b367--a-new-file-whose-size-was-not-read-back-shows-a-wrong-size-and-cannot-be-opened-offline) | A new file whose size was not read back shows a wrong size and cannot be opened offline |
| [B366](bugs/b351-b400.md#b366--a-folder-read-as-an-event-drops-its-listing-keeps-the-old-one) | A folder read as an event drops its listing keeps the old one |
| [B365](bugs/b351-b400.md#b365--a-file-renamed-as-its-create-lands-can-keep-its-old-media-type) | A file renamed as its create lands can keep its old media type |
| [B364](bugs/b351-b400.md#b364--a-file-renamed-as-its-create-is-adopted-can-still-get-its-old-name-back) | A file renamed as its create is adopted can still get its old name back |
| [B363](bugs/b351-b400.md#b363--a-rename-made-while-its-folder-is-listed-comes-undone) | A rename made while its folder is listed comes undone |
| [B362](bugs/b351-b400.md#b362--a-change-made-before-the-event-feed-was-first-read-is-never-seen) | A change made before the event feed was first read is never seen |
| [B361](bugs/b351-b400.md#b361--a-stop-while-remote-changes-are-applied-can-lose-one-of-them) | A stop while remote changes are applied can lose one of them |
| [B360](bugs/b351-b400.md#b360--a-file-cannot-be-kept-offline-while-its-upload-waits) | A file cannot be kept offline while its upload waits |
| [B359](bugs/b351-b400.md#b359--a-change-made-while-a-folder-is-listed-is-missed) | A change made while a folder is listed is missed |
| [B358](bugs/b351-b400.md#b358--a-file-renamed-onto-one-that-was-just-renamed-itself-gets-a-conflict-name) | A file renamed onto one that was just renamed itself gets a conflict name |
| [B356](bugs/b351-b400.md#b356--a-request-for-a-new-file-fails-as-its-create-lands) | A request for a new file fails as its create lands |
| [B355](bugs/b351-b400.md#b355--a-new-file-deleted-as-its-create-lands-comes-back) | A new file deleted as its create lands comes back |
| [B354](bugs/b351-b400.md#b354--a-mirror-pass-takes-its-own-upload-for-another-computers-edit) | A mirror pass takes its own upload for another computer's edit |
| [B353](bugs/b351-b400.md#b353--a-renamed-file-keeps-the-media-type-of-its-old-name-on-drive) | A renamed file keeps the media type of its old name on Drive |
| [B352](bugs/b351-b400.md#b352--an-edit-saved-on-another-device-just-before-an-upload-is-replaced-by-it) | An edit saved on another device just before an upload is replaced by it |
| [B351](bugs/b351-b400.md#b351--an-open-file-reads-as-damaged-when-it-is-replaced-just-as-its-create-lands) | An open file reads as damaged when it is replaced just as its create lands |
| [B350](bugs/b301-b350.md#b350--a-folder-can-read-as-empty-for-a-moment-and-a-rename-can-replace-it-with-its-files) | A folder can read as empty for a moment, and a rename can replace it with its files |
| [B349](bugs/b301-b350.md#b349--a-deleted-file-stays-on-drive-when-the-request-to-trash-it-is-lost) | A deleted file stays on Drive when the request to trash it is lost |
| [B348](bugs/b301-b350.md#b348--gnome-keyring-crashed-and-asked-for-the-password-again-while-many-pdfs-commands-ran) | gnome-keyring crashed and asked for the password again while many pdfs commands ran |
| [B347](bugs/b301-b350.md#b347--a-large-photos-library-kept-the-daemon-at-full-cpu-on-a-slow-machine) | A large photos library kept the daemon at full CPU on a slow machine |
| [B346](bugs/b301-b350.md#b346--an-edit-of-a-proton-docs-document-in-a-mirror-folder-is-refused-on-every-pass) | An edit of a Proton Docs document in a mirror folder is refused on every pass |
| [B345](bugs/b301-b350.md#b345--a-create-gives-up-on-a-queued-rename-that-is-only-slow-and-lands-as-a-conflict-copy) | A create gives up on a queued rename that is only slow, and lands as a conflict copy |
| [B344](bugs/b301-b350.md#b344--a-daemon-started-while-gnome-keyring-restarted-could-wait-forever) | A daemon started while gnome-keyring restarted could wait forever |
| [B343](bugs/b301-b350.md#b343--a-file-deleted-as-its-upload-lands-can-be-listed-again) | A file deleted as its upload lands can be listed again |
| [B342](bugs/b301-b350.md#b342--a-file-renamed-while-its-create-is-sent-takes-its-old-name-back-when-it-lands) | A file renamed while its create is sent takes its old name back when it lands |
| [B341](bugs/b301-b350.md#b341--a-locked-keyring-left-the-daemon-waiting-forever-to-start-or-to-exit) | A locked keyring left the daemon waiting forever to start or to exit |
| [B340](bugs/b301-b350.md#b340--an-upload-read-back-while-drive-still-shows-the-revision-before-keeps-the-old-size) | An upload read back while Drive still shows the revision before keeps the old size |
| [B339](bugs/b301-b350.md#b339--a-file-moved-out-of-a-folder-as-the-folder-is-listed-comes-back-to-it) | A file moved out of a folder as the folder is listed comes back to it |
| [B338](bugs/b301-b350.md#b338--a-change-written-to-the-database-after-a-newer-one-can-undo-it) | A change written to the database after a newer one can undo it |
| [B337](bugs/b301-b350.md#b337--a-file-renamed-as-its-upload-lands-can-get-its-old-name-back) | A file renamed as its upload lands can get its old name back |
| [B336](bugs/b301-b350.md#b336--a-restart-during-a-sync-pass-showed-the-folder-as-a-sync-error) | A restart during a sync pass showed the folder as a sync error |
| [B335](bugs/b301-b350.md#b335--a-refresh-and-a-restore-left-the-kernel-showing-the-old-file-for-up-to-30-s) | A refresh and a restore left the kernel showing the old file for up to 30 s |
| [B334](bugs/b301-b350.md#b334--a-refresh-right-after-an-upload-can-show-the-file-at-its-old-size) | A refresh right after an upload can show the file at its old size |
| [B333](bugs/b301-b350.md#b333--a-create-retried-before-drive-lists-its-node-lands-twice-or-as-a-conflict-copy) | A create retried before Drive lists its node lands twice, or as a conflict copy |
| [B332](bugs/b301-b350.md#b332--a-new-file-under-a-name-a-lost-create-was-sent-as-lands-as-a-conflict-copy) | A new file under a name a lost create was sent as lands as a conflict copy |
| [B331](bugs/b301-b350.md#b331--a-deleted-files-trash-took-a-new-files-node-on-its-way-to-drive-for-its-own) | A deleted file's trash took a new file's node on its way to Drive for its own |
| [B262](bugs/b251-b300.md#b262--watching-a-large-synced-folder-holds-up-the-sync-engine-and-a-failed-watch-is-never-retried) | Watching a large synced folder holds up the sync engine, and a failed watch is never retried |
| [B270](bugs/b251-b300.md#b270--one-file-left-in-a-mirror-folder-clears-the-wipe-guard-for-all-the-others) | One file left in a mirror folder clears the wipe guard for all the others |
| [B269](bugs/b251-b300.md#b269--a-restore-that-skipped-every-folder-reports-success) | A restore that skipped every folder reports success |
| [B134](bugs/b101-b150.md#b134--a-file-deleted-online-while-the-drain-checks-its-write-is-kept-as-a-conflict-copy) | A file deleted online while the drain checks its write is kept as a conflict copy |
| [B275](bugs/b251-b300.md#b275--on-a-slow-link-a-files-last-write-can-land-only-in-a-conflict-copy) | On a slow link, a file's last write can land only in a conflict copy |
| [B330](bugs/b301-b350.md#b330--a-new-folder-whose-create-lands-while-its-parent-is-listed-loses-what-is-made-in-it) | A new folder whose create lands while its parent is listed loses what is made in it |
| [B329](bugs/b301-b350.md#b329--a-file-moved-into-a-folder-not-yet-on-drive-can-lose-its-new-name-to-a-listing) | A file moved into a folder not yet on Drive can lose its new name to a listing |
| [B314](bugs/b301-b350.md#b314--a-proton-docs-document-fails-every-read-with-eio) | A Proton Docs document fails every read with `EIO` |
| [B268](bugs/b251-b300.md#b268--pdfs-diagnose-says-no-problems-found-while-sync-is-stuck) | `pdfs diagnose` says "No problems found" while sync is stuck |
| [B326](bugs/b301-b350.md#b326--a-name-a-rename-on-the-wire-landed-under-read-as-free-while-the-next-rename-waited) | A name a rename on the wire landed under read as free while the next rename waited |
| [B322](bugs/b301-b350.md#b322--a-write-queued-over-an-upload-that-was-not-read-back-forked-after-a-restart) | A write queued over an upload that was not read back forked after a restart |
| [B324](bugs/b301-b350.md#b324--a-new-file-deleted-while-open-came-back-under-its-name) | A new file deleted while open came back under its name |
| [B325](bugs/b301-b350.md#b325--a-create-renamed-after-it-was-sent-left-a-name-free-that-its-trash-still-looked-under) | A create renamed after it was sent left a name free that its trash still looked under |
| [B323](bugs/b301-b350.md#b323--a-file-deleted-while-its-create-was-on-the-wire-stayed-on-drive-when-the-first-trash-failed) | A file deleted while its create was on the wire stayed on Drive when the first trash failed |
| [B321](bugs/b301-b350.md#b321--a-mirror-folder-waited-two-minutes-after-a-reconnect-for-a-change-made-on-drive) | A mirror folder waited two minutes after a reconnect for a change made on Drive |
| [B319](bugs/b301-b350.md#b319--a-partial-write-over-a-create-whose-read-back-failed-was-a-conflict-copy-of-it) | A partial write over a create whose read-back failed was a conflict copy of it |
| [B318](bugs/b301-b350.md#b318--a-file-made-under-the-name-a-deleted-file-still-had-on-drive-got-a-conflict-name) | A file made under the name a deleted file still had on Drive got a conflict name |
| [B317](bugs/b301-b350.md#b317--a-write-while-the-last-upload-was-read-back-landed-as-a-conflict-copy-of-itself) | A write while the last upload was read back landed as a conflict copy of itself |
| [B315](bugs/b301-b350.md#b315--a-file-deleted-while-its-unanswered-create-was-still-unlisted-stayed-on-drive) | A file deleted while its unanswered create was still unlisted stayed on Drive |
| [B316](bugs/b301-b350.md#b316--a-simulation-killed-mid-request-leaves-a-stuck-process-that-stops-the-machine-suspending) | A simulation killed mid-request leaves a stuck process that stops the machine suspending |
| [B267](bugs/b251-b300.md#b267--a-key-failure-at-a-start-from-a-warm-cache-shows-as-offline-for-good) | A key failure at a start from a warm cache shows as offline for good |
| [B310](bugs/b301-b350.md#b310--a-write-soon-after-a-create-landed-was-kept-as-a-conflict-copy-of-it) | A write soon after a create landed was kept as a conflict copy of it |
| [B273](bugs/b251-b300.md#b273--a-restore-proposes-another-computers-paths-when-the-two-share-a-hostname) | A restore proposes another computer's paths when the two share a hostname |
| [B470](bugs/b451-b500.md#b470--files-that-could-not-be-kept-offline-are-not-mentioned-when-others-could) | Files that could not be kept offline are not mentioned when others could |
| [B199](bugs/b151-b200.md#b199--a-stopped-share-stays-on-the-shared-by-me-page-for-minutes) | A stopped share stays on the Shared by me page for minutes |
| [B313](bugs/b301-b350.md#b313--a-change-on-drive-whose-apply-failed-was-skipped-when-it-came-back) | A change on Drive whose apply failed was skipped when it came back |
| [B312](bugs/b301-b350.md#b312--every-rescan-of-the-home-folder-rewrites-the-whole-local-index) | Every rescan of the home folder rewrites the whole local index |
| [B311](bugs/b301-b350.md#b311--suspend-fails-over-and-over-while-a-read-waits-on-the-network) | Suspend fails over and over while a read waits on the network |
| [B306](bugs/b301-b350.md#b306--a-change-made-as-its-nodes-create-lands-is-refused-with-permission-denied) | A change made as its node's create lands is refused with "Permission denied" |
| [B305](bugs/b301-b350.md#b305--a-mirrored-file-whose-upload-went-unanswered-gets-a-conflict-copy-of-its-own-edit) | A mirrored file whose upload went unanswered gets a conflict copy of its own edit |
| [B304](bugs/b301-b350.md#b304--a-write-released-while-its-files-create-lands-is-kept-as-a-conflict-copy) | A write released while its file's create lands is kept as a conflict copy |
| [B303](bugs/b301-b350.md#b303--a-file-made-where-a-withdrawn-create-was-listed-refuses-every-write) | A file made where a withdrawn create was listed refuses every write |
| [B302](bugs/b301-b350.md#b302--a-stop-during-a-replacing-rename-leaves-the-replaced-file-in-the-trash) | A stop during a replacing rename leaves the replaced file in the trash |
| [B301](bugs/b301-b350.md#b301--two-overlapping-fsyncs-can-leave-the-older-ones-record-on-disk) | Two overlapping fsyncs can leave the older one's record on disk |
| [B300](bugs/b251-b300.md#b300--a-read-during-a-release-can-be-served-the-revision-the-write-replaced) | A read during a release can be served the revision the write replaced |
| [B299](bugs/b251-b300.md#b299--a-synced-folder-in-the-trash-blocks-attaching-any-other-folder) | A synced folder in the trash blocks attaching any other folder |
| [B298](bugs/b251-b300.md#b298--a-synced-folder-edit-whose-upload-lost-its-answer-is-kept-as-a-conflict-copy-of-itself) | A synced-folder edit whose upload lost its answer is kept as a conflict copy of itself |
| [B297](bugs/b251-b300.md#b297--the-simulations-fail-and-hang-when-run-in-parallel-and-nothing-stops-that) | The simulations fail and hang when run in parallel, and nothing stops that |
| [B296](bugs/b251-b300.md#b296--a-busy-database-stalls-reads-and-piles-up-diagnostics-threads) | A busy database stalls reads, and piles up diagnostics threads |
| [B294](bugs/b251-b300.md#b294--a-mirror-folder-too-large-to-finish-in-one-run-never-syncs-and-holds-back-the-others) | A mirror folder too large to finish in one run never syncs, and holds back the others |
| [B71](bugs/b051-b100.md#b71--conflict-sweep-is-not-production-ready-auto-trash-loop-crit-13) | Conflict sweep is not production-ready (auto-trash loop, CRIT-13) |
| [B67](bugs/b051-b100.md#b67--fresh-state-restore-can-silently-select-a-new-device-high-22) | Fresh-state restore can silently select a new device (HIGH-22) |
| [B66](bugs/b051-b100.md#b66--local-only-pending-data-is-not-protected-at-shutdown-high-21) | Local-only pending data is not protected at shutdown (HIGH-21) |
| [B65](bugs/b051-b100.md#b65--release-artifacts-lack-supply-chain-verification-med-11) | Release artifacts lack supply-chain verification (MED-11) |
| [B291](bugs/b251-b300.md#b291--on-fedora-45s-oo7-every-saved-sign-in-is-lost-at-the-next-reboot) | On Fedora 45's oo7, every saved sign-in is lost at the next reboot |
| [B289](bugs/b251-b300.md#b289--the-takeout-import-mixes-in-other-services-and-drops-location-and-live-photos) | The Takeout import mixes in other services and drops location and live photos |
| [B445](bugs/b401-b450.md#b445--the-takeout-import-says-it-is-complete-when-a-favorite-or-album-photo-is-refused) | The Takeout import says it is complete when a favorite or album photo is refused |
| [B288](bugs/b251-b300.md#b288--an-interrupted-takeout-import-reads-as-finished-and-one-error-ends-it) | An interrupted Takeout import reads as finished, and one error ends it |
| [B287](bugs/b251-b300.md#b287--a-photo-draft-left-by-an-interrupted-upload-blocks-that-name) | A photo draft left by an interrupted upload blocks that name |
| [B286](bugs/b251-b300.md#b286--resuming-a-takeout-import-fails-on-a-draft-with-no-content-hash) | Resuming a Takeout import fails on a draft with no content hash |
| [B285](bugs/b251-b300.md#b285--a-restarted-secret-service-leaves-the-process-on-a-dead-session) | A restarted Secret Service leaves the process on a dead session |
| [B451](bugs/b451-b500.md#b451--a-folder-with-an-ampersand-in-its-path-is-not-shown-in-the-settings) | A folder with an ampersand in its path is not shown in the settings |
| [B284](bugs/b251-b300.md#b284--a-keyring-entry-reported-missing-discards-refreshed-session-tokens) | A keyring entry reported missing discards refreshed session tokens |
| [B283](bugs/b251-b300.md#b283--videos-have-no-thumbnail-outside-photos-and-a-ts-recording-looks-like-source-code) | Videos have no thumbnail outside Photos, and a `.ts` recording looks like source code |
| [B282](bugs/b251-b300.md#b282--a-file-kept-offline-is-downloaded-again-after-a-change-made-elsewhere) | A file kept offline is downloaded again after a change made elsewhere |
| [B281](bugs/b251-b300.md#b281--a-file-in-a-synced-folder-cannot-be-kept-offline) | A file in a synced folder cannot be kept offline |
| [B450](bugs/b401-b450.md#b450--one-failed-connection-ends-a-video-that-is-playing) | One failed connection ends a video that is playing |
| [B280](bugs/b251-b300.md#b280--uploading-a-batch-of-large-photos-swaps-the-machine-until-the-daemon-is-killed) | Uploading a batch of large photos swaps the machine until the daemon is killed |
| [B279](bugs/b251-b300.md#b279--after-a-watchdog-kill-the-mount-never-comes-back) | After a watchdog kill the mount never comes back |
| [B454](bugs/b451-b500.md#b454--with-grouping-off-a-folder-opened-in-the-trash-shows-the-whole-trash) | With grouping off, a folder opened in the trash shows the whole trash |
| [B278](bugs/b251-b300.md#b278--sync-list-and-devices-list-show-the-last-sync-as-epoch-seconds) | `sync list` and `devices list` show the last sync as epoch seconds |
| [B277](bugs/b251-b300.md#b277--my-files-mounted-over-a-folder-with-files-in-it-and-hid-them) | My files mounted over a folder with files in it, and hid them |
| [B274](bugs/b251-b300.md#b274--opening-a-file-for-writing-fails-with-eio-while-its-queued-revision-lands) | Opening a file for writing fails with EIO while its queued revision lands |
| [B272](bugs/b251-b300.md#b272--after-a-folder-is-removed-and-added-again-its-file-events-go-to-the-old-id) | After a folder is removed and added again, its file events go to the old id |
| [B455](bugs/b451-b500.md#b455--a-list-drive-refused-reads-as-an-empty-one) | A list Drive refused reads as an empty one |
| [B271](bugs/b251-b300.md#b271--one-failed-listing-makes-a-large-first-sync-start-over-from-nothing) | One failed listing makes a large first sync start over from nothing |
| [B266](bugs/b251-b300.md#b266--pin-unpin-search-and-node-loads-report-a-database-error-as-offline) | Pin, unpin, search and node loads report a database error as "offline" |
| [B265](bugs/b251-b300.md#b265--address-keys-whose-token-is-for-an-inactive-account-key-never-open) | Address keys whose token is for an inactive account key never open |
| [B264](bugs/b251-b300.md#b264--a-mount-that-fails-after-starting-its-workers-leaves-them-running) | A mount that fails after starting its workers leaves them running |
| [B456](bugs/b451-b500.md#b456--photos-that-stay-in-an-album-show-up-in-the-one-opened-next) | Photos that stay in an album show up in the one opened next |
| [B261](bugs/b251-b300.md#b261--a-folder-that-has-never-synced-reads-up-to-date) | A folder that has never synced reads "up to date" |
| [B260](bugs/b251-b300.md#b260--the-poll-pushes-a-new-folders-first-sync-behind-every-other-folder) | The poll pushes a new folder's first sync behind every other folder |
| [B257](bugs/b251-b300.md#b257--deleting-a-new-file-while-it-is-open-can-drop-the-bytes-its-handle-reads) | Deleting a new file while it is open can drop the bytes its handle reads |
| [B254](bugs/b251-b300.md#b254--an-edit-in-the-same-second-as-a-new-upload-never-arrives) | An edit in the same second as a new upload never arrives |
| [B457](bugs/b451-b500.md#b457--show-older-works-once-on-a-busy-day-and-no-filter-shows-copies) | Show Older works once on a busy day, and no filter shows copies |
| [B253](bugs/b251-b300.md#b253--the-app-shows-the-sign-in-page-when-the-keyring-is-locked) | The app shows the sign-in page when the keyring is locked |
| [B252](bugs/b251-b300.md#b252--computers-sharing-a-device-overwrite-each-others-profile) | Computers sharing a device overwrite each other's profile |
| [B251](bugs/b251-b300.md#b251--two-computers-can-make-the-same-conflict-copy-name) | Two computers can make the same conflict copy name |
| [B458](bugs/b451-b500.md#b458--the-sync-page-does-not-show-the-queued-changes-when-it-opens) | The Sync page does not show the queued changes when it opens |
| [B250](bugs/b201-b250.md#b250--a-revision-made-during-a-mirror-download-never-arrives) | A revision made during a mirror download never arrives |
| [B249](bugs/b201-b250.md#b249--a-mirror-edit-replaces-a-revision-another-computer-made-since) | A mirror edit replaces a revision another computer made since |
| [B248](bugs/b201-b250.md#b248--a-joining-mirror-takes-a-same-size-file-for-the-same-file) | A joining mirror takes a same-size file for the same file |
| [B247](bugs/b201-b250.md#b247--tray-status-lines-are-not-translated) | Tray status lines are not translated |
| [B246](bugs/b201-b250.md#b246--signing-in-with-a-locked-keyring-freezes-the-app-window) | Signing in with a locked keyring freezes the app window |
| [B245](bugs/b201-b250.md#b245--any-child-of-the-daemon-can-answer-the-watchdog-for-it) | Any child of the daemon can answer the watchdog for it |
| [B459](bugs/b451-b500.md#b459--start-on-login-shows-as-on-when-the-system-refused-it) | Start on login shows as on when the system refused it |
| [B244](bugs/b201-b250.md#b244--photos-without-a-sidecar-or-a-dated-name-are-filed-under-the-upload-day) | Photos without a sidecar or a dated name are filed under the upload day |
| [B243](bugs/b201-b250.md#b243--a-hung-mount-freezes-the-app-when-a-file-is-opened) | A hung mount freezes the app when a file is opened |
| [B242](bugs/b201-b250.md#b242--opening-a-large-photo-freezes-the-app) | Opening a large photo freezes the app |
| [B241](bugs/b201-b250.md#b241--every-closed-photo-viewer-stays-in-memory-with-its-photo) | Every closed photo viewer stays in memory with its photo |
| [B240](bugs/b201-b250.md#b240--pdfs-mount-can-be-core-dumped-with-the-keys-in-memory) | pdfs mount can be core-dumped with the keys in memory |
| [B239](bugs/b201-b250.md#b239----wait-reports-success-for-imports-and-re-dates-that-failed) | --wait reports success for imports and re-dates that failed |
| [B460](bugs/b451-b500.md#b460--shared-by-me-says-nothing-is-shared-when-it-could-not-be-read) | "Shared by me" says nothing is shared when it could not be read |
| [B238](bugs/b201-b250.md#b238--draining-a-large-offline-batch-is-quadratic-in-its-size) | Draining a large offline batch is quadratic in its size |
| [B237](bugs/b201-b250.md#b237--every-reconnect-resends-refused-uploads-all-in-the-same-second) | Every reconnect resends refused uploads, all in the same second |
| [B236](bugs/b201-b250.md#b236--imported-re-dated-and-app-uploaded-photos-have-no-thumbnail) | Imported, re-dated and app-uploaded photos have no thumbnail |
| [B461](bugs/b451-b500.md#b461--removing-duplicates-can-trash-the-favorite-and-keep-the-plain-copy) | Removing duplicates can trash the favorite and keep the plain copy |
| [B235](bugs/b201-b250.md#b235--scanning-a-large-takeout-folder-takes-half-a-minute) | Scanning a large Takeout folder takes half a minute |
| [B234](bugs/b201-b250.md#b234--any-folder-can-become-a-sync-root-the-home-folder-included) | Any folder can become a sync root, the home folder included |
| [B463](bugs/b451-b500.md#b463--the-slideshow-cuts-every-video-after-five-seconds) | The slideshow cuts every video after five seconds |
| [B233](bugs/b201-b250.md#b233--signing-out-leaves-the-session-valid-on-proton) | Signing out leaves the session valid on Proton |
| [B232](bugs/b201-b250.md#b232--names-with--or--show-as-empty-rows-or-are-drawn-as-markup) | Names with & or < show as empty rows or are drawn as markup |
| [B231](bugs/b201-b250.md#b231--a-large-upload-under-a-low-upload-limit-never-finishes) | A large upload under a low upload limit never finishes |
| [B230](bugs/b201-b250.md#b230--a-create-queued-offline-adopts-another-devices-file-of-the-same-name) | A create queued offline adopts another device's file of the same name |
| [B464](bugs/b451-b500.md#b464--a-photo-without-a-position-is-shown-at-nan-nan) | A photo without a position is shown at NaN, NaN |
| [B229](bugs/b201-b250.md#b229--a-queued-write-can-be-lost-to-a-power-cut-after-close-returned) | A queued write can be lost to a power cut after close returned |
| [B228](bugs/b201-b250.md#b228--a-gap-filled-write-whose-upload-answer-was-lost-becomes-a-conflict-copy-of-itself) | A gap-filled write whose upload answer was lost becomes a conflict copy of itself |
| [B227](bugs/b201-b250.md#b227--reading-a-file-open-for-writing-downloads-on-the-dispatch-loop) | Reading a file open for writing downloads on the dispatch loop |
| [B465](bugs/b451-b500.md#b465--next-jumps-to-the-newest-photos-after-looking-at-a-raw) | Next jumps to the newest photos after looking at a RAW |
| [B226](bugs/b201-b250.md#b226--thumbnails-of-portrait-phone-photos-lie-on-their-side) | Thumbnails of portrait phone photos lie on their side |
| [B225](bugs/b201-b250.md#b225--a-takeout-photo-without-a-sidecar-takes-a-siblings-name-and-date) | A Takeout photo without a sidecar takes a sibling's name and date |
| [B224](bugs/b201-b250.md#b224--fallocate-zero-ranges-are-undone-and-collapse-ranges-corrupt-the-file) | `fallocate` zero ranges are undone and collapse ranges corrupt the file |
| [B223](bugs/b201-b250.md#b223--a-damaged-config-file-is-replaced-with-defaults-on-the-next-settings-change) | A damaged config file is replaced with defaults on the next settings change |
| [B222](bugs/b201-b250.md#b222--a-full-disk-at-close-is-reported-to-nobody-and-fsync-on-a-read-only-file-fails) | A full disk at close is reported to nobody, and `fsync` on a read-only file fails |
| [B221](bugs/b201-b250.md#b221--a-cold-listing-holds-the-global-lock-across-a-database-transaction) | A cold listing holds the global lock across a database transaction |
| [B220](bugs/b201-b250.md#b220--thumbnails-on-a-stalled-link-hold-up-every-other-request) | Thumbnails on a stalled link hold up every other request |
| [B219](bugs/b201-b250.md#b219--listing-a-shared-folder-freezes-the-whole-mount-on-a-slow-link) | Listing a shared folder freezes the whole mount on a slow link |
| [B218](bugs/b201-b250.md#b218--pdfs-diagnose-freezes-the-mount-while-it-checks-the-database) | `pdfs diagnose` freezes the mount while it checks the database |
| [B217](bugs/b201-b250.md#b217--the-search-indexes-grow-to-many-times-their-size-and-slow-search-down) | The search indexes grow to many times their size and slow search down |
| [B216](bugs/b201-b250.md#b216--a-damaged-database-is-rebuilt-without-the-writes-still-queued-in-it) | A damaged database is rebuilt without the writes still queued in it |
| [B215](bugs/b201-b250.md#b215--a-remote-name-holding--or--becomes-a-path-outside-the-sync-folder) | A remote name holding `/` or `..` becomes a path outside the sync folder |
| [B214](bugs/b201-b250.md#b214--deleting-a-mirror-folder-here-trashes-another-devices-new-files-in-it) | Deleting a mirror folder here trashes another device's new files in it |
| [B466](bugs/b451-b500.md#b466--a-drive-gallery-jumps-to-its-top-each-time-more-photos-load) | A Drive gallery jumps to its top each time more photos load |
| [B213](bugs/b201-b250.md#b213--a-file-edited-during-a-mirror-pass-is-deleted-because-drive-deleted-it-earlier) | A file edited during a mirror pass is deleted because Drive deleted it earlier |
| [B212](bugs/b201-b250.md#b212--a-node-on-drive-that-cannot-be-decrypted-is-deleted-from-the-mirror) | A node on Drive that cannot be decrypted is deleted from the mirror |
| [B211](bugs/b201-b250.md#b211--a-folder-deleted-on-drive-takes-unsynced-local-files-with-it) | A folder deleted on Drive takes unsynced local files with it |
| [B210](bugs/b201-b250.md#b210--after-a-password-reset-the-mount-retries-missing-key-forever) | After a password reset, the mount retries "missing key" forever |
| [B467](bugs/b451-b500.md#b467--a-copy-of-a-photo-that-fails-leaves-half-a-photo) | A copy of a photo that fails leaves half a photo |
| [B209](bugs/b201-b250.md#b209--a-blocked-sign-in-says-the-app-version-is-no-longer-supported) | A blocked sign-in says the app version is no longer supported |
| [B208](bugs/b201-b250.md#b208--a-file-landing-while-its-folder-is-pinned-is-kept-but-not-available-offline) | A file landing while its folder is pinned is kept but not available offline |
| [B207](bugs/b201-b250.md#b207--a-move-between-locations-goes-ahead-under-a-file-opened-just-after-its-create-landed) | A move between locations goes ahead under a file opened just after its create landed |
| [B206](bugs/b201-b250.md#b206--an-upgrade-leaves-the-old-daemon-running-and-nothing-says-so) | An upgrade leaves the old daemon running, and nothing says so |
| [B468](bugs/b451-b500.md#b468--the-photo-timeline-loses-its-place-when-the-library-changes) | The photo timeline loses its place when the library changes |
| [B205](bugs/b201-b250.md#b205--a-photo-upload-the-sdk-refuses-says-youre-offline) | A photo upload the SDK refuses says "You're offline" |
| [B204](bugs/b201-b250.md#b204--a-write-over-a-partial-edit-whose-base-was-never-read-fails-with-eio) | A write over a partial edit whose base was never read fails with `EIO` |
| [B203](bugs/b201-b250.md#b203--pdfs-unlock-leaves-a-running-daemon-a-spent-refresh-token) | `pdfs unlock` leaves a running daemon a spent refresh token |
| [B202](bugs/b201-b250.md#b202--a-refused-session-shows-as-offline-forever-and-nothing-says-to-sign-in-again) | A refused session shows as offline forever, and nothing says to sign in again |
| [B469](bugs/b451-b500.md#b469--the-search-hits-give-way-to-the-folder-while-the-query-stays) | The search hits give way to the folder while the query stays |
| [B201](bugs/b201-b250.md#b201--after-signing-in-again-the-old-daemon-puts-its-spent-tokens-back) | After signing in again, the old daemon puts its spent tokens back |
| [B200](bugs/b151-b200.md#b200--offline-with-changes-queued-the-daemon-keeps-several-cores-busy) | Offline with changes queued, the daemon keeps several cores busy |
| [B198](bugs/b151-b200.md#b198--switching-to-online-only-deletes-local-files-that-never-reached-drive) | Switching to online-only deletes local files that never reached Drive |
| [B471](bugs/b451-b500.md#b471--a-new-sort-order-does-nothing-to-search-hits) | A new sort order does nothing to search hits |
| [B197](bugs/b151-b200.md#b197--switching-to-online-only-trashes-synced-files-that-became-ignored) | Switching to online-only trashes synced files that became ignored |
| [B196](bugs/b151-b200.md#b196--one-unreadable-folder-stops-the-whole-synced-folder-from-syncing) | One unreadable folder stops the whole synced folder from syncing |
| [B195](bugs/b151-b200.md#b195--the-app-crashes-when-proton-asks-for-a-captcha-on-secureblue) | The app crashes when Proton asks for a CAPTCHA on secureblue |
| [B472](bugs/b451-b500.md#b472--a-search-hit-in-a-folder-kept-offline-offers-to-be-made-online-only) | A search hit in a folder kept offline offers to be made online only |
| [B193](bugs/b151-b200.md#b193--deleting-a-file-whose-create-failed-can-trash-a-file-of-the-users-on-drive) | Deleting a file whose create failed can trash a file of the user's on Drive |
| [B191](bugs/b151-b200.md#b191--a-file-deleted-after-its-create-failed-and-was-written-again-can-stay-on-drive) | A file deleted after its create failed and was written again can stay on Drive |
| [B190](bugs/b151-b200.md#b190--a-file-saved-just-before-the-daemon-stops-can-keep-its-old-content-on-drive) | A file saved just before the daemon stops can keep its old content on Drive |
| [B474](bugs/b451-b500.md#b474--a-role-change-that-drive-refuses-stays-on-screen-as-if-it-was-made) | A role change that Drive refuses stays on screen as if it was made |
| [B189](bugs/b151-b200.md#b189--a-change-that-failed-on-a-short-outage-waits-out-its-retry-long-after-the-link-is-back) | A change that failed on a short outage waits out its retry long after the link is back |
| [B188](bugs/b151-b200.md#b188--a-restart-can-leave-a-queued-write-retrying-forever-on-a-file-deleted-while-open) | A restart can leave a queued write retrying forever on a file deleted while open |
| [B475](bugs/b451-b500.md#b475--closed-share-and-versions-dialogs-stay-in-memory) | Closed Share and Versions dialogs stay in memory |
| [B187](bugs/b151-b200.md#b187--an-uploaded-file-can-leave-a-copy-of-itself-in-the-cache-until-the-next-start) | An uploaded file can leave a copy of itself in the cache until the next start |
| [B186](bugs/b151-b200.md#b186--a-file-deleted-offline-while-open-fails-a-partial-write-with-inputoutput-error) | A file deleted offline while open fails a partial write with "Input/output error" |
| [B185](bugs/b151-b200.md#b185--a-new-file-written-again-just-as-it-starts-uploading-waits-out-a-retry) | A new file written again just as it starts uploading waits out a retry |
| [B184](bugs/b151-b200.md#b184--a-file-renamed-after-its-create-lost-its-answer-stays-on-drive-under-its-old-name) | A file renamed after its create lost its answer stays on Drive under its old name |
| [B183](bugs/b151-b200.md#b183--a-file-deleted-after-a-restart-stays-on-drive-when-its-create-lost-its-answer) | A file deleted after a restart stays on Drive when its create lost its answer |
| [B182](bugs/b151-b200.md#b182--a-write-after-a-restart-over-a-create-never-read-back-lands-as-a-conflict-copy) | A write after a restart over a create never read back lands as a conflict copy |
| [B179](bugs/b151-b200.md#b179--a-file-read-just-as-its-create-lands-reads-empty) | A file read just as its create lands reads empty |
| [B178](bugs/b151-b200.md#b178--trashing-a-folder-while-sync-is-paused-keeps-a-create-in-it-as-a-trash) | Trashing a folder while sync is paused keeps a create in it as a trash |
| [B177](bugs/b151-b200.md#b177--a-folder-listed-just-as-its-create-lands-answers-inputoutput-error) | A folder listed just as its create lands answers "Input/output error" |
| [B176](bugs/b151-b200.md#b176--a-write-closed-just-as-its-files-create-lands-is-dropped) | A write closed just as its file's create lands is dropped |
| [B175](bugs/b151-b200.md#b175--a-file-replaced-by-a-rename-just-as-its-create-lands-stays-on-drive) | A file replaced by a rename just as its create lands stays on Drive |
| [B174](bugs/b151-b200.md#b174--a-file-renamed-just-as-its-create-lands-is-refused-with-permission-denied) | A file renamed just as its create lands is refused with "Permission denied" |
| [B173](bugs/b151-b200.md#b173--a-file-deleted-just-as-its-create-lands-stays-on-drive) | A file deleted just as its create lands stays on Drive |
| [B172](bugs/b151-b200.md#b172--a-file-renamed-while-its-upload-is-read-back-shows-its-old-name) | A file renamed while its upload is read back shows its old name |
| [B171](bugs/b151-b200.md#b171--a-file-deleted-while-its-upload-fails-stays-on-drive-for-the-uploads-backoff) | A file deleted while its upload fails stays on Drive for the upload's backoff |
| [B170](bugs/b151-b200.md#b170--a-write-opened-as-an-upload-lands-fails-the-next-write-with-eio) | A write opened as an upload lands fails the next write with `EIO` |
| [B165](bugs/b151-b200.md#b165--a-stop-waits-on-a-stuck-thread-until-systemd-kills-the-daemon) | A stop waits on a stuck thread until systemd kills the daemon |
| [B159](bugs/b151-b200.md#b159--a-write-right-after-a-restart-fails-with-resource-temporarily-unavailable) | A write right after a restart fails with "Resource temporarily unavailable" |
| [B158](bugs/b151-b200.md#b158--a-file-renamed-twice-in-a-row-ends-up-under-the-first-name-again) | A file renamed twice in a row ends up under the first name, again |
| [B157](bugs/b151-b200.md#b157--a-second-write-to-a-file-whose-upload-was-not-read-back-fails-with-eio) | A second write to a file whose upload was not read back fails with `EIO` |
| [B156](bugs/b151-b200.md#b156--a-file-written-again-after-its-create-lost-its-answer-lands-as-a-conflict-copy) | A file written again after its create lost its answer lands as a conflict copy |
| [B155](bugs/b151-b200.md#b155--a-write-whose-upload-lost-its-answer-lands-as-a-conflict-copy-of-itself) | A write whose upload lost its answer lands as a conflict copy of itself |
| [B154](bugs/b151-b200.md#b154--a-file-made-under-the-name-of-a-create-on-the-wire-lands-as-a-conflict-copy) | A file made under the name of a create on the wire lands as a conflict copy |
| [B153](bugs/b151-b200.md#b153--an-op-waiting-for-a-name-sat-out-its-backoff-after-the-name-was-free) | An op waiting for a name sat out its backoff after the name was free |
| [B152](bugs/b151-b200.md#b152--a-rename-made-as-its-create-landed-was-undone-in-the-tree) | A rename made as its create landed was undone in the tree |
| [B151](bugs/b151-b200.md#b151--a-file-deleted-after-its-create-lost-its-answer-stays-on-drive) | A file deleted after its create lost its answer stays on Drive |
| [B476](bugs/b451-b500.md#b476--a-large-file-is-reported-as-failed-while-it-still-downloads) | A large file is reported as failed while it still downloads |
| [B150](bugs/b101-b150.md#b150--a-conflict-copy-whose-folder-is-gone-retries-forever) | A conflict copy whose folder is gone retries forever |
| [B149](bugs/b101-b150.md#b149--pdfs-rename-or-pdfs-move-right-after-a-rename-through-the-mount-is-undone) | `pdfs rename` or `pdfs move` right after a rename through the mount is undone |
| [B148](bugs/b101-b150.md#b148--a-folder-pinned-before-it-has-reached-drive-loses-its-pin) | A folder pinned before it has reached Drive loses its pin |
| [B147](bugs/b101-b150.md#b147--a-new-file-made-under-a-name-just-renamed-away-can-share-the-first-files-node) | A new file made under a name just renamed away can share the first file's node |
| [B146](bugs/b101-b150.md#b146--a-file-renamed-just-as-its-upload-lands-can-go-back-to-its-old-name) | A file renamed just as its upload lands can go back to its old name |
| [B477](bugs/b451-b500.md#b477--drive-is-asked-about-a-file-that-is-not-uploaded-yet) | Drive is asked about a file that is not uploaded yet |
| [B145](bugs/b101-b150.md#b145--renaming-a-just-made-download-to-its-final-name-can-fail-with-device-or-resource-busy) | Renaming a just-made download to its final name can fail with "Device or resource busy" |
| [B144](bugs/b101-b150.md#b144--a-rename-can-land-under-a-conflict-name-although-its-target-was-freed) | A rename can land under a conflict name although its target was freed |
| [B143](bugs/b101-b150.md#b143--a-write-to-a-file-whose-create-landed-as-the-link-went-down-lands-as-a-conflict-copy) | A write to a file whose create landed as the link went down lands as a conflict copy |
| [B142](bugs/b101-b150.md#b142--renaming-a-new-file-as-its-upload-lands-can-fail-with-device-or-resource-busy) | Renaming a new file as its upload lands can fail with "Device or resource busy" |
| [B141](bugs/b101-b150.md#b141--a-file-renamed-twice-in-a-row-can-end-up-under-the-first-name) | A file renamed twice in a row can end up under the first name |
| [B140](bugs/b101-b150.md#b140--files-in-a-folder-that-lands-as-the-daemon-stops-are-gone-after-a-restart) | Files in a folder that lands as the daemon stops are gone after a restart |
| [B478](bugs/b451-b500.md#b478--saving-an-old-version-ignores-the-download-limit) | Saving an old version ignores the download limit |
| [B139](bugs/b101-b150.md#b139--a-file-closed-while-its-first-upload-lands-keeps-its-last-write-in-staging) | A file closed while its first upload lands keeps its last write in staging |
| [B138](bugs/b101-b150.md#b138--a-file-created-where-another-is-leaving-lands-as-a-conflict-copy) | A file created where another is leaving lands as a conflict copy |
| [B137](bugs/b101-b150.md#b137--a-queued-change-can-be-deleted-by-an-older-one-landing) | A queued change can be deleted by an older one landing |
| [B136](bugs/b101-b150.md#b136--a-file-renamed-while-its-first-upload-is-on-the-wire-goes-back-to-its-old-name) | A file renamed while its first upload is on the wire goes back to its old name |
| [B135](bugs/b101-b150.md#b135--a-file-just-moved-is-sometimes-not-found-by-its-new-path) | A file just moved is sometimes not found by its new path |
| [B131](bugs/b101-b150.md#b131--a-write-to-a-file-whose-create-could-not-be-read-back-lands-as-a-conflict-copy) | A write to a file whose create could not be read back lands as a conflict copy |
| [B124](bugs/b101-b150.md#b124--after-a-replacing-rename-fails-the-file-it-was-replacing-is-gone-from-the-mount) | After a replacing rename fails, the file it was replacing is gone from the mount |
| [B123](bugs/b101-b150.md#b123--a-second-write-open-on-a-file-just-written-fails-with-eio) | A second write open on a file just written fails with `EIO` |
| [B122](bugs/b101-b150.md#b122--a-rename-across-folders-fails-with-eio-when-the-source-folder-holds-the-new-name) | A rename across folders fails with `EIO` when the source folder holds the new name |
| [B120](bugs/b101-b150.md#b120--a-file-queued-in-a-folder-that-has-just-landed-is-put-off-by-five-seconds) | A file queued in a folder that has just landed is put off by five seconds |
| [B118](bugs/b101-b150.md#b118--creating-a-file-or-folder-through-the-mount-can-fail-with-enoent-although-it-was-made) | Creating a file or folder through the mount can fail with `ENOENT` although it was made |
| [B112](bugs/b101-b150.md#b112--folders-shared-by-the-same-person-disappear-from-shared-with-me) | Folders shared by the same person disappear from Shared with me |
| [B110](bugs/b101-b150.md#b110--a-read-that-settles-a-provisional-size-deadlocks-on-its-own-page-lock) | A read that settles a provisional size deadlocks on its own page lock |
| [B483](bugs/b451-b500.md#b483--half-a-street-map-tile-stays-in-the-cache-as-a-hole-in-the-map) | Half a street map tile stays in the cache as a hole in the map |
| [B109](bugs/b101-b150.md#b109--a-re-listing-shrinks-a-file-that-is-open-for-writing-and-sqlite-reads-it-as-malformed) | A re-listing shrinks a file that is open for writing, and SQLite reads it as malformed |
| [B108](bugs/b101-b150.md#b108--a-file-deleted-during-a-mirror-pass-puts-the-sync-folder-in-error) | A file deleted during a mirror pass puts the sync folder in `error` |
| [B107](bugs/b101-b150.md#b107--one-read-on-a-stalled-connection-hangs-the-reading-program-for-half-an-hour) | One read on a stalled connection hangs the reading program for half an hour |
| [B106](bugs/b101-b150.md#b106--saving-over-a-file-that-was-just-read-fails-with-already-exists) | Saving over a file that was just read fails with "already exists" |
| [B105](bugs/b101-b150.md#b105--a-file-deleted-while-its-upload-is-in-flight-comes-back-as-a-conflict-copy) | A file deleted while its upload is in flight comes back as a conflict copy |
| [B104](bugs/b101-b150.md#b104--reading-a-file-that-was-replaced-by-a-rename-fails-with-eio) | Reading a file that was replaced by a rename fails with `EIO` |
| [B484](bugs/b451-b500.md#b484--tiles-of-the-other-map-stay-after-switching-between-the-online-and-the-offline-map) | Tiles of the other map stay after switching between the online and the offline map |
| [B103](bugs/b101-b150.md#b103--one-stuck-trash-refresh-freezes-the-trash-listing-until-the-daemon-restarts) | One stuck trash refresh freezes the trash listing until the daemon restarts |
| [B99](bugs/b051-b100.md#b99--conflict-copies-in-synced-folders-are-logged-again-on-every-start-and-shown-as-resolved) | Conflict copies in synced folders are logged again on every start and shown as "Resolved" |
| [B485](bugs/b451-b500.md#b485--ctrlf-leaves-the-sign-in-page-while-signed-out) | Ctrl+F leaves the sign-in page while signed out |
| [B97](bugs/b051-b100.md#b97--photo-refreshes-stack-up-on-the-control-socket-and-shutdown-turns-the-resolve-pass-into-a-burst-of-undecryptable-photo-warnings) | Photo refreshes stack up on the control socket, and shutdown turns the resolve pass into a burst of "undecryptable photo" warnings |
| [B96](bugs/b051-b100.md#b96--staged-bytes-that-name-no-node-are-never-retired-and-are-re-announced-on-every-boot) | Staged bytes that name no node are never retired, and are re-announced on every boot |
| [B93](bugs/b051-b100.md#b93--a-photo-whose-node-would-not-resolve-lost-its-name-and-with-it-its-tab-and-its-group) | A photo whose node would not resolve lost its name, and with it its tab and its group |
| [B486](bugs/b451-b500.md#b486--similar-photos-are-never-shown-while-a-photo-has-no-thumbnail-on-drive) | Similar photos are never shown while a photo has no thumbnail on Drive |
| [B487](bugs/b451-b500.md#b487--a-file-removed-with-pdfs-rm-right-after-its-upload-is-listed-again) | A file removed with `pdfs rm` right after its upload is listed again |
| [B488](bugs/b451-b500.md#b488--a-file-deleted-here-and-restored-on-another-device-stays-missing) | A file deleted here and restored on another device stays missing |
| [B489](bugs/b451-b500.md#b489--a-file-moved-with-pdfs-move-into-a-folder-just-made-disappears-for-a-while) | A file moved with `pdfs move` into a folder just made disappears for a while |
| [B490](bugs/b451-b500.md#b490--the-favorites-and-not-in-an-album-filters-of-photos-do-nothing) | The favorites and "not in an album" filters of Photos do nothing |
| [B491](bugs/b451-b500.md#b491--the-photo-timeline-jumps-to-the-top-when-a-photo-is-selected) | The photo timeline jumps to the top when a photo is selected |
| [B492](bugs/b451-b500.md#b492--a-click-on-a-selected-photo-ends-the-app) | A click on a selected photo ends the app |
| [B92](bugs/b051-b100.md#b92--refreshing-the-gallery-reported-resource-temporarily-unavailable) | Refreshing the gallery reported "Resource temporarily unavailable" |
| [B90](bugs/b051-b100.md#b90--the-local-file-indexer-walks-into-foreign-fuse-mounts-and-a-dead-one-makes-the-daemon-unkillable) | The local-file indexer walks into foreign FUSE mounts, and a dead one makes the daemon unkillable |
| [B85](bugs/b051-b100.md#b85--the-read-path-assumes-4-mib-blocks-some-revisions-do-not-have-them) | The read path assumes 4 MiB blocks; some revisions do not have them |
| [B83](bugs/b051-b100.md#b83--an-access-deferred-op-retries-forever-and-is-reported-as-an-ordinary-queued-upload) | An access-deferred op retries forever and is reported as an ordinary queued upload |
| [B82](bugs/b051-b100.md#b82--a-parent_uid-cycle-hangs-the-daemon-on-any-short-search) | A `parent_uid` cycle hangs the daemon on any short search |
| [B81](bugs/b051-b100.md#b81--prompt-labels-every-drive-hit-my-files-including-device-folders) | Prompt labels every Drive hit "My files", including device folders |
| [B62](bugs/b051-b100.md#b62--debian-artifact-omits-required-service-and-autostart-units-high-19) | Debian artifact omits required service and autostart units (HIGH-19) |
| [B61](bugs/b051-b100.md#b61--rotated-single-use-credentials-can-be-lost-high-18) | Rotated single-use credentials can be lost (HIGH-18) |
| [B60](bugs/b051-b100.md#b60--config-writes-are-non-atomic-and-parse-errors-are-overwritten-high-17) | Config writes are non-atomic and parse errors are overwritten (HIGH-17) |
| [B59](bugs/b051-b100.md#b59--private-state-permission-enforcement-fails-open-high-16) | Private state permission enforcement fails open (HIGH-16) |
| [B58](bugs/b051-b100.md#b58--control-socket-has-unbounded-frames-and-connections-high-15) | Control socket has unbounded frames and connections (HIGH-15) |
| [B57](bugs/b051-b100.md#b57--event-cursor-can-advance-past-unapplied-state-high-14) | Event cursor can advance past unapplied state (HIGH-14) |
| [B42](bugs/b001-b050.md#b42--local-delete-failure-is-recorded-as-sync-success-high-12) | Local delete failure is recorded as sync success (HIGH-12) |
| [B38](bugs/b001-b050.md#b38--sync-task-panic-could-authorize-destructive-mode-switch-high-08) | Sync task panic could authorize destructive mode switch (HIGH-08) |
| [B37](bugs/b001-b050.md#b37--failed-remote-trash-removed-the-local-dentry-crit-04) | Failed remote trash removed the local dentry (CRIT-04) |
| [B34](bugs/b001-b050.md#b34--writable-posix-exposure-of-read-only-shared-folders-med-07) | Writable POSIX exposure of read-only shared folders (MED-07) |
| [B30](bugs/b001-b050.md#b30--sqlite-write-lock--mutex-contention-under-heavy-drain-med-03) | SQLite write lock & mutex contention under heavy drain (MED-03) |
| [B28](bugs/b001-b050.md#b28--unhandled-disk-exhaustion-enospc-in-cache--scratch-store-med-01) | Unhandled disk exhaustion (`ENOSPC`) in cache & scratch store (MED-01) |
| [B27](bugs/b001-b050.md#b27--orphaned-write-revision-bricking-offline-sync-queue-high-07) | Orphaned write revision bricking offline sync queue (HIGH-07) |
| [B22](bugs/b001-b050.md#b22--synchronous-block_on-inside-mutex-guard-high-02) | Synchronous `block_on` inside mutex guard (HIGH-02) |
| [B19](bugs/b001-b050.md#b19--remote-folder-trashing-on-mode-switch-failure-crit-02) | Remote folder trashing on mode switch failure (CRIT-02) |
| [B14](bugs/b001-b050.md#b14--provisional-ciphertext-sizes-make-rsync-read-short-and-abort-the-file) | Provisional (ciphertext) sizes make rsync read short and abort the file |
| [B13](bugs/b001-b050.md#b13--rename-over-an-existing-destination-fails-instead-of-replacing-it) | `rename` over an existing destination fails instead of replacing it |
| [B10](bugs/b001-b050.md#b10--glib-critical-when-the-launcher-closes-over-an-in-flight-open) | GLib critical when the launcher closes over an in-flight open |

### Won't fix, not a bug, closed

| Entry | Title | What is left |
|---|---|---|
| [B89](bugs/b051-b100.md#b89--the-recorded-sdk-dependency-is-three-minor-versions-out-of-date-in-the-working-memory) | The recorded SDK dependency is three minor versions out of date in the working memory | Closed: the file it described no longer exists |
| [B87](bugs/b051-b100.md#b87--a-revisions-block-geometry-is-learned-a-read-too-late) | A revision's block geometry is learned a read too late | Won't fix: a bounded cost, accepted |
| [B36](bugs/b001-b050.md#b36--unicode-normalization-discrepancy-nfc-vs-nfd-low-01) | Unicode normalization discrepancy (NFC vs NFD) (LOW-01) | Won't fix: NFC and NFD names stay distinct |
| [B31](bugs/b001-b050.md#b31--unimplemented-special-files--attribute-modifications-med-04) | Unimplemented special files & attribute modifications (MED-04) | Not a bug: by design |
| [B15](bugs/b001-b050.md#b15--an-empty-but-listed-folder-and-duplicated-folder-uids) | An empty-but-`listed` folder, and duplicated folder uids | Closed: the report was retracted; the side findings cannot be checked without the database of 2026-07-20 |
| [B3](bugs/b001-b050.md#b3--activity-log-timestamps-written-in-seconds-read-as-milliseconds) | ~~Activity log timestamps written in seconds, read as milliseconds~~ | Not a bug: investigator error |
| [B2](bugs/b001-b050.md#b2--the-reported-mkv-went-to-trash-the-repro-vanished-entirely) | The reported .mkv went to trash, the repro vanished entirely | Closed: cannot be attributed without the database of 2026-07-19; a trash from the mount is now logged |

### Fixed

| Entry | Title |
|---|---|
| [B448](bugs/b401-b450.md#b448--a-photo-that-is-a-favorite-already-cannot-be-marked-as-one) | A photo that is a favorite already cannot be marked as one |
| [B449](bugs/b401-b450.md#b449--pdfs-sync-flush-shows-nothing-while-it-waits) | pdfs sync flush shows nothing while it waits |
| [B453](bugs/b451-b500.md#b453--a-file-name-can-send-codes-to-the-terminal) | A file name can send codes to the terminal |
| [B452](bugs/b451-b500.md#b452--tab-in-bash-can-put-a-command-from-a-file-name-on-the-command-line) | Tab in bash can put a command from a file name on the command line |
| [B382](bugs/b351-b400.md#b382--a-restore-on-a-new-computer-syncs-what-the-old-one-left-out) | A restore on a new computer syncs what the old one left out |
| [B419](bugs/b401-b450.md#b419--a-file-renamed-and-deleted-as-it-lands-makes-the-next-one-a-conflict-copy) | A file renamed and deleted as it lands makes the next one a conflict copy |
| [B48](bugs/b001-b050.md#b48--successful-unlink-can-reappear-from-a-stale-remote-listing) | Successful unlink can reappear from a stale remote listing |
| [B88](bugs/b051-b100.md#b88--pdfs-pin-rename-move-delete-and-sharing-still-cannot-name-a-path-under-a-secondary-mount) | `pdfs pin`, `rename`, `move`, `delete` and sharing still cannot name a path under a secondary mount |
| [B80](bugs/b051-b100.md#b80--29-of-the-account-is-absent-from-the-search-index) | 29% of the account is absent from the search index |
| [B86](bugs/b051-b100.md#b86--an-on-demand-mount-serves-a-listing-that-predates-the-mirror-engines-own-uploads) | An on-demand mount serves a listing that predates the mirror engine's own uploads |
| [B94](bugs/b051-b100.md#b94--a-parked-create-has-no-exit-but-the-rename-so-an-abandoned-one-is-stuck-forever) | A parked create has no exit but the rename, so an abandoned one is stuck forever |
| [B95](bugs/b051-b100.md#b95--a-real-indextmp-is-treated-as-a-browser-tempfile-and-parked-forever) | A real `index.tmp` is treated as a browser tempfile and parked forever |
| [B98](bugs/b051-b100.md#b98--a-superseded-upload-spins-its-drain-thread-forever-and-shows-as-uploading-at-0-bytes) | A superseded upload spins its drain thread forever and shows as "Uploading" at 0 bytes |
| [B100](bugs/b051-b100.md#b100--a-freshly-copied-file-reads-as-eio-or-53-bytes-too-big) | A freshly copied file reads as `EIO` or 53 bytes too big |
| [B101](bugs/b101-b150.md#b101--a-shrunk-file-written-past-its-end-gets-old-bytes-back-or-fails-with-eio-a-write-during-a-creates-upload-is-lost) | A shrunk file written past its end gets old bytes back, or fails with `EIO`; a write during a create's upload is lost |
| [B102](bugs/b101-b150.md#b102--removing-a-folder-leaves-the-queued-uploads-of-the-files-inside-it) | Removing a folder leaves the queued uploads of the files inside it |
| [B111](bugs/b101-b150.md#b111--renaming-a-file-back-right-after-renaming-it-fails-with-eio) | Renaming a file back right after renaming it fails with EIO |
| [B121](bugs/b101-b150.md#b121--a-move-right-after-a-rename-fails-with-eio-and-a-rename-across-folders-takes-seconds) | A move right after a rename fails with `EIO`, and a rename across folders takes seconds |
| [B320](bugs/b301-b350.md#b320--a-write-after-one-whose-answer-was-lost-was-a-conflict-copy-of-the-users-own-file) | A write after one whose answer was lost was a conflict copy of the user's own file |
| [B386](bugs/b351-b400.md#b386--a-crash-during-a-rename-over-a-file-loses-that-file) | A crash during a rename over a file loses that file |
| [B391](bugs/b351-b400.md#b391--a-synced-folder-never-follows-a-file-that-became-a-folder) | A synced folder never follows a file that became a folder |
| [B404](bugs/b401-b450.md#b404--two-files-that-swap-names-offline-end-with-a-conflict-name) | Two files that swap names offline end with a conflict name |
| [B412](bugs/b401-b450.md#b412--a-folder-moved-offline-into-a-new-one-of-its-name-forks-it) | A folder moved offline into a new one of its name forks it |
| [B416](bugs/b401-b450.md#b416--a-synced-folder-deleted-here-comes-back-from-the-trash-empty) | A synced folder deleted here comes back from the trash empty |
| [B424](bugs/b401-b450.md#b424--a-file-moved-into-a-folder-and-back-out-is-deleted-with-the-folder) | A file moved into a folder and back out is deleted with the folder |
| [B8](bugs/b001-b050.md#b8--no-way-to-complete-a-captcha-so-a-gated-sign-in-is-unrecoverable) | No way to complete a CAPTCHA, so a gated sign-in is unrecoverable |
| [B259](bugs/b251-b300.md#b259--the-sync-engine-can-die-or-hang-and-nothing-shows-it-until-a-restart) | The sync engine can die or hang, and nothing shows it until a restart |
| [B395](bugs/b351-b400.md#b395--an-on-demand-folder-stays-dead-after-the-daemon-was-killed) | An on-demand folder stays dead after the daemon was killed |
| [B379](bugs/b351-b400.md#b379--a-lookup-compares-the-name-with-every-file-of-the-folder) | A lookup compares the name with every file of the folder |
| [B376](bugs/b351-b400.md#b376--read-ahead-never-grows-past-two-blocks) | Read-ahead never grows past two blocks |
| [B375](bugs/b351-b400.md#b375--reading-files-from-the-mount-ignores-the-download-limit) | Reading files from the mount ignores the download limit |
| [B357](bugs/b351-b400.md#b357--a-new-file-that-is-written-slowly-is-uploaded-twice) | A new file that is written slowly is uploaded twice |
| [B328](bugs/b301-b350.md#b328--a-file-in-a-freshly-listed-large-folder-read-back-with-zeros-after-its-end) | A file in a freshly listed large folder read back with zeros after its end |
| [B327](bugs/b301-b350.md#b327--listing-a-shared-folder-after-its-owner-renamed-something-in-it-panicked) | Listing a shared folder after its owner renamed something in it panicked |
| [B309](bugs/b301-b350.md#b309--a-file-renamed-while-its-create-was-read-back-went-back-to-its-old-name) | A file renamed while its create was read back went back to its old name |
| [B295](bugs/b251-b300.md#b295--a-resize-the-scratch-file-refused-still-succeeded) | A resize the scratch file refused still succeeded |
| [B438](bugs/b401-b450.md#b438--systemd-kills-the-client-after-its-folder-was-unmounted-from-outside) | systemd kills the client after its folder was unmounted from outside |
| [B293](bugs/b251-b300.md#b293--a-large-trash-never-lists-and-empty-trash-never-empties-it) | A large trash never lists, and Empty Trash never empties it |
| [B292](bugs/b251-b300.md#b292--two-programs-changing-settings-at-once-lose-one-of-the-changes) | Two programs changing settings at once lose one of the changes |
| [B290](bugs/b251-b300.md#b290--reopening-the-database-right-after-closing-it-can-be-refused-as-another-daemon) | Reopening the database right after closing it can be refused as another daemon |
| [B276](bugs/b251-b300.md#b276--a-stop-can-end-with-a-panic-in-a-thread-the-stop-never-waited-for) | A stop can end with a panic in a thread the stop never waited for |
| [B258](bugs/b251-b300.md#b258--journalctl--p-warning-shows-nothing-whatever-the-daemon-logged) | `journalctl -p warning` shows nothing, whatever the daemon logged |
| [B256](bugs/b251-b300.md#b256--pdfs-copy-right-after-a-save-copies-the-old-version) | `pdfs copy` right after a save copies the old version |
| [B255](bugs/b251-b300.md#b255--a-synced-folder-whose-files-are-all-gone-here-is-stuck-for-good) | A synced folder whose files are all gone here is stuck for good |
| [B194](bugs/b151-b200.md#b194--on-a-fresh-install-the-tray-exits-and-the-takeout-page-cannot-remember-its-archives) | On a fresh install the tray exits and the Takeout page cannot remember its archives |
| [B192](bugs/b151-b200.md#b192--a-new-file-closed-empty-reaches-drive-only-half-a-minute-later) | A new file closed empty reaches Drive only half a minute later |
| [B181](bugs/b151-b200.md#b181--the-app-shows-a-queued-edit-kept-as-a-conflict-copy-in-english) | The app shows a queued edit kept as a conflict copy in English |
| [B180](bugs/b151-b200.md#b180--a-stop-waits-10-s-for-a-drain-worker-that-slept-through-it) | A stop waits 10 s for a drain worker that slept through it |
| [B169](bugs/b151-b200.md#b169--a-stop-lets-a-mirror-pass-go-on-until-the-runtime-ends-under-it) | A stop lets a mirror pass go on until the runtime ends under it |
| [B168](bugs/b151-b200.md#b168--a-file-removed-with-its-folder-while-uploading-is-sent-again-to-the-root) | A file removed with its folder while uploading is sent again, to the root |
| [B167](bugs/b151-b200.md#b167--the-mount-takes-seconds-to-come-up-on-a-large-drive) | The mount takes seconds to come up on a large Drive |
| [B166](bugs/b151-b200.md#b166--a-folder-drops-or-empties-a-file-whose-create-lands-while-it-is-listed) | A folder drops or empties a file whose create lands while it is listed |
| [B164](bugs/b151-b200.md#b164--a-folder-lists-a-new-file-twice-while-its-create-lands) | A folder lists a new file twice while its create lands |
| [B163](bugs/b151-b200.md#b163--a-file-read-right-after-its-create-landed-is-empty) | A file read right after its create landed is empty |
| [B162](bugs/b151-b200.md#b162--a-folder-removed-and-made-again-at-once-loses-what-goes-into-it) | A folder removed and made again at once loses what goes into it |
| [B161](bugs/b151-b200.md#b161--a-file-moved-while-it-was-being-created-shows-up-under-its-old-name) | A file moved while it was being created shows up under its old name |
| [B160](bugs/b151-b200.md#b160--a-new-folder-reaches-drive-only-half-a-minute-later) | A new folder reaches Drive only half a minute later |
| [B133](bugs/b101-b150.md#b133--a-file-deleted-while-its-upload-is-in-flight-can-still-come-back-as-a-recovered-copy) | A file deleted while its upload is in flight can still come back as a recovered copy |
| [B132](bugs/b101-b150.md#b132--a-folder-whose-mkdir-is-still-queued-is-gone-after-a-restart) | A folder whose mkdir is still queued is gone after a restart |
| [B130](bugs/b101-b150.md#b130--a-read-of-a-file-that-a-remote-change-invalidates-can-hang-the-daemon) | A read of a file that a remote change invalidates can hang the daemon |
| [B129](bugs/b101-b150.md#b129--a-file-deleted-or-replaced-while-its-create-is-on-the-wire-stays-on-drive) | A file deleted or replaced while its create is on the wire stays on Drive |
| [B128](bugs/b101-b150.md#b128--a-file-created-offline-over-one-deleted-offline-can-be-lost) | A file created offline over one deleted offline can be lost |
| [B127](bugs/b101-b150.md#b127--a-file-created-offline-lands-twice-when-the-answer-to-its-upload-is-lost) | A file created offline lands twice when the answer to its upload is lost |
| [B126](bugs/b101-b150.md#b126--a-file-created-offline-under-a-name-an-offline-rename-freed-lands-as-a-conflict-copy) | A file created offline under a name an offline rename freed lands as a conflict copy |
| [B125](bugs/b101-b150.md#b125--a-folder-made-offline-fails-with-eio-once-its-listing-is-invalidated) | A folder made offline fails with `EIO` once its listing is invalidated |
| [B119](bugs/b101-b150.md#b119--reading-a-file-just-written-through-the-mount-needs-the-network) | Reading a file just written through the mount needs the network |
| [B117](bugs/b101-b150.md#b117--an-upload-queued-for-a-file-pdfs-move-moved-is-listed-by-its-raw-id-and-put-off-once) | An upload queued for a file `pdfs move` moved is listed by its raw id and put off once |
| [B116](bugs/b101-b150.md#b116--trashing-a-folder-keeps-the-queued-creates-in-its-subfolders) | Trashing a folder keeps the queued creates in its subfolders |
| [B115](bugs/b101-b150.md#b115--pdfs-ls-shows-a-files-encrypted-size) | `pdfs ls` shows a file's encrypted size |
| [B114](bugs/b101-b150.md#b114--a-name-pdfs-rm-or-pdfs-rename-took-away-still-resolves-for-up-to-30-seconds) | A name `pdfs rm` or `pdfs rename` took away still resolves for up to 30 seconds |
| [B113](bugs/b101-b150.md#b113--a-new-file-moved-before-its-upload-drains-lands-as-a-conflict-copy-of-itself) | A new file moved before its upload drains lands as a conflict copy of itself |
| [B84](bugs/b051-b100.md#b84--a-block-read-that-comes-back-short-truncates-the-file-silently) | A block read that comes back short truncates the file, silently |
| [B79](bugs/b051-b100.md#b79--every-write-in-an-on-demand-device-folder-mount-fails-eacces) | Every write in an on-demand device-folder mount fails EACCES |
| [B78](bugs/b051-b100.md#b78--profile-backup-fails-cannot-create-file-at-the-root-of-a-device) | Profile backup fails: Cannot create file at the root of a device |
| [B75](bugs/b051-b100.md#b75--network-work-on-fusers-single-dispatch-thread-freezes-the-whole-mount) | Network work on fuser's single dispatch thread freezes the whole mount |
| [B74](bugs/b051-b100.md#b74--a-drained-create-never-reaches-a-sync-folder-mounts-inode-space-so-the-file-reads-as-empty) | A drained create never reaches a sync-folder mount's inode space, so the file reads as empty |
| [B73](bugs/b051-b100.md#b73--unimplemented-fuse-handlers-log-a-warn-per-probe) | Unimplemented FUSE handlers log a WARN per probe |
| [B72](bugs/b051-b100.md#b72--pdfs-trash-never-returns) | `pdfs trash` never returns |
| [B70](bugs/b051-b100.md#b70--browser-in-flight-temp-files-uploaded-and-conflict-forked-on-the-on-demand-mount) | Browser in-flight temp files uploaded and conflict-forked on the on-demand mount |
| [B69](bugs/b051-b100.md#b69--spurious-sync-conflict-copies-from-mtime-keyed-revision-identity-b16b25-root-fix) | Spurious `(sync-conflict)` copies from mtime-keyed revision identity (B16/B25 root fix) |
| [B68](bugs/b051-b100.md#b68--profile-backup-cannot-be-written-to-the-device-root) | Profile backup cannot be written to the device root |
| [B63](bugs/b051-b100.md#b63--release-version-identity-is-inconsistent-and-unenforced-high-20) | Release version identity is inconsistent and unenforced (HIGH-20) |
| [B55](bugs/b051-b100.md#b55--incomplete-local-scans-are-interpreted-as-deletions-crit-11) | Incomplete local scans are interpreted as deletions (CRIT-11) |
| [B54](bugs/b051-b100.md#b54--total-wipe-guard-does-not-protect-a-one-entry-baseline-crit-10) | Total-wipe guard does not protect a one-entry baseline (CRIT-10) |
| [B53](bugs/b051-b100.md#b53--superseding-a-pending-operation-is-not-transactional-crit-09) | Superseding a pending operation is not transactional (CRIT-09) |
| [B52](bugs/b051-b100.md#b52--staged-write-publication-is-not-crash-safe-crit-08) | Staged-write publication is not crash-safe (CRIT-08) |
| [B51](bugs/b051-b100.md#b51--scratch-sidecar-does-not-establish-a-durable-recovery-record-crit-07) | Scratch sidecar does not establish a durable recovery record (CRIT-07) |
| [B50](bugs/b001-b050.md#b50--failed-orphan-staging-deletes-the-sole-scratch-copy-crit-06) | Failed orphan staging deletes the sole scratch copy (CRIT-06) |
| [B49](bugs/b001-b050.md#b49--failed-conflict-preservation-still-overwrites-the-local-file-crit-05) | Failed conflict preservation still overwrites the local file (CRIT-05) |
| [B47](bugs/b001-b050.md#b47--fuse-accepts-path-components-longer-than-name_max) | FUSE accepts path components longer than NAME_MAX |
| [B46](bugs/b001-b050.md#b46--combined-cross-directory-move-and-rename-can-fail-out-of-date) | Combined cross-directory move and rename can fail out of date |
| [B45](bugs/b001-b050.md#b45--truncate-after-a-queued-rewrite-corrupts-or-returns-eio) | Truncate after a queued rewrite corrupts or returns EIO |
| [B44](bugs/b001-b050.md#b44--fuse-background-workers-have-no-coordinated-shutdown-med-10) | FUSE background workers have no coordinated shutdown (MED-10) |
| [B43](bugs/b001-b050.md#b43--fuse-directory-cookies-are-not-stable-med-09) | FUSE directory cookies are not stable (MED-09) |
| [B41](bugs/b001-b050.md#b41--sync-folder-removal-races-active-reconciliation-high-11) | Sync folder removal races active reconciliation (HIGH-11) |
| [B40](bugs/b001-b050.md#b40--sync-upload-can-stream-torn-live-content-high-10) | Sync upload can stream torn live content (HIGH-10) |
| [B39](bugs/b001-b050.md#b39--sync-download-can-overwrite-a-concurrent-local-edit-high-09) | Sync download can overwrite a concurrent local edit (HIGH-09) |
| [B35](bugs/b001-b050.md#b35--ipc-unix-socket-creation-permission-race-med-08) | IPC Unix socket creation permission race (MED-08) |
| [B33](bugs/b001-b050.md#b33--lack-of-partial-transfer-resumption--head-of-line-queue-blocking-med-06) | Lack of partial transfer resumption & head-of-line queue blocking (MED-06) |
| [B32](bugs/b001-b050.md#b32--race-condition-in-concurrent-handle-release-and-open-med-05) | Race condition in concurrent handle release and open (MED-05) |
| [B29](bugs/b001-b050.md#b29--missing-fuse-forget-method--memory-leak-med-02) | Missing FUSE `forget` method / memory leak (MED-02) |
| [B26](bugs/b001-b050.md#b26--broken-open-unlinked-file-semantics-high-06) | Broken open-unlinked file semantics (HIGH-06) |
| [B25](bugs/b001-b050.md#b25--weak-conflict-baseline-detection-mtime-size-high-05) | Weak conflict baseline detection `(mtime, size)` (HIGH-05) |
| [B24](bugs/b001-b050.md#b24--directory-hierarchy-loop-in-rename-high-04) | Directory hierarchy loop in `rename` (HIGH-04) |
| [B23](bugs/b001-b050.md#b23--un-fsynced-scratch-wipe-on-daemon-restart-high-03) | Un-fsynced scratch wipe on daemon restart (HIGH-03) |
| [B21](bugs/b001-b050.md#b21--untracked-hole-punching-in-fallocate-high-01) | Untracked hole punching in `fallocate` (HIGH-01) |
| [B20](bugs/b001-b050.md#b20--un-fsynced-temp-file-atomic-rename-in-content-cache-crit-03) | Un-fsynced temp file atomic rename in content cache (CRIT-03) |
| [B18](bugs/b001-b050.md#b18--subtree-erasure-via-posix-unlink--rmdir-crit-01) | Subtree erasure via POSIX `unlink` / `rmdir` (CRIT-01) |
| [B17](bugs/b001-b050.md#b17--fuse-mount-lock-contention-missing-next_attempt_at-in-db-enqueue-and-ioctl-enotty-fix) | FUSE mount lock contention, missing next_attempt_at in DB enqueue, and ioctl ENOTTY fix |
| [B16](bugs/b001-b050.md#b16--aria2c-preallocation--rapid-sequential-writes-trigger-false-self-conflict-copies) | aria2c preallocation / rapid sequential writes trigger false self-conflict copies |
| [B12](bugs/b001-b050.md#b12--cold-enumeration-is-slow-per-entry-and-goes-superlinear-past-500) | Cold enumeration is slow per entry, and goes superlinear past ~500 |
| [B11](bugs/b001-b050.md#b11--a-file-moved-while-its-create-is-still-queued-reads-as-empty) | A file moved while its create is still queued reads as empty |
| [B9](bugs/b001-b050.md#b9--enter-did-not-open-the-selected-result-in-the-launcher) | Enter did not open the selected result in the launcher |
| [B7](bugs/b001-b050.md#b7--renamed-directory-reads-as-missing-until-the-entry-ttl-expires) | Renamed directory reads as missing until the entry TTL expires |
| [B6](bugs/b001-b050.md#b6--daemon-sets-no-file-modes-controlsock-is-an-unguarded-authority) | Daemon sets no file modes: `control.sock` is an unguarded authority |
| [B5](bugs/b001-b050.md#b5--ls--l-costs-a-network-round-trip-per-file-thumbnail-xattr-probes) | `ls -l` costs a network round trip per file (thumbnail xattr probes) |
| [B4](bugs/b001-b050.md#b4--invalidate_listing-silently-skipped-non-resident-folders) | `invalidate_listing` silently skipped non-resident folders |
| [B1](bugs/b001-b050.md#b1--fuse-rename-loses-the-file-data-loss) | FUSE rename loses the file (data loss) |

### Acceptance harness

| Entry | Title |
|---|---|
| [T1](bugs/harness.md#t1--managed-acceptance-raced-daemon-startup) | Managed acceptance raced daemon startup |
| [T2](bugs/harness.md#t2--acceptance-cleanup-raced-queued-namespace-replay) | Acceptance cleanup raced queued namespace replay |
| [T3](bugs/harness.md#t3--mode-matrix-preservation-check-raced-mirror-restoration) | Mode-matrix preservation check raced mirror restoration |
| [T4](bugs/harness.md#t4--successful-managed-cleanup-left-its-own-sentinel-behind) | Successful managed cleanup left its own sentinel behind |
