# Bug ledger

Every defect and side finding tracked for this client: how it was found, what caused it, how it
was fixed, and how the fix was checked. The [index](#index) sorts the entries by status.

To report a problem, [open an issue](https://github.com/narrrl/proton-drive-linux/issues/new/choose)
and include what [TROUBLESHOOTING.md](TROUBLESHOOTING.md#reporting-a-problem) lists. An issue that
turns out to be a defect gets an entry here.

- [Numbers](#numbers)
- [Statuses](#statuses)
- [Adding an entry](#adding-an-entry)
- [Index](#index)
- [Entries](#entries)
- [Acceptance harness findings](#acceptance-harness-findings)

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

1. Take the next free number and add the entry at the top of [Entries](#entries).
2. Record how the bug was **found**, not only what it is. The reproduction is the expensive part.
3. Name the test that covers the fix: a unit test, a simulation seed, or an acceptance case named
   `regression B<n>` (see [TESTING.md](TESTING.md#regressions-and-open-bugs)).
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
| [B307](#b307--a-write-in-the-echoes-simulation-can-wait-20-s-for-a-drive-call-that-never-answers) | A write in the echoes simulation can wait 20 s for a Drive call that never answers | Cause not found; seen once in CI. Needs the logs of a failing run |
| [B91](#b91--the-daemon-hung-overnight-and-nothing-could-say-what-it-was-waiting-on) | The daemon hung overnight, and nothing could say what it was waiting on | The cause is not diagnosed; the daemon now reports where it is stuck and is restarted. Needs a new occurrence |

### Partly fixed

| Entry | Title | What is left |
|---|---|---|
| [B64](#b64--stable-publishing-lacks-data-safety-and-recovery-gates-crit-12) | Stable publishing lacks data-safety and recovery gates (CRIT-12) | Recovery approval before a release. Needs the maintainer's decision |

### Fixed, not verified live

The change is in and has unit or simulation coverage. Nobody has driven the real flow against
a live account since.

| Entry | Title |
|---|---|
| [B493](#b493--a-new-file-under-a-name-a-rename-on-its-way-gave-away-lands-as-a-conflict-copy) | A new file under a name a rename on its way gave away lands as a conflict copy |
| [B308](#b308--a-write-opened-over-a-queued-edit-took-the-trees-older-size) | A write opened over a queued edit took the tree's older size |
| [B440](#b440--a-new-file-under-a-name-an-unanswered-rename-gave-away-lands-as-a-conflict-copy) | A new file under a name an unanswered rename gave away lands as a conflict copy |
| [B441](#b441--the-shutdown-block-of-a-killed-daemon-stays) | The shutdown block of a killed daemon stays |
| [B446](#b446--clearing-the-cache-can-delete-files-kept-offline) | Clearing the cache can delete files kept offline |
| [B447](#b447--a-save-on-a-full-disk-fails-although-the-cache-then-gives-way) | A save on a full disk fails although the cache then gives way |
| [B479](#b479--a-hit-found-in-pdfs-prompt---fzf-opens-as-if-it-were-a-pinned-file) | A hit found in `pdfs-prompt --fzf` opens as if it were a pinned file |
| [B480](#b480--selecting-a-file-asks-drive-about-it-while-the-details-pane-is-closed) | Selecting a file asks Drive about it while the details pane is closed |
| [B481](#b481--a-built-in-pattern-turned-off-and-on-again-overrides-the-users-exceptions) | A built-in pattern turned off and on again overrides the user's exceptions |
| [B482](#b482--a-setting-that-could-not-be-saved-looks-changed) | A setting that could not be saved looks changed |
| [B427](#b427--a-folder-read-right-after-a-change-shows-it-as-it-was-before) | A folder read right after a change shows it as it was before |
| [B422](#b422--a-new-revision-whose-size-was-not-read-back-cannot-be-opened-for-writing-offline) | A new revision whose size was not read back cannot be opened for writing offline |
| [B426](#b426--a-deleted-file-comes-back-when-drive-finishes-its-upload-late) | A deleted file comes back when Drive finishes its upload late |
| [B423](#b423--a-file-deleted-and-made-again-around-a-restart-gets-a-conflict-copy) | A file deleted and made again around a restart gets a conflict copy |
| [B56](#b56--database-schema-version-parsing-fails-open-high-13) | Database schema version parsing fails open (HIGH-13) |
| [B263](#b263--a-mount-that-can-never-succeed-retries-every-5-s-and-tells-only-the-journal) | A mount that can never succeed retries every 5 s and tells only the journal |
| [B428](#b428--offline-a-file-with-a-partial-edit-in-the-queue-cannot-be-changed-again) | Offline, a file with a partial edit in the queue cannot be changed again |
| [B414](#b414--a-slow-start-of-ffmpeg-turns-video-thumbnails-off) | A slow start of ffmpeg turns video thumbnails off |
| [B432](#b432--opening-a-photo-or-a-shared-file-holds-all-of-it-in-memory) | Opening a photo or a shared file holds all of it in memory |
| [B413](#b413--a-thumbnail-just-made-is-made-again) | A thumbnail just made is made again |
| [B425](#b425--a-file-deleted-while-it-uploads-is-read-back-from-drive-before-it-is-trashed) | A file deleted while it uploads is read back from Drive before it is trashed |
| [B442](#b442--the-control-socket-spins-when-the-daemon-is-out-of-file-descriptors) | The control socket spins when the daemon is out of file descriptors |
| [B417](#b417--what-is-written-while-a-conflict-copy-is-made-is-lost) | What is written while a conflict copy is made is lost |
| [B415](#b415--a-file-saved-while-a-folder-goes-online-only-is-deleted) | A file saved while a folder goes online-only is deleted |
| [B429](#b429--the-takeout-import-leaves-out-a-photo-with-the-name-and-size-of-another) | The Takeout import leaves out a photo with the name and size of another |
| [B418](#b418--two-new-files-become-one-on-drive-after-a-lost-answer) | Two new files become one on Drive after a lost answer |
| [B430](#b430--correcting-a-photos-date-loses-its-place-its-video-and-some-of-its-albums) | Correcting a photo's date loses its place, its video and some of its albums |
| [B384](#b384--a-crash-between-two-steps-of-a-save-loses-a-synced-write) | A crash between two steps of a save loses a synced write |
| [B385](#b385--a-crash-during-an-upload-makes-the-next-save-a-conflict-copy) | A crash during an upload makes the next save a conflict copy |
| [B387](#b387--an-append-after-two-crashes-writes-zeros-over-the-file) | An append after two crashes writes zeros over the file |
| [B388](#b388--a-renamed-file-whose-upload-was-not-answered-is-uploaded-twice) | A renamed file whose upload was not answered is uploaded twice |
| [B434](#b434--a-file-moved-on-another-device-stays-in-its-old-folder-too) | A file moved on another device stays in its old folder too |
| [B389](#b389--a-synced-folder-deletes-a-file-another-device-just-changed) | A synced folder deletes a file another device just changed |
| [B390](#b390--deleting-a-file-can-trash-another-devices-empty-file) | Deleting a file can trash another device's empty file |
| [B392](#b392--a-file-moved-away-at-the-same-moment-makes-a-new-one-a-conflict-copy) | A file moved away at the same moment makes a new one a conflict copy |
| [B437](#b437--a-full-disk-can-stay-full-although-the-cache-could-give-way) | A full disk can stay full although the cache could give way |
| [B393](#b393--a-killed-daemon-can-leave-a-program-hanging-for-good) | A killed daemon can leave a program hanging for good |
| [B394](#b394--a-crash-right-after-a-new-file-landed-makes-the-next-save-a-conflict-copy) | A crash right after a new file landed makes the next save a conflict copy |
| [B396](#b396--windows-a-move-under-a-new-name-is-refused-for-the-old-one) | Windows: a move under a new name is refused for the old one |
| [B397](#b397--windows-a-file-replaced-just-before-a-restart-comes-back) | Windows: a file replaced just before a restart comes back |
| [B398](#b398--a-change-queued-as-its-file-is-deleted-is-tried-for-ever) | A change queued as its file is deleted is tried for ever |
| [B399](#b399--a-kill-as-a-file-is-made-leaves-an-empty-conflict-copy) | A kill as a file is made leaves an empty conflict copy |
| [B439](#b439--a-file-changed-while-it-is-made-available-offline-cannot-be-read-offline) | A file changed while it is made available offline cannot be read offline |
| [B400](#b400--a-kill-as-a-save-is-queued-leaves-a-small-file-in-the-cache) | A kill as a save is queued leaves a small file in the cache |
| [B444](#b444--a-deleted-file-lets-go-of-a-name-an-unanswered-rename-may-have-given-it) | A deleted file lets go of a name an unanswered rename may have given it |
| [B401](#b401--windows-a-kill-as-a-folder-is-made-later-takes-files-off-the-pc) | Windows: a kill as a folder is made later takes files off the PC |
| [B402](#b402--a-mirror-pass-fails-on-a-folder-that-became-a-file) | A mirror pass fails on a folder that became a file |
| [B403](#b403--a-file-whose-upload-was-not-answered-gets-a-conflict-copy-after-a-restart) | A file whose upload was not answered gets a conflict copy after a restart |
| [B405](#b405--a-file-moved-out-of-a-folder-that-is-then-deleted-is-stuck-in-the-trash) | A file moved out of a folder that is then deleted is stuck in the trash |
| [B406](#b406--a-save-is-lost-when-the-daemon-is-killed-as-the-new-files-upload-is-confirmed) | A save is lost when the daemon is killed as the new file's upload is confirmed |
| [B407](#b407--a-new-file-deleted-just-before-a-kill-comes-back-empty) | A new file deleted just before a kill comes back empty |
| [B408](#b408--a-file-drive-made-moments-ago-is-taken-for-deleted-after-a-restart) | A file Drive made moments ago is taken for deleted after a restart |
| [B409](#b409--a-file-moved-during-an-upload-shows-in-two-folders) | A file moved during an upload shows in two folders |
| [B433](#b433--a-crash-of-the-app-can-save-the-password-in-a-core-dump) | A crash of the app can save the password in a core dump |
| [B421](#b421--a-new-file-waiting-for-a-deleted-ones-name-kept-that-one-on-drive) | A new file waiting for a deleted one's name kept that one on Drive |
| [B420](#b420--a-kill-as-a-file-is-deleted-while-it-lands-brings-its-first-content-back) | A kill as a file is deleted while it lands brings its first content back |
| [B473](#b473--a-debug-build-overflows-its-stack-when-it-checks-the-galleries) | A debug build overflows its stack when it checks the galleries |
| [B410](#b410--files-that-took-each-others-names-after-lost-answers-leave-conflict-copies) | Files that took each other's names after lost answers leave conflict copies |
| [B431](#b431--a-debug-build-overflows-its-stack-at-start-with-a-photos-library) | A debug build overflows its stack at start with a photos library |
| [B411](#b411--a-file-renamed-just-before-a-kill-keeps-its-old-name-in-the-mount) | A file renamed just before a kill keeps its old name in the mount |
| [B443](#b443--a-read-fails-when-the-connection-is-back-before-the-read-looks) | A read fails when the connection is back before the read looks |
| [B383](#b383--two-stores-of-one-file-at-once-can-fail-or-cache-the-wrong-revision) | Two stores of one file at once can fail, or cache the wrong revision |
| [B380](#b380--a-file-renamed-as-its-upload-finishes-stays-under-its-old-name-too) | A file renamed as its upload finishes stays under its old name too |
| [B381](#b381--a-settings-change-can-give-up-while-another-process-saves-several) | A settings change can give up while another process saves several |
| [B378](#b378--a-volume-that-was-closed-to-us-is-polled-forever) | A volume that was closed to us is polled forever |
| [B377](#b377--an-invitee-who-joins-proton-stays-invited-as-external) | An invitee who joins Proton stays invited as external |
| [B374](#b374--an-album-still-shows-a-photo-just-taken-out-of-it) | An album still shows a photo just taken out of it |
| [B435](#b435--an-open-album-does-not-show-what-changed-on-another-device) | An open album does not show what changed on another device |
| [B373](#b373--history-opens-with-its-first-heading-out-of-sight) | History opens with its first heading out of sight |
| [B372](#b372--file-thumbnails-stay-away-after-a-folder-is-read-again) | File thumbnails stay away after a folder is read again |
| [B371](#b371--markers-of-single-photos-on-the-places-map-stay-empty) | Markers of single photos on the Places map stay empty |
| [B436](#b436--a-synced-folder-deletes-what-it-just-uploaded-when-the-event-feed-starts-over) | A synced folder deletes what it just uploaded when the event feed starts over |
| [B370](#b370--places-reads-the-whole-library-again-after-every-change) | Places reads the whole library again after every change |
| [B369](#b369--most-photos-with-a-location-are-missing-from-places) | Most photos with a location are missing from Places |
| [B368](#b368--a-new-file-can-stay-empty-when-the-database-is-busy-for-a-moment) | A new file can stay empty when the database is busy for a moment |
| [B367](#b367--a-new-file-whose-size-was-not-read-back-shows-a-wrong-size-and-cannot-be-opened-offline) | A new file whose size was not read back shows a wrong size and cannot be opened offline |
| [B366](#b366--a-folder-read-as-an-event-drops-its-listing-keeps-the-old-one) | A folder read as an event drops its listing keeps the old one |
| [B365](#b365--a-file-renamed-as-its-create-lands-can-keep-its-old-media-type) | A file renamed as its create lands can keep its old media type |
| [B364](#b364--a-file-renamed-as-its-create-is-adopted-can-still-get-its-old-name-back) | A file renamed as its create is adopted can still get its old name back |
| [B363](#b363--a-rename-made-while-its-folder-is-listed-comes-undone) | A rename made while its folder is listed comes undone |
| [B362](#b362--a-change-made-before-the-event-feed-was-first-read-is-never-seen) | A change made before the event feed was first read is never seen |
| [B361](#b361--a-stop-while-remote-changes-are-applied-can-lose-one-of-them) | A stop while remote changes are applied can lose one of them |
| [B360](#b360--a-file-cannot-be-kept-offline-while-its-upload-waits) | A file cannot be kept offline while its upload waits |
| [B359](#b359--a-change-made-while-a-folder-is-listed-is-missed) | A change made while a folder is listed is missed |
| [B358](#b358--a-file-renamed-onto-one-that-was-just-renamed-itself-gets-a-conflict-name) | A file renamed onto one that was just renamed itself gets a conflict name |
| [B356](#b356--a-request-for-a-new-file-fails-as-its-create-lands) | A request for a new file fails as its create lands |
| [B355](#b355--a-new-file-deleted-as-its-create-lands-comes-back) | A new file deleted as its create lands comes back |
| [B354](#b354--a-mirror-pass-takes-its-own-upload-for-another-computers-edit) | A mirror pass takes its own upload for another computer's edit |
| [B353](#b353--a-renamed-file-keeps-the-media-type-of-its-old-name-on-drive) | A renamed file keeps the media type of its old name on Drive |
| [B352](#b352--an-edit-saved-on-another-device-just-before-an-upload-is-replaced-by-it) | An edit saved on another device just before an upload is replaced by it |
| [B351](#b351--an-open-file-reads-as-damaged-when-it-is-replaced-just-as-its-create-lands) | An open file reads as damaged when it is replaced just as its create lands |
| [B350](#b350--a-folder-can-read-as-empty-for-a-moment-and-a-rename-can-replace-it-with-its-files) | A folder can read as empty for a moment, and a rename can replace it with its files |
| [B349](#b349--a-deleted-file-stays-on-drive-when-the-request-to-trash-it-is-lost) | A deleted file stays on Drive when the request to trash it is lost |
| [B348](#b348--gnome-keyring-crashed-and-asked-for-the-password-again-while-many-pdfs-commands-ran) | gnome-keyring crashed and asked for the password again while many pdfs commands ran |
| [B347](#b347--a-large-photos-library-kept-the-daemon-at-full-cpu-on-a-slow-machine) | A large photos library kept the daemon at full CPU on a slow machine |
| [B346](#b346--an-edit-of-a-proton-docs-document-in-a-mirror-folder-is-refused-on-every-pass) | An edit of a Proton Docs document in a mirror folder is refused on every pass |
| [B345](#b345--a-create-gives-up-on-a-queued-rename-that-is-only-slow-and-lands-as-a-conflict-copy) | A create gives up on a queued rename that is only slow, and lands as a conflict copy |
| [B344](#b344--a-daemon-started-while-gnome-keyring-restarted-could-wait-forever) | A daemon started while gnome-keyring restarted could wait forever |
| [B343](#b343--a-file-deleted-as-its-upload-lands-can-be-listed-again) | A file deleted as its upload lands can be listed again |
| [B342](#b342--a-file-renamed-while-its-create-is-sent-takes-its-old-name-back-when-it-lands) | A file renamed while its create is sent takes its old name back when it lands |
| [B341](#b341--a-locked-keyring-left-the-daemon-waiting-forever-to-start-or-to-exit) | A locked keyring left the daemon waiting forever to start or to exit |
| [B340](#b340--an-upload-read-back-while-drive-still-shows-the-revision-before-keeps-the-old-size) | An upload read back while Drive still shows the revision before keeps the old size |
| [B339](#b339--a-file-moved-out-of-a-folder-as-the-folder-is-listed-comes-back-to-it) | A file moved out of a folder as the folder is listed comes back to it |
| [B338](#b338--a-change-written-to-the-database-after-a-newer-one-can-undo-it) | A change written to the database after a newer one can undo it |
| [B337](#b337--a-file-renamed-as-its-upload-lands-can-get-its-old-name-back) | A file renamed as its upload lands can get its old name back |
| [B336](#b336--a-restart-during-a-sync-pass-showed-the-folder-as-a-sync-error) | A restart during a sync pass showed the folder as a sync error |
| [B335](#b335--a-refresh-and-a-restore-left-the-kernel-showing-the-old-file-for-up-to-30-s) | A refresh and a restore left the kernel showing the old file for up to 30 s |
| [B334](#b334--a-refresh-right-after-an-upload-can-show-the-file-at-its-old-size) | A refresh right after an upload can show the file at its old size |
| [B333](#b333--a-create-retried-before-drive-lists-its-node-lands-twice-or-as-a-conflict-copy) | A create retried before Drive lists its node lands twice, or as a conflict copy |
| [B332](#b332--a-new-file-under-a-name-a-lost-create-was-sent-as-lands-as-a-conflict-copy) | A new file under a name a lost create was sent as lands as a conflict copy |
| [B331](#b331--a-deleted-files-trash-took-a-new-files-node-on-its-way-to-drive-for-its-own) | A deleted file's trash took a new file's node on its way to Drive for its own |
| [B262](#b262--watching-a-large-synced-folder-holds-up-the-sync-engine-and-a-failed-watch-is-never-retried) | Watching a large synced folder holds up the sync engine, and a failed watch is never retried |
| [B270](#b270--one-file-left-in-a-mirror-folder-clears-the-wipe-guard-for-all-the-others) | One file left in a mirror folder clears the wipe guard for all the others |
| [B269](#b269--a-restore-that-skipped-every-folder-reports-success) | A restore that skipped every folder reports success |
| [B134](#b134--a-file-deleted-online-while-the-drain-checks-its-write-is-kept-as-a-conflict-copy) | A file deleted online while the drain checks its write is kept as a conflict copy |
| [B275](#b275--on-a-slow-link-a-files-last-write-can-land-only-in-a-conflict-copy) | On a slow link, a file's last write can land only in a conflict copy |
| [B330](#b330--a-new-folder-whose-create-lands-while-its-parent-is-listed-loses-what-is-made-in-it) | A new folder whose create lands while its parent is listed loses what is made in it |
| [B329](#b329--a-file-moved-into-a-folder-not-yet-on-drive-can-lose-its-new-name-to-a-listing) | A file moved into a folder not yet on Drive can lose its new name to a listing |
| [B314](#b314--a-proton-docs-document-fails-every-read-with-eio) | A Proton Docs document fails every read with `EIO` |
| [B268](#b268--pdfs-diagnose-says-no-problems-found-while-sync-is-stuck) | `pdfs diagnose` says "No problems found" while sync is stuck |
| [B326](#b326--a-name-a-rename-on-the-wire-landed-under-read-as-free-while-the-next-rename-waited) | A name a rename on the wire landed under read as free while the next rename waited |
| [B322](#b322--a-write-queued-over-an-upload-that-was-not-read-back-forked-after-a-restart) | A write queued over an upload that was not read back forked after a restart |
| [B324](#b324--a-new-file-deleted-while-open-came-back-under-its-name) | A new file deleted while open came back under its name |
| [B325](#b325--a-create-renamed-after-it-was-sent-left-a-name-free-that-its-trash-still-looked-under) | A create renamed after it was sent left a name free that its trash still looked under |
| [B323](#b323--a-file-deleted-while-its-create-was-on-the-wire-stayed-on-drive-when-the-first-trash-failed) | A file deleted while its create was on the wire stayed on Drive when the first trash failed |
| [B321](#b321--a-mirror-folder-waited-two-minutes-after-a-reconnect-for-a-change-made-on-drive) | A mirror folder waited two minutes after a reconnect for a change made on Drive |
| [B319](#b319--a-partial-write-over-a-create-whose-read-back-failed-was-a-conflict-copy-of-it) | A partial write over a create whose read-back failed was a conflict copy of it |
| [B318](#b318--a-file-made-under-the-name-a-deleted-file-still-had-on-drive-got-a-conflict-name) | A file made under the name a deleted file still had on Drive got a conflict name |
| [B317](#b317--a-write-while-the-last-upload-was-read-back-landed-as-a-conflict-copy-of-itself) | A write while the last upload was read back landed as a conflict copy of itself |
| [B315](#b315--a-file-deleted-while-its-unanswered-create-was-still-unlisted-stayed-on-drive) | A file deleted while its unanswered create was still unlisted stayed on Drive |
| [B316](#b316--a-simulation-killed-mid-request-leaves-a-stuck-process-that-stops-the-machine-suspending) | A simulation killed mid-request leaves a stuck process that stops the machine suspending |
| [B267](#b267--a-key-failure-at-a-start-from-a-warm-cache-shows-as-offline-for-good) | A key failure at a start from a warm cache shows as offline for good |
| [B310](#b310--a-write-soon-after-a-create-landed-was-kept-as-a-conflict-copy-of-it) | A write soon after a create landed was kept as a conflict copy of it |
| [B273](#b273--a-restore-proposes-another-computers-paths-when-the-two-share-a-hostname) | A restore proposes another computer's paths when the two share a hostname |
| [B470](#b470--files-that-could-not-be-kept-offline-are-not-mentioned-when-others-could) | Files that could not be kept offline are not mentioned when others could |
| [B199](#b199--a-stopped-share-stays-on-the-shared-by-me-page-for-minutes) | A stopped share stays on the Shared by me page for minutes |
| [B313](#b313--a-change-on-drive-whose-apply-failed-was-skipped-when-it-came-back) | A change on Drive whose apply failed was skipped when it came back |
| [B312](#b312--every-rescan-of-the-home-folder-rewrites-the-whole-local-index) | Every rescan of the home folder rewrites the whole local index |
| [B311](#b311--suspend-fails-over-and-over-while-a-read-waits-on-the-network) | Suspend fails over and over while a read waits on the network |
| [B306](#b306--a-change-made-as-its-nodes-create-lands-is-refused-with-permission-denied) | A change made as its node's create lands is refused with "Permission denied" |
| [B305](#b305--a-mirrored-file-whose-upload-went-unanswered-gets-a-conflict-copy-of-its-own-edit) | A mirrored file whose upload went unanswered gets a conflict copy of its own edit |
| [B304](#b304--a-write-released-while-its-files-create-lands-is-kept-as-a-conflict-copy) | A write released while its file's create lands is kept as a conflict copy |
| [B303](#b303--a-file-made-where-a-withdrawn-create-was-listed-refuses-every-write) | A file made where a withdrawn create was listed refuses every write |
| [B302](#b302--a-stop-during-a-replacing-rename-leaves-the-replaced-file-in-the-trash) | A stop during a replacing rename leaves the replaced file in the trash |
| [B301](#b301--two-overlapping-fsyncs-can-leave-the-older-ones-record-on-disk) | Two overlapping fsyncs can leave the older one's record on disk |
| [B300](#b300--a-read-during-a-release-can-be-served-the-revision-the-write-replaced) | A read during a release can be served the revision the write replaced |
| [B299](#b299--a-synced-folder-in-the-trash-blocks-attaching-any-other-folder) | A synced folder in the trash blocks attaching any other folder |
| [B298](#b298--a-synced-folder-edit-whose-upload-lost-its-answer-is-kept-as-a-conflict-copy-of-itself) | A synced-folder edit whose upload lost its answer is kept as a conflict copy of itself |
| [B297](#b297--the-simulations-fail-and-hang-when-run-in-parallel-and-nothing-stops-that) | The simulations fail and hang when run in parallel, and nothing stops that |
| [B296](#b296--a-busy-database-stalls-reads-and-piles-up-diagnostics-threads) | A busy database stalls reads, and piles up diagnostics threads |
| [B294](#b294--a-mirror-folder-too-large-to-finish-in-one-run-never-syncs-and-holds-back-the-others) | A mirror folder too large to finish in one run never syncs, and holds back the others |
| [B71](#b71--conflict-sweep-is-not-production-ready-auto-trash-loop-crit-13) | Conflict sweep is not production-ready (auto-trash loop, CRIT-13) |
| [B67](#b67--fresh-state-restore-can-silently-select-a-new-device-high-22) | Fresh-state restore can silently select a new device (HIGH-22) |
| [B66](#b66--local-only-pending-data-is-not-protected-at-shutdown-high-21) | Local-only pending data is not protected at shutdown (HIGH-21) |
| [B65](#b65--release-artifacts-lack-supply-chain-verification-med-11) | Release artifacts lack supply-chain verification (MED-11) |
| [B291](#b291--on-fedora-45s-oo7-every-saved-sign-in-is-lost-at-the-next-reboot) | On Fedora 45's oo7, every saved sign-in is lost at the next reboot |
| [B289](#b289--the-takeout-import-mixes-in-other-services-and-drops-location-and-live-photos) | The Takeout import mixes in other services and drops location and live photos |
| [B445](#b445--the-takeout-import-says-it-is-complete-when-a-favorite-or-album-photo-is-refused) | The Takeout import says it is complete when a favorite or album photo is refused |
| [B288](#b288--an-interrupted-takeout-import-reads-as-finished-and-one-error-ends-it) | An interrupted Takeout import reads as finished, and one error ends it |
| [B287](#b287--a-photo-draft-left-by-an-interrupted-upload-blocks-that-name) | A photo draft left by an interrupted upload blocks that name |
| [B286](#b286--resuming-a-takeout-import-fails-on-a-draft-with-no-content-hash) | Resuming a Takeout import fails on a draft with no content hash |
| [B285](#b285--a-restarted-secret-service-leaves-the-process-on-a-dead-session) | A restarted Secret Service leaves the process on a dead session |
| [B451](#b451--a-folder-with-an-ampersand-in-its-path-is-not-shown-in-the-settings) | A folder with an ampersand in its path is not shown in the settings |
| [B284](#b284--a-keyring-entry-reported-missing-discards-refreshed-session-tokens) | A keyring entry reported missing discards refreshed session tokens |
| [B283](#b283--videos-have-no-thumbnail-outside-photos-and-a-ts-recording-looks-like-source-code) | Videos have no thumbnail outside Photos, and a `.ts` recording looks like source code |
| [B282](#b282--a-file-kept-offline-is-downloaded-again-after-a-change-made-elsewhere) | A file kept offline is downloaded again after a change made elsewhere |
| [B281](#b281--a-file-in-a-synced-folder-cannot-be-kept-offline) | A file in a synced folder cannot be kept offline |
| [B450](#b450--one-failed-connection-ends-a-video-that-is-playing) | One failed connection ends a video that is playing |
| [B280](#b280--uploading-a-batch-of-large-photos-swaps-the-machine-until-the-daemon-is-killed) | Uploading a batch of large photos swaps the machine until the daemon is killed |
| [B279](#b279--after-a-watchdog-kill-the-mount-never-comes-back) | After a watchdog kill the mount never comes back |
| [B454](#b454--with-grouping-off-a-folder-opened-in-the-trash-shows-the-whole-trash) | With grouping off, a folder opened in the trash shows the whole trash |
| [B278](#b278--sync-list-and-devices-list-show-the-last-sync-as-epoch-seconds) | `sync list` and `devices list` show the last sync as epoch seconds |
| [B277](#b277--my-files-mounted-over-a-folder-with-files-in-it-and-hid-them) | My files mounted over a folder with files in it, and hid them |
| [B274](#b274--opening-a-file-for-writing-fails-with-eio-while-its-queued-revision-lands) | Opening a file for writing fails with EIO while its queued revision lands |
| [B272](#b272--after-a-folder-is-removed-and-added-again-its-file-events-go-to-the-old-id) | After a folder is removed and added again, its file events go to the old id |
| [B455](#b455--a-list-drive-refused-reads-as-an-empty-one) | A list Drive refused reads as an empty one |
| [B271](#b271--one-failed-listing-makes-a-large-first-sync-start-over-from-nothing) | One failed listing makes a large first sync start over from nothing |
| [B266](#b266--pin-unpin-search-and-node-loads-report-a-database-error-as-offline) | Pin, unpin, search and node loads report a database error as "offline" |
| [B265](#b265--address-keys-whose-token-is-for-an-inactive-account-key-never-open) | Address keys whose token is for an inactive account key never open |
| [B264](#b264--a-mount-that-fails-after-starting-its-workers-leaves-them-running) | A mount that fails after starting its workers leaves them running |
| [B456](#b456--photos-that-stay-in-an-album-show-up-in-the-one-opened-next) | Photos that stay in an album show up in the one opened next |
| [B261](#b261--a-folder-that-has-never-synced-reads-up-to-date) | A folder that has never synced reads "up to date" |
| [B260](#b260--the-poll-pushes-a-new-folders-first-sync-behind-every-other-folder) | The poll pushes a new folder's first sync behind every other folder |
| [B257](#b257--deleting-a-new-file-while-it-is-open-can-drop-the-bytes-its-handle-reads) | Deleting a new file while it is open can drop the bytes its handle reads |
| [B254](#b254--an-edit-in-the-same-second-as-a-new-upload-never-arrives) | An edit in the same second as a new upload never arrives |
| [B457](#b457--show-older-works-once-on-a-busy-day-and-no-filter-shows-copies) | Show Older works once on a busy day, and no filter shows copies |
| [B253](#b253--the-app-shows-the-sign-in-page-when-the-keyring-is-locked) | The app shows the sign-in page when the keyring is locked |
| [B252](#b252--computers-sharing-a-device-overwrite-each-others-profile) | Computers sharing a device overwrite each other's profile |
| [B251](#b251--two-computers-can-make-the-same-conflict-copy-name) | Two computers can make the same conflict copy name |
| [B458](#b458--the-sync-page-does-not-show-the-queued-changes-when-it-opens) | The Sync page does not show the queued changes when it opens |
| [B250](#b250--a-revision-made-during-a-mirror-download-never-arrives) | A revision made during a mirror download never arrives |
| [B249](#b249--a-mirror-edit-replaces-a-revision-another-computer-made-since) | A mirror edit replaces a revision another computer made since |
| [B248](#b248--a-joining-mirror-takes-a-same-size-file-for-the-same-file) | A joining mirror takes a same-size file for the same file |
| [B247](#b247--tray-status-lines-are-not-translated) | Tray status lines are not translated |
| [B246](#b246--signing-in-with-a-locked-keyring-freezes-the-app-window) | Signing in with a locked keyring freezes the app window |
| [B245](#b245--any-child-of-the-daemon-can-answer-the-watchdog-for-it) | Any child of the daemon can answer the watchdog for it |
| [B459](#b459--start-on-login-shows-as-on-when-the-system-refused-it) | Start on login shows as on when the system refused it |
| [B244](#b244--photos-without-a-sidecar-or-a-dated-name-are-filed-under-the-upload-day) | Photos without a sidecar or a dated name are filed under the upload day |
| [B243](#b243--a-hung-mount-freezes-the-app-when-a-file-is-opened) | A hung mount freezes the app when a file is opened |
| [B242](#b242--opening-a-large-photo-freezes-the-app) | Opening a large photo freezes the app |
| [B241](#b241--every-closed-photo-viewer-stays-in-memory-with-its-photo) | Every closed photo viewer stays in memory with its photo |
| [B240](#b240--pdfs-mount-can-be-core-dumped-with-the-keys-in-memory) | pdfs mount can be core-dumped with the keys in memory |
| [B239](#b239----wait-reports-success-for-imports-and-re-dates-that-failed) | --wait reports success for imports and re-dates that failed |
| [B460](#b460--shared-by-me-says-nothing-is-shared-when-it-could-not-be-read) | "Shared by me" says nothing is shared when it could not be read |
| [B238](#b238--draining-a-large-offline-batch-is-quadratic-in-its-size) | Draining a large offline batch is quadratic in its size |
| [B237](#b237--every-reconnect-resends-refused-uploads-all-in-the-same-second) | Every reconnect resends refused uploads, all in the same second |
| [B236](#b236--imported-re-dated-and-app-uploaded-photos-have-no-thumbnail) | Imported, re-dated and app-uploaded photos have no thumbnail |
| [B461](#b461--removing-duplicates-can-trash-the-favorite-and-keep-the-plain-copy) | Removing duplicates can trash the favorite and keep the plain copy |
| [B235](#b235--scanning-a-large-takeout-folder-takes-half-a-minute) | Scanning a large Takeout folder takes half a minute |
| [B234](#b234--any-folder-can-become-a-sync-root-the-home-folder-included) | Any folder can become a sync root, the home folder included |
| [B463](#b463--the-slideshow-cuts-every-video-after-five-seconds) | The slideshow cuts every video after five seconds |
| [B233](#b233--signing-out-leaves-the-session-valid-on-proton) | Signing out leaves the session valid on Proton |
| [B232](#b232--names-with--or--show-as-empty-rows-or-are-drawn-as-markup) | Names with & or < show as empty rows or are drawn as markup |
| [B231](#b231--a-large-upload-under-a-low-upload-limit-never-finishes) | A large upload under a low upload limit never finishes |
| [B230](#b230--a-create-queued-offline-adopts-another-devices-file-of-the-same-name) | A create queued offline adopts another device's file of the same name |
| [B464](#b464--a-photo-without-a-position-is-shown-at-nan-nan) | A photo without a position is shown at NaN, NaN |
| [B229](#b229--a-queued-write-can-be-lost-to-a-power-cut-after-close-returned) | A queued write can be lost to a power cut after close returned |
| [B228](#b228--a-gap-filled-write-whose-upload-answer-was-lost-becomes-a-conflict-copy-of-itself) | A gap-filled write whose upload answer was lost becomes a conflict copy of itself |
| [B227](#b227--reading-a-file-open-for-writing-downloads-on-the-dispatch-loop) | Reading a file open for writing downloads on the dispatch loop |
| [B465](#b465--next-jumps-to-the-newest-photos-after-looking-at-a-raw) | Next jumps to the newest photos after looking at a RAW |
| [B226](#b226--thumbnails-of-portrait-phone-photos-lie-on-their-side) | Thumbnails of portrait phone photos lie on their side |
| [B225](#b225--a-takeout-photo-without-a-sidecar-takes-a-siblings-name-and-date) | A Takeout photo without a sidecar takes a sibling's name and date |
| [B224](#b224--fallocate-zero-ranges-are-undone-and-collapse-ranges-corrupt-the-file) | `fallocate` zero ranges are undone and collapse ranges corrupt the file |
| [B223](#b223--a-damaged-config-file-is-replaced-with-defaults-on-the-next-settings-change) | A damaged config file is replaced with defaults on the next settings change |
| [B222](#b222--a-full-disk-at-close-is-reported-to-nobody-and-fsync-on-a-read-only-file-fails) | A full disk at close is reported to nobody, and `fsync` on a read-only file fails |
| [B221](#b221--a-cold-listing-holds-the-global-lock-across-a-database-transaction) | A cold listing holds the global lock across a database transaction |
| [B220](#b220--thumbnails-on-a-stalled-link-hold-up-every-other-request) | Thumbnails on a stalled link hold up every other request |
| [B219](#b219--listing-a-shared-folder-freezes-the-whole-mount-on-a-slow-link) | Listing a shared folder freezes the whole mount on a slow link |
| [B218](#b218--pdfs-diagnose-freezes-the-mount-while-it-checks-the-database) | `pdfs diagnose` freezes the mount while it checks the database |
| [B217](#b217--the-search-indexes-grow-to-many-times-their-size-and-slow-search-down) | The search indexes grow to many times their size and slow search down |
| [B216](#b216--a-damaged-database-is-rebuilt-without-the-writes-still-queued-in-it) | A damaged database is rebuilt without the writes still queued in it |
| [B215](#b215--a-remote-name-holding--or--becomes-a-path-outside-the-sync-folder) | A remote name holding `/` or `..` becomes a path outside the sync folder |
| [B214](#b214--deleting-a-mirror-folder-here-trashes-another-devices-new-files-in-it) | Deleting a mirror folder here trashes another device's new files in it |
| [B466](#b466--a-drive-gallery-jumps-to-its-top-each-time-more-photos-load) | A Drive gallery jumps to its top each time more photos load |
| [B213](#b213--a-file-edited-during-a-mirror-pass-is-deleted-because-drive-deleted-it-earlier) | A file edited during a mirror pass is deleted because Drive deleted it earlier |
| [B212](#b212--a-node-on-drive-that-cannot-be-decrypted-is-deleted-from-the-mirror) | A node on Drive that cannot be decrypted is deleted from the mirror |
| [B211](#b211--a-folder-deleted-on-drive-takes-unsynced-local-files-with-it) | A folder deleted on Drive takes unsynced local files with it |
| [B210](#b210--after-a-password-reset-the-mount-retries-missing-key-forever) | After a password reset, the mount retries "missing key" forever |
| [B467](#b467--a-copy-of-a-photo-that-fails-leaves-half-a-photo) | A copy of a photo that fails leaves half a photo |
| [B209](#b209--a-blocked-sign-in-says-the-app-version-is-no-longer-supported) | A blocked sign-in says the app version is no longer supported |
| [B208](#b208--a-file-landing-while-its-folder-is-pinned-is-kept-but-not-available-offline) | A file landing while its folder is pinned is kept but not available offline |
| [B207](#b207--a-move-between-locations-goes-ahead-under-a-file-opened-just-after-its-create-landed) | A move between locations goes ahead under a file opened just after its create landed |
| [B206](#b206--an-upgrade-leaves-the-old-daemon-running-and-nothing-says-so) | An upgrade leaves the old daemon running, and nothing says so |
| [B468](#b468--the-photo-timeline-loses-its-place-when-the-library-changes) | The photo timeline loses its place when the library changes |
| [B205](#b205--a-photo-upload-the-sdk-refuses-says-youre-offline) | A photo upload the SDK refuses says "You're offline" |
| [B204](#b204--a-write-over-a-partial-edit-whose-base-was-never-read-fails-with-eio) | A write over a partial edit whose base was never read fails with `EIO` |
| [B203](#b203--pdfs-unlock-leaves-a-running-daemon-a-spent-refresh-token) | `pdfs unlock` leaves a running daemon a spent refresh token |
| [B202](#b202--a-refused-session-shows-as-offline-forever-and-nothing-says-to-sign-in-again) | A refused session shows as offline forever, and nothing says to sign in again |
| [B469](#b469--the-search-hits-give-way-to-the-folder-while-the-query-stays) | The search hits give way to the folder while the query stays |
| [B201](#b201--after-signing-in-again-the-old-daemon-puts-its-spent-tokens-back) | After signing in again, the old daemon puts its spent tokens back |
| [B200](#b200--offline-with-changes-queued-the-daemon-keeps-several-cores-busy) | Offline with changes queued, the daemon keeps several cores busy |
| [B198](#b198--switching-to-online-only-deletes-local-files-that-never-reached-drive) | Switching to online-only deletes local files that never reached Drive |
| [B471](#b471--a-new-sort-order-does-nothing-to-search-hits) | A new sort order does nothing to search hits |
| [B197](#b197--switching-to-online-only-trashes-synced-files-that-became-ignored) | Switching to online-only trashes synced files that became ignored |
| [B196](#b196--one-unreadable-folder-stops-the-whole-synced-folder-from-syncing) | One unreadable folder stops the whole synced folder from syncing |
| [B195](#b195--the-app-crashes-when-proton-asks-for-a-captcha-on-secureblue) | The app crashes when Proton asks for a CAPTCHA on secureblue |
| [B472](#b472--a-search-hit-in-a-folder-kept-offline-offers-to-be-made-online-only) | A search hit in a folder kept offline offers to be made online only |
| [B193](#b193--deleting-a-file-whose-create-failed-can-trash-a-file-of-the-users-on-drive) | Deleting a file whose create failed can trash a file of the user's on Drive |
| [B191](#b191--a-file-deleted-after-its-create-failed-and-was-written-again-can-stay-on-drive) | A file deleted after its create failed and was written again can stay on Drive |
| [B190](#b190--a-file-saved-just-before-the-daemon-stops-can-keep-its-old-content-on-drive) | A file saved just before the daemon stops can keep its old content on Drive |
| [B474](#b474--a-role-change-that-drive-refuses-stays-on-screen-as-if-it-was-made) | A role change that Drive refuses stays on screen as if it was made |
| [B189](#b189--a-change-that-failed-on-a-short-outage-waits-out-its-retry-long-after-the-link-is-back) | A change that failed on a short outage waits out its retry long after the link is back |
| [B188](#b188--a-restart-can-leave-a-queued-write-retrying-forever-on-a-file-deleted-while-open) | A restart can leave a queued write retrying forever on a file deleted while open |
| [B475](#b475--closed-share-and-versions-dialogs-stay-in-memory) | Closed Share and Versions dialogs stay in memory |
| [B187](#b187--an-uploaded-file-can-leave-a-copy-of-itself-in-the-cache-until-the-next-start) | An uploaded file can leave a copy of itself in the cache until the next start |
| [B186](#b186--a-file-deleted-offline-while-open-fails-a-partial-write-with-inputoutput-error) | A file deleted offline while open fails a partial write with "Input/output error" |
| [B185](#b185--a-new-file-written-again-just-as-it-starts-uploading-waits-out-a-retry) | A new file written again just as it starts uploading waits out a retry |
| [B184](#b184--a-file-renamed-after-its-create-lost-its-answer-stays-on-drive-under-its-old-name) | A file renamed after its create lost its answer stays on Drive under its old name |
| [B183](#b183--a-file-deleted-after-a-restart-stays-on-drive-when-its-create-lost-its-answer) | A file deleted after a restart stays on Drive when its create lost its answer |
| [B182](#b182--a-write-after-a-restart-over-a-create-never-read-back-lands-as-a-conflict-copy) | A write after a restart over a create never read back lands as a conflict copy |
| [B179](#b179--a-file-read-just-as-its-create-lands-reads-empty) | A file read just as its create lands reads empty |
| [B178](#b178--trashing-a-folder-while-sync-is-paused-keeps-a-create-in-it-as-a-trash) | Trashing a folder while sync is paused keeps a create in it as a trash |
| [B177](#b177--a-folder-listed-just-as-its-create-lands-answers-inputoutput-error) | A folder listed just as its create lands answers "Input/output error" |
| [B176](#b176--a-write-closed-just-as-its-files-create-lands-is-dropped) | A write closed just as its file's create lands is dropped |
| [B175](#b175--a-file-replaced-by-a-rename-just-as-its-create-lands-stays-on-drive) | A file replaced by a rename just as its create lands stays on Drive |
| [B174](#b174--a-file-renamed-just-as-its-create-lands-is-refused-with-permission-denied) | A file renamed just as its create lands is refused with "Permission denied" |
| [B173](#b173--a-file-deleted-just-as-its-create-lands-stays-on-drive) | A file deleted just as its create lands stays on Drive |
| [B172](#b172--a-file-renamed-while-its-upload-is-read-back-shows-its-old-name) | A file renamed while its upload is read back shows its old name |
| [B171](#b171--a-file-deleted-while-its-upload-fails-stays-on-drive-for-the-uploads-backoff) | A file deleted while its upload fails stays on Drive for the upload's backoff |
| [B170](#b170--a-write-opened-as-an-upload-lands-fails-the-next-write-with-eio) | A write opened as an upload lands fails the next write with `EIO` |
| [B165](#b165--a-stop-waits-on-a-stuck-thread-until-systemd-kills-the-daemon) | A stop waits on a stuck thread until systemd kills the daemon |
| [B159](#b159--a-write-right-after-a-restart-fails-with-resource-temporarily-unavailable) | A write right after a restart fails with "Resource temporarily unavailable" |
| [B158](#b158--a-file-renamed-twice-in-a-row-ends-up-under-the-first-name-again) | A file renamed twice in a row ends up under the first name, again |
| [B157](#b157--a-second-write-to-a-file-whose-upload-was-not-read-back-fails-with-eio) | A second write to a file whose upload was not read back fails with `EIO` |
| [B156](#b156--a-file-written-again-after-its-create-lost-its-answer-lands-as-a-conflict-copy) | A file written again after its create lost its answer lands as a conflict copy |
| [B155](#b155--a-write-whose-upload-lost-its-answer-lands-as-a-conflict-copy-of-itself) | A write whose upload lost its answer lands as a conflict copy of itself |
| [B154](#b154--a-file-made-under-the-name-of-a-create-on-the-wire-lands-as-a-conflict-copy) | A file made under the name of a create on the wire lands as a conflict copy |
| [B153](#b153--an-op-waiting-for-a-name-sat-out-its-backoff-after-the-name-was-free) | An op waiting for a name sat out its backoff after the name was free |
| [B152](#b152--a-rename-made-as-its-create-landed-was-undone-in-the-tree) | A rename made as its create landed was undone in the tree |
| [B151](#b151--a-file-deleted-after-its-create-lost-its-answer-stays-on-drive) | A file deleted after its create lost its answer stays on Drive |
| [B476](#b476--a-large-file-is-reported-as-failed-while-it-still-downloads) | A large file is reported as failed while it still downloads |
| [B150](#b150--a-conflict-copy-whose-folder-is-gone-retries-forever) | A conflict copy whose folder is gone retries forever |
| [B149](#b149--pdfs-rename-or-pdfs-move-right-after-a-rename-through-the-mount-is-undone) | `pdfs rename` or `pdfs move` right after a rename through the mount is undone |
| [B148](#b148--a-folder-pinned-before-it-has-reached-drive-loses-its-pin) | A folder pinned before it has reached Drive loses its pin |
| [B147](#b147--a-new-file-made-under-a-name-just-renamed-away-can-share-the-first-files-node) | A new file made under a name just renamed away can share the first file's node |
| [B146](#b146--a-file-renamed-just-as-its-upload-lands-can-go-back-to-its-old-name) | A file renamed just as its upload lands can go back to its old name |
| [B477](#b477--drive-is-asked-about-a-file-that-is-not-uploaded-yet) | Drive is asked about a file that is not uploaded yet |
| [B145](#b145--renaming-a-just-made-download-to-its-final-name-can-fail-with-device-or-resource-busy) | Renaming a just-made download to its final name can fail with "Device or resource busy" |
| [B144](#b144--a-rename-can-land-under-a-conflict-name-although-its-target-was-freed) | A rename can land under a conflict name although its target was freed |
| [B143](#b143--a-write-to-a-file-whose-create-landed-as-the-link-went-down-lands-as-a-conflict-copy) | A write to a file whose create landed as the link went down lands as a conflict copy |
| [B142](#b142--renaming-a-new-file-as-its-upload-lands-can-fail-with-device-or-resource-busy) | Renaming a new file as its upload lands can fail with "Device or resource busy" |
| [B141](#b141--a-file-renamed-twice-in-a-row-can-end-up-under-the-first-name) | A file renamed twice in a row can end up under the first name |
| [B140](#b140--files-in-a-folder-that-lands-as-the-daemon-stops-are-gone-after-a-restart) | Files in a folder that lands as the daemon stops are gone after a restart |
| [B478](#b478--saving-an-old-version-ignores-the-download-limit) | Saving an old version ignores the download limit |
| [B139](#b139--a-file-closed-while-its-first-upload-lands-keeps-its-last-write-in-staging) | A file closed while its first upload lands keeps its last write in staging |
| [B138](#b138--a-file-created-where-another-is-leaving-lands-as-a-conflict-copy) | A file created where another is leaving lands as a conflict copy |
| [B137](#b137--a-queued-change-can-be-deleted-by-an-older-one-landing) | A queued change can be deleted by an older one landing |
| [B136](#b136--a-file-renamed-while-its-first-upload-is-on-the-wire-goes-back-to-its-old-name) | A file renamed while its first upload is on the wire goes back to its old name |
| [B135](#b135--a-file-just-moved-is-sometimes-not-found-by-its-new-path) | A file just moved is sometimes not found by its new path |
| [B131](#b131--a-write-to-a-file-whose-create-could-not-be-read-back-lands-as-a-conflict-copy) | A write to a file whose create could not be read back lands as a conflict copy |
| [B124](#b124--after-a-replacing-rename-fails-the-file-it-was-replacing-is-gone-from-the-mount) | After a replacing rename fails, the file it was replacing is gone from the mount |
| [B123](#b123--a-second-write-open-on-a-file-just-written-fails-with-eio) | A second write open on a file just written fails with `EIO` |
| [B122](#b122--a-rename-across-folders-fails-with-eio-when-the-source-folder-holds-the-new-name) | A rename across folders fails with `EIO` when the source folder holds the new name |
| [B120](#b120--a-file-queued-in-a-folder-that-has-just-landed-is-put-off-by-five-seconds) | A file queued in a folder that has just landed is put off by five seconds |
| [B118](#b118--creating-a-file-or-folder-through-the-mount-can-fail-with-enoent-although-it-was-made) | Creating a file or folder through the mount can fail with `ENOENT` although it was made |
| [B112](#b112--folders-shared-by-the-same-person-disappear-from-shared-with-me) | Folders shared by the same person disappear from Shared with me |
| [B110](#b110--a-read-that-settles-a-provisional-size-deadlocks-on-its-own-page-lock) | A read that settles a provisional size deadlocks on its own page lock |
| [B483](#b483--half-a-street-map-tile-stays-in-the-cache-as-a-hole-in-the-map) | Half a street map tile stays in the cache as a hole in the map |
| [B109](#b109--a-re-listing-shrinks-a-file-that-is-open-for-writing-and-sqlite-reads-it-as-malformed) | A re-listing shrinks a file that is open for writing, and SQLite reads it as malformed |
| [B108](#b108--a-file-deleted-during-a-mirror-pass-puts-the-sync-folder-in-error) | A file deleted during a mirror pass puts the sync folder in `error` |
| [B107](#b107--one-read-on-a-stalled-connection-hangs-the-reading-program-for-half-an-hour) | One read on a stalled connection hangs the reading program for half an hour |
| [B106](#b106--saving-over-a-file-that-was-just-read-fails-with-already-exists) | Saving over a file that was just read fails with "already exists" |
| [B105](#b105--a-file-deleted-while-its-upload-is-in-flight-comes-back-as-a-conflict-copy) | A file deleted while its upload is in flight comes back as a conflict copy |
| [B104](#b104--reading-a-file-that-was-replaced-by-a-rename-fails-with-eio) | Reading a file that was replaced by a rename fails with `EIO` |
| [B484](#b484--tiles-of-the-other-map-stay-after-switching-between-the-online-and-the-offline-map) | Tiles of the other map stay after switching between the online and the offline map |
| [B103](#b103--one-stuck-trash-refresh-freezes-the-trash-listing-until-the-daemon-restarts) | One stuck trash refresh freezes the trash listing until the daemon restarts |
| [B99](#b99--conflict-copies-in-synced-folders-are-logged-again-on-every-start-and-shown-as-resolved) | Conflict copies in synced folders are logged again on every start and shown as "Resolved" |
| [B485](#b485--ctrlf-leaves-the-sign-in-page-while-signed-out) | Ctrl+F leaves the sign-in page while signed out |
| [B97](#b97--photo-refreshes-stack-up-on-the-control-socket-and-shutdown-turns-the-resolve-pass-into-a-burst-of-undecryptable-photo-warnings) | Photo refreshes stack up on the control socket, and shutdown turns the resolve pass into a burst of "undecryptable photo" warnings |
| [B96](#b96--staged-bytes-that-name-no-node-are-never-retired-and-are-re-announced-on-every-boot) | Staged bytes that name no node are never retired, and are re-announced on every boot |
| [B93](#b93--a-photo-whose-node-would-not-resolve-lost-its-name-and-with-it-its-tab-and-its-group) | A photo whose node would not resolve lost its name, and with it its tab and its group |
| [B486](#b486--similar-photos-are-never-shown-while-a-photo-has-no-thumbnail-on-drive) | Similar photos are never shown while a photo has no thumbnail on Drive |
| [B487](#b487--a-file-removed-with-pdfs-rm-right-after-its-upload-is-listed-again) | A file removed with `pdfs rm` right after its upload is listed again |
| [B488](#b488--a-file-deleted-here-and-restored-on-another-device-stays-missing) | A file deleted here and restored on another device stays missing |
| [B489](#b489--a-file-moved-with-pdfs-move-into-a-folder-just-made-disappears-for-a-while) | A file moved with `pdfs move` into a folder just made disappears for a while |
| [B490](#b490--the-favorites-and-not-in-an-album-filters-of-photos-do-nothing) | The favorites and "not in an album" filters of Photos do nothing |
| [B491](#b491--the-photo-timeline-jumps-to-the-top-when-a-photo-is-selected) | The photo timeline jumps to the top when a photo is selected |
| [B492](#b492--a-click-on-a-selected-photo-ends-the-app) | A click on a selected photo ends the app |
| [B92](#b92--refreshing-the-gallery-reported-resource-temporarily-unavailable) | Refreshing the gallery reported "Resource temporarily unavailable" |
| [B90](#b90--the-local-file-indexer-walks-into-foreign-fuse-mounts-and-a-dead-one-makes-the-daemon-unkillable) | The local-file indexer walks into foreign FUSE mounts, and a dead one makes the daemon unkillable |
| [B85](#b85--the-read-path-assumes-4-mib-blocks-some-revisions-do-not-have-them) | The read path assumes 4 MiB blocks; some revisions do not have them |
| [B83](#b83--an-access-deferred-op-retries-forever-and-is-reported-as-an-ordinary-queued-upload) | An access-deferred op retries forever and is reported as an ordinary queued upload |
| [B82](#b82--a-parent_uid-cycle-hangs-the-daemon-on-any-short-search) | A `parent_uid` cycle hangs the daemon on any short search |
| [B81](#b81--prompt-labels-every-drive-hit-my-files-including-device-folders) | Prompt labels every Drive hit "My files", including device folders |
| [B62](#b62--debian-artifact-omits-required-service-and-autostart-units-high-19) | Debian artifact omits required service and autostart units (HIGH-19) |
| [B61](#b61--rotated-single-use-credentials-can-be-lost-high-18) | Rotated single-use credentials can be lost (HIGH-18) |
| [B60](#b60--config-writes-are-non-atomic-and-parse-errors-are-overwritten-high-17) | Config writes are non-atomic and parse errors are overwritten (HIGH-17) |
| [B59](#b59--private-state-permission-enforcement-fails-open-high-16) | Private state permission enforcement fails open (HIGH-16) |
| [B58](#b58--control-socket-has-unbounded-frames-and-connections-high-15) | Control socket has unbounded frames and connections (HIGH-15) |
| [B57](#b57--event-cursor-can-advance-past-unapplied-state-high-14) | Event cursor can advance past unapplied state (HIGH-14) |
| [B42](#b42--local-delete-failure-is-recorded-as-sync-success-high-12) | Local delete failure is recorded as sync success (HIGH-12) |
| [B38](#b38--sync-task-panic-could-authorize-destructive-mode-switch-high-08) | Sync task panic could authorize destructive mode switch (HIGH-08) |
| [B37](#b37--failed-remote-trash-removed-the-local-dentry-crit-04) | Failed remote trash removed the local dentry (CRIT-04) |
| [B34](#b34--writable-posix-exposure-of-read-only-shared-folders-med-07) | Writable POSIX exposure of read-only shared folders (MED-07) |
| [B30](#b30--sqlite-write-lock--mutex-contention-under-heavy-drain-med-03) | SQLite write lock & mutex contention under heavy drain (MED-03) |
| [B28](#b28--unhandled-disk-exhaustion-enospc-in-cache--scratch-store-med-01) | Unhandled disk exhaustion (`ENOSPC`) in cache & scratch store (MED-01) |
| [B27](#b27--orphaned-write-revision-bricking-offline-sync-queue-high-07) | Orphaned write revision bricking offline sync queue (HIGH-07) |
| [B22](#b22--synchronous-block_on-inside-mutex-guard-high-02) | Synchronous `block_on` inside mutex guard (HIGH-02) |
| [B19](#b19--remote-folder-trashing-on-mode-switch-failure-crit-02) | Remote folder trashing on mode switch failure (CRIT-02) |
| [B14](#b14--provisional-ciphertext-sizes-make-rsync-read-short-and-abort-the-file) | Provisional (ciphertext) sizes make rsync read short and abort the file |
| [B13](#b13--rename-over-an-existing-destination-fails-instead-of-replacing-it) | `rename` over an existing destination fails instead of replacing it |
| [B10](#b10--glib-critical-when-the-launcher-closes-over-an-in-flight-open) | GLib critical when the launcher closes over an in-flight open |

### Won't fix, not a bug, closed

| Entry | Title | What is left |
|---|---|---|
| [B89](#b89--the-recorded-sdk-dependency-is-three-minor-versions-out-of-date-in-the-working-memory) | The recorded SDK dependency is three minor versions out of date in the working memory | Closed: the file it described no longer exists |
| [B87](#b87--a-revisions-block-geometry-is-learned-a-read-too-late) | A revision's block geometry is learned a read too late | Won't fix: a bounded cost, accepted |
| [B36](#b36--unicode-normalization-discrepancy-nfc-vs-nfd-low-01) | Unicode normalization discrepancy (NFC vs NFD) (LOW-01) | Won't fix: NFC and NFD names stay distinct |
| [B31](#b31--unimplemented-special-files--attribute-modifications-med-04) | Unimplemented special files & attribute modifications (MED-04) | Not a bug: by design |
| [B15](#b15--an-empty-but-listed-folder-and-duplicated-folder-uids) | An empty-but-`listed` folder, and duplicated folder uids | Closed: the report was retracted; the side findings cannot be checked without the database of 2026-07-20 |
| [B3](#b3--activity-log-timestamps-written-in-seconds-read-as-milliseconds) | ~~Activity log timestamps written in seconds, read as milliseconds~~ | Not a bug: investigator error |
| [B2](#b2--the-reported-mkv-went-to-trash-the-repro-vanished-entirely) | The reported .mkv went to trash, the repro vanished entirely | Closed: cannot be attributed without the database of 2026-07-19; a trash from the mount is now logged |

### Fixed

| Entry | Title |
|---|---|
| [B448](#b448--a-photo-that-is-a-favorite-already-cannot-be-marked-as-one) | A photo that is a favorite already cannot be marked as one |
| [B449](#b449--pdfs-sync-flush-shows-nothing-while-it-waits) | pdfs sync flush shows nothing while it waits |
| [B453](#b453--a-file-name-can-send-codes-to-the-terminal) | A file name can send codes to the terminal |
| [B452](#b452--tab-in-bash-can-put-a-command-from-a-file-name-on-the-command-line) | Tab in bash can put a command from a file name on the command line |
| [B382](#b382--a-restore-on-a-new-computer-syncs-what-the-old-one-left-out) | A restore on a new computer syncs what the old one left out |
| [B419](#b419--a-file-renamed-and-deleted-as-it-lands-makes-the-next-one-a-conflict-copy) | A file renamed and deleted as it lands makes the next one a conflict copy |
| [B48](#b48--successful-unlink-can-reappear-from-a-stale-remote-listing) | Successful unlink can reappear from a stale remote listing |
| [B88](#b88--pdfs-pin-rename-move-delete-and-sharing-still-cannot-name-a-path-under-a-secondary-mount) | `pdfs pin`, `rename`, `move`, `delete` and sharing still cannot name a path under a secondary mount |
| [B80](#b80--29-of-the-account-is-absent-from-the-search-index) | 29% of the account is absent from the search index |
| [B86](#b86--an-on-demand-mount-serves-a-listing-that-predates-the-mirror-engines-own-uploads) | An on-demand mount serves a listing that predates the mirror engine's own uploads |
| [B94](#b94--a-parked-create-has-no-exit-but-the-rename-so-an-abandoned-one-is-stuck-forever) | A parked create has no exit but the rename, so an abandoned one is stuck forever |
| [B95](#b95--a-real-indextmp-is-treated-as-a-browser-tempfile-and-parked-forever) | A real `index.tmp` is treated as a browser tempfile and parked forever |
| [B98](#b98--a-superseded-upload-spins-its-drain-thread-forever-and-shows-as-uploading-at-0-bytes) | A superseded upload spins its drain thread forever and shows as "Uploading" at 0 bytes |
| [B100](#b100--a-freshly-copied-file-reads-as-eio-or-53-bytes-too-big) | A freshly copied file reads as `EIO` or 53 bytes too big |
| [B101](#b101--a-shrunk-file-written-past-its-end-gets-old-bytes-back-or-fails-with-eio-a-write-during-a-creates-upload-is-lost) | A shrunk file written past its end gets old bytes back, or fails with `EIO`; a write during a create's upload is lost |
| [B102](#b102--removing-a-folder-leaves-the-queued-uploads-of-the-files-inside-it) | Removing a folder leaves the queued uploads of the files inside it |
| [B111](#b111--renaming-a-file-back-right-after-renaming-it-fails-with-eio) | Renaming a file back right after renaming it fails with EIO |
| [B121](#b121--a-move-right-after-a-rename-fails-with-eio-and-a-rename-across-folders-takes-seconds) | A move right after a rename fails with `EIO`, and a rename across folders takes seconds |
| [B320](#b320--a-write-after-one-whose-answer-was-lost-was-a-conflict-copy-of-the-users-own-file) | A write after one whose answer was lost was a conflict copy of the user's own file |
| [B386](#b386--a-crash-during-a-rename-over-a-file-loses-that-file) | A crash during a rename over a file loses that file |
| [B391](#b391--a-synced-folder-never-follows-a-file-that-became-a-folder) | A synced folder never follows a file that became a folder |
| [B404](#b404--two-files-that-swap-names-offline-end-with-a-conflict-name) | Two files that swap names offline end with a conflict name |
| [B412](#b412--a-folder-moved-offline-into-a-new-one-of-its-name-forks-it) | A folder moved offline into a new one of its name forks it |
| [B416](#b416--a-synced-folder-deleted-here-comes-back-from-the-trash-empty) | A synced folder deleted here comes back from the trash empty |
| [B424](#b424--a-file-moved-into-a-folder-and-back-out-is-deleted-with-the-folder) | A file moved into a folder and back out is deleted with the folder |
| [B8](#b8--no-way-to-complete-a-captcha-so-a-gated-sign-in-is-unrecoverable) | No way to complete a CAPTCHA, so a gated sign-in is unrecoverable |
| [B259](#b259--the-sync-engine-can-die-or-hang-and-nothing-shows-it-until-a-restart) | The sync engine can die or hang, and nothing shows it until a restart |
| [B395](#b395--an-on-demand-folder-stays-dead-after-the-daemon-was-killed) | An on-demand folder stays dead after the daemon was killed |
| [B379](#b379--a-lookup-compares-the-name-with-every-file-of-the-folder) | A lookup compares the name with every file of the folder |
| [B376](#b376--read-ahead-never-grows-past-two-blocks) | Read-ahead never grows past two blocks |
| [B375](#b375--reading-files-from-the-mount-ignores-the-download-limit) | Reading files from the mount ignores the download limit |
| [B357](#b357--a-new-file-that-is-written-slowly-is-uploaded-twice) | A new file that is written slowly is uploaded twice |
| [B328](#b328--a-file-in-a-freshly-listed-large-folder-read-back-with-zeros-after-its-end) | A file in a freshly listed large folder read back with zeros after its end |
| [B327](#b327--listing-a-shared-folder-after-its-owner-renamed-something-in-it-panicked) | Listing a shared folder after its owner renamed something in it panicked |
| [B309](#b309--a-file-renamed-while-its-create-was-read-back-went-back-to-its-old-name) | A file renamed while its create was read back went back to its old name |
| [B295](#b295--a-resize-the-scratch-file-refused-still-succeeded) | A resize the scratch file refused still succeeded |
| [B438](#b438--systemd-kills-the-client-after-its-folder-was-unmounted-from-outside) | systemd kills the client after its folder was unmounted from outside |
| [B293](#b293--a-large-trash-never-lists-and-empty-trash-never-empties-it) | A large trash never lists, and Empty Trash never empties it |
| [B292](#b292--two-programs-changing-settings-at-once-lose-one-of-the-changes) | Two programs changing settings at once lose one of the changes |
| [B290](#b290--reopening-the-database-right-after-closing-it-can-be-refused-as-another-daemon) | Reopening the database right after closing it can be refused as another daemon |
| [B276](#b276--a-stop-can-end-with-a-panic-in-a-thread-the-stop-never-waited-for) | A stop can end with a panic in a thread the stop never waited for |
| [B258](#b258--journalctl--p-warning-shows-nothing-whatever-the-daemon-logged) | `journalctl -p warning` shows nothing, whatever the daemon logged |
| [B256](#b256--pdfs-copy-right-after-a-save-copies-the-old-version) | `pdfs copy` right after a save copies the old version |
| [B255](#b255--a-synced-folder-whose-files-are-all-gone-here-is-stuck-for-good) | A synced folder whose files are all gone here is stuck for good |
| [B194](#b194--on-a-fresh-install-the-tray-exits-and-the-takeout-page-cannot-remember-its-archives) | On a fresh install the tray exits and the Takeout page cannot remember its archives |
| [B192](#b192--a-new-file-closed-empty-reaches-drive-only-half-a-minute-later) | A new file closed empty reaches Drive only half a minute later |
| [B181](#b181--the-app-shows-a-queued-edit-kept-as-a-conflict-copy-in-english) | The app shows a queued edit kept as a conflict copy in English |
| [B180](#b180--a-stop-waits-10-s-for-a-drain-worker-that-slept-through-it) | A stop waits 10 s for a drain worker that slept through it |
| [B169](#b169--a-stop-lets-a-mirror-pass-go-on-until-the-runtime-ends-under-it) | A stop lets a mirror pass go on until the runtime ends under it |
| [B168](#b168--a-file-removed-with-its-folder-while-uploading-is-sent-again-to-the-root) | A file removed with its folder while uploading is sent again, to the root |
| [B167](#b167--the-mount-takes-seconds-to-come-up-on-a-large-drive) | The mount takes seconds to come up on a large Drive |
| [B166](#b166--a-folder-drops-or-empties-a-file-whose-create-lands-while-it-is-listed) | A folder drops or empties a file whose create lands while it is listed |
| [B164](#b164--a-folder-lists-a-new-file-twice-while-its-create-lands) | A folder lists a new file twice while its create lands |
| [B163](#b163--a-file-read-right-after-its-create-landed-is-empty) | A file read right after its create landed is empty |
| [B162](#b162--a-folder-removed-and-made-again-at-once-loses-what-goes-into-it) | A folder removed and made again at once loses what goes into it |
| [B161](#b161--a-file-moved-while-it-was-being-created-shows-up-under-its-old-name) | A file moved while it was being created shows up under its old name |
| [B160](#b160--a-new-folder-reaches-drive-only-half-a-minute-later) | A new folder reaches Drive only half a minute later |
| [B133](#b133--a-file-deleted-while-its-upload-is-in-flight-can-still-come-back-as-a-recovered-copy) | A file deleted while its upload is in flight can still come back as a recovered copy |
| [B132](#b132--a-folder-whose-mkdir-is-still-queued-is-gone-after-a-restart) | A folder whose mkdir is still queued is gone after a restart |
| [B130](#b130--a-read-of-a-file-that-a-remote-change-invalidates-can-hang-the-daemon) | A read of a file that a remote change invalidates can hang the daemon |
| [B129](#b129--a-file-deleted-or-replaced-while-its-create-is-on-the-wire-stays-on-drive) | A file deleted or replaced while its create is on the wire stays on Drive |
| [B128](#b128--a-file-created-offline-over-one-deleted-offline-can-be-lost) | A file created offline over one deleted offline can be lost |
| [B127](#b127--a-file-created-offline-lands-twice-when-the-answer-to-its-upload-is-lost) | A file created offline lands twice when the answer to its upload is lost |
| [B126](#b126--a-file-created-offline-under-a-name-an-offline-rename-freed-lands-as-a-conflict-copy) | A file created offline under a name an offline rename freed lands as a conflict copy |
| [B125](#b125--a-folder-made-offline-fails-with-eio-once-its-listing-is-invalidated) | A folder made offline fails with `EIO` once its listing is invalidated |
| [B119](#b119--reading-a-file-just-written-through-the-mount-needs-the-network) | Reading a file just written through the mount needs the network |
| [B117](#b117--an-upload-queued-for-a-file-pdfs-move-moved-is-listed-by-its-raw-id-and-put-off-once) | An upload queued for a file `pdfs move` moved is listed by its raw id and put off once |
| [B116](#b116--trashing-a-folder-keeps-the-queued-creates-in-its-subfolders) | Trashing a folder keeps the queued creates in its subfolders |
| [B115](#b115--pdfs-ls-shows-a-files-encrypted-size) | `pdfs ls` shows a file's encrypted size |
| [B114](#b114--a-name-pdfs-rm-or-pdfs-rename-took-away-still-resolves-for-up-to-30-seconds) | A name `pdfs rm` or `pdfs rename` took away still resolves for up to 30 seconds |
| [B113](#b113--a-new-file-moved-before-its-upload-drains-lands-as-a-conflict-copy-of-itself) | A new file moved before its upload drains lands as a conflict copy of itself |
| [B84](#b84--a-block-read-that-comes-back-short-truncates-the-file-silently) | A block read that comes back short truncates the file, silently |
| [B79](#b79--every-write-in-an-on-demand-device-folder-mount-fails-eacces) | Every write in an on-demand device-folder mount fails EACCES |
| [B78](#b78--profile-backup-fails-cannot-create-file-at-the-root-of-a-device) | Profile backup fails: Cannot create file at the root of a device |
| [B75](#b75--network-work-on-fusers-single-dispatch-thread-freezes-the-whole-mount) | Network work on fuser's single dispatch thread freezes the whole mount |
| [B74](#b74--a-drained-create-never-reaches-a-sync-folder-mounts-inode-space-so-the-file-reads-as-empty) | A drained create never reaches a sync-folder mount's inode space, so the file reads as empty |
| [B73](#b73--unimplemented-fuse-handlers-log-a-warn-per-probe) | Unimplemented FUSE handlers log a WARN per probe |
| [B72](#b72--pdfs-trash-never-returns) | `pdfs trash` never returns |
| [B70](#b70--browser-in-flight-temp-files-uploaded-and-conflict-forked-on-the-on-demand-mount) | Browser in-flight temp files uploaded and conflict-forked on the on-demand mount |
| [B69](#b69--spurious-sync-conflict-copies-from-mtime-keyed-revision-identity-b16b25-root-fix) | Spurious `(sync-conflict)` copies from mtime-keyed revision identity (B16/B25 root fix) |
| [B68](#b68--profile-backup-cannot-be-written-to-the-device-root) | Profile backup cannot be written to the device root |
| [B63](#b63--release-version-identity-is-inconsistent-and-unenforced-high-20) | Release version identity is inconsistent and unenforced (HIGH-20) |
| [B55](#b55--incomplete-local-scans-are-interpreted-as-deletions-crit-11) | Incomplete local scans are interpreted as deletions (CRIT-11) |
| [B54](#b54--total-wipe-guard-does-not-protect-a-one-entry-baseline-crit-10) | Total-wipe guard does not protect a one-entry baseline (CRIT-10) |
| [B53](#b53--superseding-a-pending-operation-is-not-transactional-crit-09) | Superseding a pending operation is not transactional (CRIT-09) |
| [B52](#b52--staged-write-publication-is-not-crash-safe-crit-08) | Staged-write publication is not crash-safe (CRIT-08) |
| [B51](#b51--scratch-sidecar-does-not-establish-a-durable-recovery-record-crit-07) | Scratch sidecar does not establish a durable recovery record (CRIT-07) |
| [B50](#b50--failed-orphan-staging-deletes-the-sole-scratch-copy-crit-06) | Failed orphan staging deletes the sole scratch copy (CRIT-06) |
| [B49](#b49--failed-conflict-preservation-still-overwrites-the-local-file-crit-05) | Failed conflict preservation still overwrites the local file (CRIT-05) |
| [B47](#b47--fuse-accepts-path-components-longer-than-name_max) | FUSE accepts path components longer than NAME_MAX |
| [B46](#b46--combined-cross-directory-move-and-rename-can-fail-out-of-date) | Combined cross-directory move and rename can fail out of date |
| [B45](#b45--truncate-after-a-queued-rewrite-corrupts-or-returns-eio) | Truncate after a queued rewrite corrupts or returns EIO |
| [B44](#b44--fuse-background-workers-have-no-coordinated-shutdown-med-10) | FUSE background workers have no coordinated shutdown (MED-10) |
| [B43](#b43--fuse-directory-cookies-are-not-stable-med-09) | FUSE directory cookies are not stable (MED-09) |
| [B41](#b41--sync-folder-removal-races-active-reconciliation-high-11) | Sync folder removal races active reconciliation (HIGH-11) |
| [B40](#b40--sync-upload-can-stream-torn-live-content-high-10) | Sync upload can stream torn live content (HIGH-10) |
| [B39](#b39--sync-download-can-overwrite-a-concurrent-local-edit-high-09) | Sync download can overwrite a concurrent local edit (HIGH-09) |
| [B35](#b35--ipc-unix-socket-creation-permission-race-med-08) | IPC Unix socket creation permission race (MED-08) |
| [B33](#b33--lack-of-partial-transfer-resumption--head-of-line-queue-blocking-med-06) | Lack of partial transfer resumption & head-of-line queue blocking (MED-06) |
| [B32](#b32--race-condition-in-concurrent-handle-release-and-open-med-05) | Race condition in concurrent handle release and open (MED-05) |
| [B29](#b29--missing-fuse-forget-method--memory-leak-med-02) | Missing FUSE `forget` method / memory leak (MED-02) |
| [B26](#b26--broken-open-unlinked-file-semantics-high-06) | Broken open-unlinked file semantics (HIGH-06) |
| [B25](#b25--weak-conflict-baseline-detection-mtime-size-high-05) | Weak conflict baseline detection `(mtime, size)` (HIGH-05) |
| [B24](#b24--directory-hierarchy-loop-in-rename-high-04) | Directory hierarchy loop in `rename` (HIGH-04) |
| [B23](#b23--un-fsynced-scratch-wipe-on-daemon-restart-high-03) | Un-fsynced scratch wipe on daemon restart (HIGH-03) |
| [B21](#b21--untracked-hole-punching-in-fallocate-high-01) | Untracked hole punching in `fallocate` (HIGH-01) |
| [B20](#b20--un-fsynced-temp-file-atomic-rename-in-content-cache-crit-03) | Un-fsynced temp file atomic rename in content cache (CRIT-03) |
| [B18](#b18--subtree-erasure-via-posix-unlink--rmdir-crit-01) | Subtree erasure via POSIX `unlink` / `rmdir` (CRIT-01) |
| [B17](#b17--fuse-mount-lock-contention-missing-next_attempt_at-in-db-enqueue-and-ioctl-enotty-fix) | FUSE mount lock contention, missing next_attempt_at in DB enqueue, and ioctl ENOTTY fix |
| [B16](#b16--aria2c-preallocation--rapid-sequential-writes-trigger-false-self-conflict-copies) | aria2c preallocation / rapid sequential writes trigger false self-conflict copies |
| [B12](#b12--cold-enumeration-is-slow-per-entry-and-goes-superlinear-past-500) | Cold enumeration is slow per entry, and goes superlinear past ~500 |
| [B11](#b11--a-file-moved-while-its-create-is-still-queued-reads-as-empty) | A file moved while its create is still queued reads as empty |
| [B9](#b9--enter-did-not-open-the-selected-result-in-the-launcher) | Enter did not open the selected result in the launcher |
| [B7](#b7--renamed-directory-reads-as-missing-until-the-entry-ttl-expires) | Renamed directory reads as missing until the entry TTL expires |
| [B6](#b6--daemon-sets-no-file-modes-controlsock-is-an-unguarded-authority) | Daemon sets no file modes: `control.sock` is an unguarded authority |
| [B5](#b5--ls--l-costs-a-network-round-trip-per-file-thumbnail-xattr-probes) | `ls -l` costs a network round trip per file (thumbnail xattr probes) |
| [B4](#b4--invalidate_listing-silently-skipped-non-resident-folders) | `invalidate_listing` silently skipped non-resident folders |
| [B1](#b1--fuse-rename-loses-the-file-data-loss) | FUSE rename loses the file (data loss) |

### Acceptance harness

| Entry | Title |
|---|---|
| [T1](#t1--managed-acceptance-raced-daemon-startup) | Managed acceptance raced daemon startup |
| [T2](#t2--acceptance-cleanup-raced-queued-namespace-replay) | Acceptance cleanup raced queued namespace replay |
| [T3](#t3--mode-matrix-preservation-check-raced-mirror-restoration) | Mode-matrix preservation check raced mirror restoration |
| [T4](#t4--successful-managed-cleanup-left-its-own-sentinel-behind) | Successful managed cleanup left its own sentinel behind |

## Entries

Newest first.

### B493 — A new file under a name a rename on its way gave away lands as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2027-01-01, CI on #513, `a_daemon_killed_as_drive_makes_a_change_loses_nothing`, profile `kill-once` seed 6.
#513 changes only the CLI and the search prompt
**Where:** `Db::has_pending_move_from` and `Db::wake_ops_waiting_for` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Rename `d` to `b.txt`. Before Drive's answer arrives, move `b.txt` to `x/d` and make a new `b.txt`. The new file
lands as `b (sync-conflict …).txt`. Its content is right.

**Cause.** What B440 left. A rename on the wire keeps its row, and the move after it is a row of its own, which learns where the
file is when the first one is done (B326). Until then the move knew only the name from before both, `d`, and only the first
row knew that `b.txt` was sent. Neither alone says that `b.txt` will be free again, so the new file took the name for
another device's.

**Fix.** A name also counts as held while a rename sent with it has another one of the same file behind it that takes the
file on from there.

**Test:** `sim::daemon::tests::a_new_file_waits_for_the_name_a_rename_on_the_wire_gave_away` and
`db::tests::a_name_a_rename_on_the_wire_was_sent_with_is_held_for_the_rename_behind_it`. Both fail without the fix.

---

### B427 — A folder read right after a change shows it as it was before

**Status:** Fixed (unverified)
**Found:** 2026-12-26, `a_daemon_killed_as_drive_makes_a_change_loses_nothing` seed 57266, once in about a thousand
random runs
**Where:** `Listings::fetch` in `crates/pdfs-vfs/src/listings.rs`

**Repro:** Make a folder, wait until it is on Drive, and restart the daemon at once. While Drive's listing is still from before,
the folder is missing, and saving a file into it fails with ENOENT. The same without a restart, when the folder above is refreshed:
a file or folder just made or moved in is missing, one renamed has its old name, one moved out is still there. After
a restart, a file just deleted is back. It stays so until the folder is read again.

**Cause.** Drive can answer a listing as it was some seconds before a change it has already confirmed. What is still
queued is laid over the listing, but a landed change is no longer queued. Only a new revision was remembered after that
(B334), and a deleted file until the daemon stopped.

**Fix.** The database remembers for a minute where each landed create, rename, move and trash put its node, and where it was
before (table `landed_place`, schema 56). A listing that shows a node at the place before gets the new one, and a
node that is missing from it is added from its row. A node listed at any other place, or without a row, was changed by
someone else since, and is left as Drive lists it. A folder shared with the account is still shown as Drive lists it.

**Test:** `a_folder_read_behind_our_own_changes_shows_them`, `a_restart_behind_our_own_changes_shows_them` and
`a_change_elsewhere_right_after_our_own_is_shown` in `sim::daemon::tests`;
`a_node_changed_elsewhere_since_is_left_as_drive_lists_it` in `listings.rs`.

---

### B414 — A slow start of ffmpeg turns video thumbnails off

**Status:** Fixed (unverified)
**Found:** 2026-12-25, reading the thumbnail code
**Where:** `ffmpeg_available` in `crates/pdfs-fuse/src/photos.rs`

**Repro:** Have the first `ffmpeg -version` take more than five seconds, as on a computer busy with signing in. No video
gets a thumbnail until the daemon is restarted, and the log says that ffmpeg is not installed.

**Cause.** The daemon asks once and keeps the answer, and no answer in time counted as no ffmpeg.

**Fix.** Only a clear answer is kept. Without one the next video asks again.

**Test:** `photos::thumb_tests::a_slow_ffmpeg_is_not_taken_for_a_missing_one`.

---

### B442 — The control socket spins when the daemon is out of file descriptors

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading the accept loop
**Where:** `run_control_socket` in `crates/pdfs-fuse/src/control.rs`

**Repro:** The daemon has as many files open as it may, and the app or `pdfs` connects to it.

**Cause.** An accept that fails for want of a file descriptor (`EMFILE`) leaves the connection in the queue. The loop logged it and
accepted again at once, which failed again at once. Until something closed a file, that took a whole processor core and wrote
to the journal as fast as it could.

**Fix.** The loop waits a second after an accept that failed. A stop ends the wait.

**Test:** `control::tests::a_failed_accept_is_followed_by_a_pause`, which fails without the fix.

---

### B413 — A thumbnail just made is made again

**Status:** Fixed (unverified)
**Found:** 2026-12-25, simulation `a_video_thumbnail_downloads_a_small_part_of_the_video` on a busy computer: it
downloaded 49 and 67 MiB where 33 are enough
**Where:** `spawn_generate_thumbs` in `crates/pdfs-fuse/src/photos/thumbs.rs`

**Repro:** Open a folder of videos in the app on a busy computer. Now and then 16 MiB of a video are downloaded
twice for one thumbnail.

**Cause.** The app asks for the thumbnails of a folder until all are there. Each request looked in the cache first and
marked the missing files as being worked on after that. A thumbnail stored, and its mark removed, between the two
steps read as missing with nobody working on it.

**Fix.** The file is marked first, and the cache looked at again after that. Whoever makes a thumbnail stores it before
the mark goes, so one of the two is always seen.

**Test:** `photos::thumbs::tests::a_thumbnail_made_since_the_caller_looked_is_not_made_again`.

---

### B417 — What is written while a conflict copy is made is lost

**Status:** Fixed (unverified)
**Found:** 2026-12-25, reading the mirror engine
**Where:** `preserve_conflict_copy` in `crates/pdfs-sync/src/mirror/local.rs`

**Repro:** Edit a synced file here and on another computer, and keep it open here in a program that goes on
writing while the conflict copy is made. What it writes from then on is in neither file.

**Cause.** The conflict copy was a copy: the file was read into a new one and then removed. A write after the
read, or through a handle still open, went to the removed file.

**Fix.** The file itself is moved to the conflict name, so an open handle follows it. The name is taken first
with an empty placeholder, so an earlier conflict copy is never replaced.

**Test:** `mirror::tests::a_write_after_the_conflict_copy_is_made_lands_in_it`.

---

### B428 — Offline, a file with a partial edit in the queue cannot be changed again

**Status:** Fixed (unverified)
**Found:** 2026-12-26, `three_clients_one_writer_each` seed 707887, once in about a thousand random runs
**Where:** `Files::install_writer` in `crates/pdfs-vfs/src/files.rs`, `Drain::queue_truncate` in
`crates/pdfs-vfs/src/drain/commit.rs`

**Repro:** Write a few bytes into a file this computer has never read, and go offline before that is sent. Save the file again,
or write into it: after half a minute it fails with `EIO`, even when the save replaces all of it. `truncate` fails at once,
and online too.

**Cause.** The queued edit has only the bytes that were written. The rest is on Drive. A write open read the rest first, which
B204 left as the case that fails offline, and a truncate refused such an edit.

**Fix.** A write handle already tells written bytes from those still on Drive. It now takes both from the queued edit, and so
does a truncate. Neither needs the network. The rest is read when a program asks for it, or before the upload.

**Test:** `a_partial_write_over_bytes_never_read_takes_more_changes_offline` in `sim::daemon::tests`;
`a_write_open_over_a_partial_queued_edit_keeps_its_gaps` in `files.rs`.

---

### B416 — A synced folder deleted here comes back from the trash empty

**Status:** Fixed (verified 2026-12-27: "regression B416" passed in a synced folder on the account run).
**Found:** 2026-12-25, reading the mirror engine
**Where:** `Syncer::trash_remote_dirs` in `crates/pdfs-sync/src/mirror/reconcile.rs`, now `mirror/trash.rs`

**Repro:** Delete a folder with files in it from a synced folder. Drive's trash then holds each file on its
own and the folder, empty. Restoring the folder brings nothing back.

**Cause.** Every deleted path was trashed by itself, one request each, files first and folders last. A large
folder was as many requests as it had files. And what had been moved away and back while the pass looked at
Drive was trashed as well, and uploaded again as new.

**Fix.** A folder that is gone with all that is in it is trashed as one item, and what goes to the trash is sent
up to 100 at a time. The checks of B389 are made before that, for up to 100 files in one request. A folder that
holds something that stays on Drive stays too, and only what was deleted in it goes. Right before the request the
engine looks at the disk again and leaves alone what is back.

**Test:** `sim::daemon::tests::a_mirror_folder_deleted_here_is_one_item_in_the_trash`,
`a_mirror_folder_back_before_its_trash_stays_on_drive`, and the unit tests in `mirror/trash.rs`.

---

### B429 — The Takeout import leaves out a photo with the name and size of another

**Status:** Fixed (unverified)
**Found:** 2026-12-26, reading the import code
**Where:** `plan` in `crates/pdfs-fuse/src/photos/takeout.rs`

**Repro:** Import a Google Photos export with two different photos that have the same name and exactly the same size, such as
two called `DSC_0001` in a format without compression, from two cameras or from one that started its numbering over. Only the first
is uploaded. The report counts one photo found and none left out.

**Cause.** Google puts a full copy of a photo in each of its albums, and the import takes files of one name and size for copies
of the same photo.

**Fix.** Files of one name and size are now compared by the checksum in the archive's directory too, which needs no photo to
be read. Importing the same archives again brings in what was left out.

**Test:** `photos::takeout::tests::two_photos_of_one_name_and_size_are_both_uploaded`.

---

### B415 — A file saved while a folder goes online-only is deleted

**Status:** Fixed (unverified)
**Found:** 2026-12-25, reading the switch
**Where:** `crates/pdfs-fuse/src/devices.rs`, `Core::apply_sync_folder_mode`; `evict_mirror_tree` in
`crates/pdfs-sync/src/mirror/local.rs`

**Repro:** Switch a synced folder to **Online only** on a slow link, and save a new file in it while the
switch waits on Drive. The file is gone, and was never on Drive.

**Cause.** The switch checked that all of the folder was on Drive (B198), then asked Drive for the folder,
and then deleted everything in it, whatever was there by then.

**Fix.** Drive is asked first. The local copy is then deleted path by path: only what the last sync recorded,
and a file only if it is still as it was synced, which is looked at right before it is deleted. If anything
stays, the switch stops there and says what, instead of mounting over it. Switching back to **Mirror**
uploads it.

**Test:** `sim::daemon::tests::a_file_saved_during_the_switch_to_on_demand_is_kept`,
`mirror::tests::an_eviction_deletes_only_what_is_on_drive` and
`an_eviction_empties_a_folder_that_is_all_on_drive`.

---

### B425 — A file deleted while it uploads is read back from Drive before it is trashed

**Status:** Fixed (unverified)
**Found:** 2026-12-26, `three_clients_one_writer_each` seeds 877303 and 924903: the queue was not empty in time
**Where:** `run_authorized_drain` in `crates/pdfs-vfs/src/drain/queue.rs`, `Db::finish_create` in
`crates/pdfs-store/src/db/ops.rs`

**Repro:** Save a new file and delete it before Drive has answered the upload. Lose the trash that is sent once it has. The
trash is sent again seven seconds later instead of two, and a new folder or file of that name waits as long.

**Cause.** Before a change is sent, the tree says whether its node may be written to. A file deleted before its create was
answered never had a row under its real uid. The retry took that for a row that was lost: it read the node from
Drive, gave the deleted file a row, and waited five seconds to ask again.

**Fix.** The trash names the folder Drive made the file in, and that folder answers for a node with no row, as it does for the
create itself.

**Test:** `sim::daemon::tests::a_file_deleted_as_it_is_sent_gets_no_row_from_its_retried_trash` and
`drain::tests::a_folder_answers_for_the_trash_of_a_node_never_in_the_tree`.

---

### B422 — A new revision whose size was not read back cannot be opened for writing offline

**Status:** Fixed (unverified)
**Found:** 2026-12-26, looping the simulation `one_client_on_a_slow_link` (seed 354): 1 failure
that 24 replays did not repeat. Writing over a file uploaded moments earlier answered
`Input/output error`, and the log said "could not settle the size of the base for a write open".
**Where:** `Drain::refresh_after_upload` in `crates/pdfs-vfs/src/drain/revision.rs`

**Repro:**
`sim::daemon::tests::a_revision_listed_before_it_is_read_back_opens_for_writing_offline`.

**Cause.** B367, for a new revision of a file in place of a new file. After an upload the file is
read back. When the link went down before that, the tree kept the revision before. The next listing
had the new one, without a size, and `State::keep_revision_mtime` keeps a known size only for the
same revision. The size was dropped, and with the link down again an open for writing failed.

**Fix.** The upload already answers with the revision it sealed. When it cannot be read back, the
tree's node gets that revision with the size and digest sent (`Drain::stamp_as_sent`), and the
revision is recorded as this mount's own. The node keeps its time, which the cached content is
under. A node that a newer write or another device's revision has changed meanwhile is left alone.

---

### B430 — Correcting a photo's date loses its place, its video and some of its albums

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading the photo code
**Where:** `redate_one` in `crates/pdfs-fuse/src/photos/redate.rs`

**Repro:** Run `pdfs redate-photos` on a photo that has a location on Drive, is the still of a live photo, or is in an album not
opened on this computer. The new copy has no location, no live photo mark and no video, and is not in that album. The original is in the
trash, and the video is left without its photo.

**Cause.** The date of a photo cannot be changed on Drive, so the photo is uploaded again. Only the favorite mark came along, and the
albums this computer had read. An album that refused the new copy was only logged, and the original was trashed all the same.

**Fix.** Drive is asked for the photo first, and the new copy gets its location, size, tags and albums. The files that belong to it,
such as a live photo's video, are uploaded with it. The originals go to the trash only when all of that is done. If
a step fails, the unfinished copy does, and the photo stays as it was.

**Test:** `a_re_dated_photo_keeps_all_but_its_date`, `a_photo_its_album_refuses_is_left_as_it_was` and
`a_video_re_dated_alone_stays_with_its_photo` in `photos::redate::tests`.

---

### B421 — A new file waiting for a deleted one's name kept that one on Drive

**Status:** Fixed (unverified)
**Found:** 2026-12-26, CI, `a_daemon_killed_as_drive_makes_a_change_loses_nothing` seed 10
**Where:** `Drain::drain_local_node` in `crates/pdfs-vfs/src/drain/create.rs`, `Drain::withdrawn_twin_in` in
`crates/pdfs-vfs/src/drain/trash.rs`, `Db::wake_ops_waiting_for` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Save a new file `d` and lose Drive's answer. Rename it to `e.md`, save another `d`, and delete `e.md`. The
deleted file stayed on Drive as `d`, and the new one landed as `d (sync-conflict …)`.

**Cause.** The new `d` rightly waits for the trash of the first one. Two things went wrong meanwhile:

- An upload that waits for a name is woken when nothing holds the name any more. That check looked at the trash's own
  name, `e.md`, and not at the one the file was sent under. The upload was due again at once, and was tried about a
  thousand times a second: 1,716 times in the CI run.
- Each try counted as on the wire before it found that it had to wait. The trash leaves a file alone that another upload
  on the wire may be making (B331), so it took its own file for the new one's, and the create for one that never landed.

**Fix.** The wake-up looks at every name the trash holds. An upload counts as on the wire only once it does not have to
wait. A trash that meets another upload of the name waits for its answer, where it used to be done.

**Test:** `sim::daemon::tests::a_new_file_waits_for_the_deleted_one_an_unanswered_create_left_under_its_name`,
`db::tests::a_create_is_not_woken_for_a_name_a_withdrawn_one_was_sent_under`.

---

### B420 — A kill as a file is deleted while it lands brings its first content back

**Status:** Fixed (unverified)
**Found:** 2026-12-26, by repeating `a_daemon_killed_as_drive_makes_a_change_loses_nothing` seed 10: 1 of 80 runs failed
**Where:** `Db::delete_ops_for_uid` in `crates/pdfs-store/src/db/ops.rs`, `Namespace::trash_child` in
`crates/pdfs-vfs/src/namespace.rs`

**Repro:** Save a new file, change it, and delete it at the moment its first upload is confirmed. Kill the daemon right
then. After the next start the file is there with the content of its first save, and nothing is queued.

**Cause.** For a file not on Drive yet, a delete drops what is queued for it. When the upload had just been confirmed,
Drive had the file after all, and the delete queued a trash in a second step. A kill between the two lost the queued saves
and the delete. The first step also dropped a queued rename, so the trash no longer knew the name the file has on Drive
(B318).

**Fix.** Nothing is dropped for a file that has landed. Its trash is queued and everything else dropped in one transaction,
as for any other file on Drive.

**Test:** `db::tests::a_delete_of_a_create_that_landed_drops_its_ops_with_its_trash`.

---

### B426 — A deleted file comes back when Drive finishes its upload late

**Status:** Fixed (unverified)
**Found:** 2026-12-26, acceptance run on `main` at `914f80c1`, case "a daemon killed at any moment loses nothing that was
synced", once in five runs of it
**Where:** `Drain::sent_create_unlisted` in `crates/pdfs-vfs/src/drain/trash.rs`

**Repro:** Save a new file, then delete it or replace it, and save another under its name. Kill the daemon while it sends the
first one, and start it again at once. Now and then Drive ends with the deleted file under the name and the new one
as a conflict copy. No bytes are lost, but the name shows the old ones. A file renamed instead of deleted can end up
on Drive twice, under the old and the new name.

**Cause.** Drive goes on with a request whose sender is gone. In the run, the new daemon looked for the file a second after
the kill. It was not listed and its name was free, so the daemon took it for never made and was done with it. Then
Drive made it. A link that drops during an upload can do the same without a kill.

**Fix.** For ten seconds after an upload went unanswered, or after a start with one still queued, a free name no longer
means that the file was never made. The trash, or the retry under the new name, looks again every two seconds until
then. Only a new file of the same name waits with it. A create
that Drive refused does not count. Small uploads took 5.6 s at most in the run.

**Test:** `a_deleted_file_whose_create_lands_late_does_not_come_back`,
`a_deleted_file_whose_create_lands_after_a_restart_does_not_come_back` and
`a_renamed_file_whose_create_lands_late_is_there_once` in `sim::daemon::tests`. The fake Drive can now make a file after the
daemon that sent it is gone. `a_renamed_file_does_not_wait_for_a_create_drive_refused` covers the refusal: at first, one in
the first seconds of a run counted as unanswered.

---

### B424 — A file moved into a folder and back out is deleted with the folder

**Status:** Fixed (verified 2026-12-27: "regression B424" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-12-26, `a_killed_daemon_loses_nothing_on_a_slow_link` seed 302852. No kill is needed
**Where:** `drop_doomed_ops` and `MOVES_ACROSS_FOLDER` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Move a file into a folder, edit it, move it back out and delete the folder, all before Drive has answered the
first move. The file is in the trash on Drive, inside the folder, and without the edit. Its row here stays, so the
mount lists a file it cannot read.

**Cause.** Three gaps.

- The first move is on the wire, so the second one is queued behind it. Deleting the folder drops what is queued for the
  files in it, and took the first move for a sign that the file is there. The second move and the edit went.
- The folder's trash waits for the moves out of it. The second move says it starts where Drive had the file, which is not
  the folder as long as the first move is unanswered. Nothing held the trash back.
- When the first move's answer is lost, the second takes its place, and nothing said that Drive may have made the first.

The first gap also dropped the move of a file deleted with its new folder. The file stayed where it was on Drive.

**Fix.** A move into the folder no longer decides that the file is in it. The trash also waits for the moves into the folder. A
move notes where it is sent, as a create does, and the one that takes its place keeps the note until one of them lands.

**Test:** `sim::daemon::tests::a_file_moved_back_out_of_a_folder_is_not_deleted_with_it`, with a late and a lost answer, and
the db tests `deleting_a_folder_keeps_what_is_queued_for_a_file_moved_back_out`,
`a_move_out_that_replaces_an_unanswered_move_in_holds_the_folder` and
`a_move_into_a_deleted_folder_lands_before_the_folder_goes`.

---

### B423 — A file deleted and made again around a restart gets a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-26, `a_killed_daemon_loses_nothing_on_a_slow_link` seed 1, once in several runs on a busy machine
**Where:** `Drain::create_local_node` and `Drain::adoptable_twin` in `crates/pdfs-vfs/src/drain/create.rs`

**Repro:** Delete a file and save a new one under its name. Lose the answer to the new one's upload, and start the daemon
again within a moment. Drive ends with the new file and a conflict copy with the same content. Nothing is lost.

**Cause.** The retry finds the name taken and looks in the folder's listing for the file its first attempt made. Drive's
listing is a moment behind, and still shows the deleted file under the name. A daemon that runs on knows that it
deleted that one, but one just started does not, and took it for another device's.

**Fix.** Drive's refusal says which file has the name (`ConflictLinkID`), and the retry looks at that one. If Drive cannot
show it yet, the retry waits, for a minute at most. The listing is used only when the refusal names nothing.

**Test:** `sim::daemon::tests::a_create_retried_while_the_file_before_it_is_still_listed_is_not_a_conflict`. The fake Drive
now names the file too, as Drive does.

---

### B419 — A file renamed and deleted as it lands makes the next one a conflict copy

**Status:** Fixed, checked on 2026-12-30 by the acceptance case "regression B419" on a live account
**Found:** 2026-12-26, 2 of 160 runs of
`sim::daemon::tests::a_file_made_under_the_name_a_deleted_file_still_has_on_drive_is_not_a_conflict`
**Where:** `Db::delete_ops_for_uid` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Create `a.txt`, rename it to `b.txt` and delete it just as its upload is answered. Make a new `a.txt` before the
delete is sent. It is on Drive as `a (sync-conflict …).txt`.

**Cause.** The delete still had the uid the file was made under here, and dropped every op of the file before it queued
the trash. The rename not yet sent was one of them, and only that knew that the file is `a.txt` on Drive. The trash held
`b.txt`, so the new file did not wait for it.

**Fix.** The ops of a file whose create has landed are left to the trash, which takes its names from them.

**Test:** `sim::daemon::tests::a_file_renamed_and_deleted_as_it_lands_holds_its_name_on_drive`,
`db::tests::a_delete_by_the_stand_in_leaves_what_is_queued_for_the_landed_node`.

---

### B418 — Two new files become one on Drive after a lost answer

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, seed 37
**Where:** `Drain::adoptable_twin` in `crates/pdfs-vfs/src/drain/create.rs`

**Repro:** Create an empty `b.txt` and lose Drive's answer. Move it into a new folder as `z/d`, and make a new `b.txt`. In
some runs only `z/d` is on Drive, with the bytes of the new `b.txt`. The mount shows both files.

**Cause.** Both creates looked for the file an unanswered attempt had made, and found the same one. Each checked that the
other was not on the wire, and that the tree did not know the file as another's. The tree knows that only once the first
one is done, so in between both took it.

**Fix.** An op that takes over a file on Drive claims it until the attempt ends, and only one can. The trash of a deleted
file that looks for what its create made does the same.

**Test:** `sim::daemon::tests::two_new_files_do_not_take_over_the_same_node`.

---

### B412 — A folder moved offline into a new one of its name forks it

**Status:** Fixed (verified 2026-12-27: "regression B412" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 5175
**Where:** `Drain::free_name` in `crates/pdfs-vfs/src/drain/rename.rs`

**Repro:** Offline, rename the folder `y` to `tmp`, make a new `y`, move `tmp` into it as `y/old`, and go online. The
new folder is on Drive as `y (sync-conflict …)`.

**Cause.** The new folder waits for the old one to free the name, and the old one's move waits for the new folder to
be there. The wait ends after some tries, and the new folder took a conflict name.

**Fix.** The new folder then moves the old one to a conflict name for a moment, takes its name, and the old one's move
goes on from there.

**Test:** `sim::daemon::tests::a_folder_moves_into_a_new_one_of_its_name`.

---

### B411 — A file renamed just before a kill keeps its old name in the mount

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 4206
**Where:** `Db::enqueue_op` and `Db::rewrite_op_target` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Rename a file and kill the daemon at that moment. After the next start Drive gets the new name, and the mount shows
the old one until the folder is read from Drive again.

**Cause.** The rename was queued in one transaction and the file's new name written in a later one.

**Fix.** Both are written in one transaction.

**Test:** `db::tests::a_queued_rename_moves_the_row_with_it`.

---

### B431 — A debug build overflows its stack at start with a photos library

**Status:** Fixed (unverified)
**Found:** 2026-12-27, starting a debug build on a test account with a new profile
**Where:** `bounded` and `bounded_by` in `crates/pdfs-fuse/src/link.rs`

**Repro:** Start `pdfs daemon` from a debug build on an account with a photos library and no local state. It mounts, and
aborts seconds later with `thread 'tokio-rt-worker' has overflowed its stack`. A release build has room: 4.5.0 needs less than
384 KiB of the 2 MiB.

**Cause.** The SDK call that reads the photos root is a future of about 165 kB. Every wrapper around it held all of it and moved
it on the stack: 1.5 of the 2 MiB went to our seven frames above the SDK.

**Fix.** The two functions that every remote call goes through put the call in a box. What awaits it is then small, in a
release build too.

**Test:** `link::tests::a_large_call_does_not_make_what_awaits_it_large`.

---

### B473 — A debug build overflows its stack when it checks the galleries

**Status:** Fixed (unverified)
**Found:** 2026-12-31, running a debug build on a test account
**Where:** `Gallery::ensure_visibility` in `crates/pdfs-fuse/src/gallery.rs`

**Repro:** Start `pdfs daemon` from a debug build and run `pdfs albums`. The daemon aborts with `thread 'pdfs-control-conn'
has overflowed its stack`, or the same on a `tokio-rt-worker` a few seconds after the start. A release build has room: it ran
with 384 KiB of the 2 MiB.

**Cause.** As in B431, but this call does not go through `link::bounded`. The future that reads the gallery settings from
Drive is 58 kB, and all that awaits it held it and moved it on the stack: 0.7 of the 2 MiB in our frames. Most of the rest is
in `proton-gallery-app-rs`.

**Fix.** The call is put in a box where it is made.

**Test:** `gallery::tests::what_awaits_the_visibility_stays_small`. A debug build with it imported a Google Photos export on
a test account; without it, it aborted before the first answer.

---

### B410 — Files that took each other's names after lost answers leave conflict copies

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 4097
**Where:** `Drain::drain_local_node` in `crates/pdfs-vfs/src/drain/create.rs`

**Repro:** Save several new files and lose Drive's answers. Rename each to the name another one was sent with, and let the
queue run on a slow link.

**Cause.** Each upload waited for its new name before it looked for the file an earlier try had made. That held up whoever
wanted the name of that file. The wait ends after four tries, and the first in the chain then took a conflict name.
The one it met on the way did not recognise its own file and uploaded a second one.

**Fix.** An upload takes over what an earlier try made at once, and the rename behind it waits for the name. A change that
waits for a name is itself waited for, up to about a minute.

**Test:** `sim::daemon::tests::a_chain_of_files_sent_under_each_other_s_names_lands`.

---

### B409 — A file moved during an upload shows in two folders

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 2294
**Where:** `Core::ensure_children` in `crates/pdfs-fuse/src/listing.rs`

**Repro:** Save a new file and lose the connection before Drive's answer arrives. Move the file to another folder, and list
the first folder while the upload is made up for. The file stays in both.

**Cause.** The listing was read before Drive's file was known to be this one, and put in the tree after it. The check for that
looked only for files without an answer.

**Fix.** Such a listing is read again if it has a file that is in another folder by now.

**Test:** None of its own: it takes a listing to overlap the upload. The kill runs cover it.

---

### B408 — A file Drive made moments ago is taken for deleted after a restart

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 2171
**Where:** `Drain::fetch_settled` in `crates/pdfs-vfs/src/drain/create.rs`

**Repro:** Save a new file, rename it, and kill the daemon as the upload is confirmed. Start it at once.

**Cause.** Drive confirms an upload a moment before it lists the file. The daemon knows and waits, but the next one asked for
the file, was told that there is none, and dropped the rename. A queued save became a conflict copy the same way.

**Fix.** A file made less than 20 seconds ago that Drive does not know is asked for again.

**Test:** `sim::daemon::tests::a_file_drive_does_not_list_yet_is_not_taken_for_deleted`.

---

### B407 — A new file deleted just before a kill comes back empty

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 2202
**Where:** `Db::delete_ops_for_uid` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Make a file, delete it before it is uploaded, and kill the daemon at that moment. The file is back, empty, and is
never uploaded.

**Cause.** Its upload was dropped in one transaction and the file itself in a later one.

**Fix.** Both go in one transaction.

**Test:** `db::tests::a_queued_create_is_known_with_its_op`.

---

### B443 — A read fails when the connection is back before the read looks

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading the retry in the read path
**Where:** `Reads::read_range_remote` in `crates/pdfs-vfs/src/reads.rs`

**Repro:** Read a file that is not on this device, and let the connection drop for a moment. The program gets
`Input/output error` though the connection is back.

**Cause.** A read that fails for want of a connection is tried once more when the connection is back. Whether it failed for that was
asked of the mount after the fetch had ended: is it offline now? The probe that finds the connection again runs next to it. When it
was faster, the mount was online, and the read counted as one that Drive had refused.

**Fix.** The fetch already says why it failed. A read that lost the connection is tried once more, whatever the mount says by then.

**Test:** `reads::service_tests::a_read_is_tried_again_when_the_link_is_already_back`, which fails without the fix.
`a_read_refused_on_a_good_link_fails_at_once` checks that a refused read is still not repeated.

---

### B406 — A save is lost when the daemon is killed as the new file's upload is confirmed

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seeds 2292 and 3163
**Where:** `Recovery` in `crates/pdfs-fuse/src/recovery.rs`

**Repro:** Write a new file, and save or sync it again while its first upload is under way. Kill the daemon just after Drive
confirmed the upload, before the second save is queued.

**Cause.** The saved bytes are on the disk under the name the file had until Drive gave it one. The next start looked for a
file of that name, found none and only kept the bytes in the cache, with a warning in the log. The file had its
first content, here and on Drive.

**Fix.** The start looks up what the file became and queues the bytes for it. For bytes in `staging/` it has to tell a newer
save from the one that was just uploaded, so a landing upload now records which one it was.

**Test:** `sim::daemon::tests::a_synced_write_to_a_file_that_landed_is_uploaded_after_a_kill`,
`a_save_staged_as_its_file_landed_is_uploaded_after_a_kill`.

---

### B405 — A file moved out of a folder that is then deleted is stuck in the trash

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 2016
**Where:** `MOVES_OUT_OF_FOLDER` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Save a new file into a folder and lose the connection before Drive's answer arrives. Move the file out and delete
the folder.

**Cause.** The trash of a folder waits for the queued moves out of it. A file whose upload is not answered has no move queued,
only its upload, which now names the new place. Drive had the file in the folder, trashed it with the folder, and
refused to move it from then on.

**Fix.** The trash also waits for uploads that were sent into the folder and belong elsewhere by now.

**Test:** `sim::daemon::tests::a_folder_is_not_trashed_while_a_file_sent_into_it_is_unanswered`.

---

### B432 — Opening a photo or a shared file holds all of it in memory

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading the code that opens a photo
**Where:** `Photos::open_photo` in `crates/pdfs-fuse/src/photos/timeline.rs` and `Sharing::open_shared_file` in
`crates/pdfs-vfs/src/sharing.rs`

**Repro:** Open a long video in Photos, or a large file under Shared with me. The daemon grows by the size of the file until the
download is done.

**Cause.** Both downloaded into a buffer and stored that in the cache. The buffer was made as large as the file claims to be,
so a file that claims more than there is memory ended the daemon. Opening a file in My files has always gone to disk.

**Fix.** `ContentCache::store_written` lets the download write to a file on disk, and caches that file. All three go through it.

**Test:** `sim::daemon::tests::a_file_opens_whatever_size_it_claims`,
`cache::tests::written_content_is_cached_and_a_failed_write_is_not`.

---

### B404 — Two files that swap names offline end with a conflict name

**Status:** Fixed (verified 2026-12-27: "regression B404" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-12-26, kill runs with a single kill, slow link seed 2326
**Where:** `Drain::step_aside` in `crates/pdfs-vfs/src/drain/rename.rs`

**Repro:** Offline, swap the names of two files through a third name, and go online. Or move the last file out of a folder,
delete the folder, and give the file the folder's name.

**Cause.** The queue holds only the end state of each file, so each rename waits for the other to free its name. After four
tries one took a conflict name. In the second case the folder's trash waits for the file to leave, and the file for
the folder's name, for ever.

**Fix.** The rename that is waited for itself moves its file to a conflict name for a moment, and takes the wanted name once
it is free.

**Test:** `sim::daemon::tests::changes_that_wait_for_each_other_s_names_all_land`.

---

### B403 — A file whose upload was not answered gets a conflict copy after a restart

**Status:** Fixed (unverified)
**Found:** 2026-12-26, kill runs with a single kill, slow link seeds 2116 and 2284
**Where:** `State::new` in `crates/pdfs-vfs/src/tree.rs`, `Drain::name_is_held` in `crates/pdfs-vfs/src/drain.rs`

**Repro:** Save a new file and lose the connection after Drive made it and before its answer arrives. Then either list the
folder, rename the file and kill the daemon; or rename the file and give another one its first name.

**Cause.** In the first case the daemon forgot at its end which files it knew only from a listing (the limit B388 left), took
the file for another's and uploaded it again. In the second the rename of the other file found its name taken on
Drive by a file nothing was queued for, and took a conflict name.

**Fix.** A start works out again which listed files a waiting create may have made: those in the folder and under the name it
was sent with that were first heard of after the file was made here. And a rename waits for a create that was sent
under the name it wants, as a create already did.

**Test:** `sim::daemon::tests::a_listing_ahead_of_a_lost_answer_is_remembered_over_a_restart`,
`a_rename_waits_for_a_file_sent_under_the_name`.

---

### B402 — A mirror pass fails on a folder that became a file

**Status:** Fixed (unverified)
**Found:** 2026-12-26, `a_mirror_follows_a_path_that_changes_between_file_and_folder` in CI; three of
twelve runs on a busy machine
**Where:** `rewalk_local_tree` and `leave_out` in `crates/pdfs-sync/src/mirror/local.rs`

**Repro:** Change something in a synced folder's subfolder, then replace the subfolder with a file of its name before
the next pass. The pass ends with "Not a directory", the folder shows a sync error, and nothing is synced until the
next poll, two minutes later.

**Cause.** The watcher had marked the subfolder, and the pass read it again. A marked folder that is gone was passed
over, but one that is a file by now failed the pass.

**Fix.** Both are passed over. The listing of the folder above says what is there now.

**Test:** `mirror::tests::a_rewalk_follows_a_marked_folder_that_became_a_file`, and the simulation above.

---

### B401 — Windows: a kill as a folder is made later takes files off the PC

**Status:** Fixed (unverified)
**Found:** 2026-12-26, a kill run of the Windows client (`proton-drive-windows`)
**Where:** `Db::enqueue_new_node` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Make a folder and kill the host at once. Put a file into the folder after the next start. Once the file is
uploaded it disappears from the folder on the PC. It is still on Drive. Files other devices put into the folder do not
appear either.

**Cause.** A new folder counts as listed, since there is nothing in it. That was written after the operation that
makes the folder on Drive, so a kill in between lost it. Windows never lists such a folder again. A file in a folder
that is not listed counts as moved out of what Windows shows, and was removed. The daemon on Linux lists the folder
when it is opened.

**Fix.** Both are written in one transaction.

**Test:** `db::tests::a_folder_queued_for_creation_is_listed_and_empty`.

---

### B400 — A kill as a save is queued leaves a small file in the cache

**Status:** Fixed (unverified)
**Found:** 2026-12-26, a kill run in CI
**Where:** `ContentCache::discard_unfinished` in `crates/pdfs-store/src/cache.rs`

**Repro:** Kill the daemon as it writes the description of a save it is about to queue. `staging/….json.tmp` stays in
the cache folder for good. No content is lost: the save is still where it was before.

**Cause.** The next start removes unfinished copies and descriptions without bytes, but not a description that was
not finished itself.

**Fix.** It removes that too.

**Test:** `cache::tests::an_unaccompanied_staged_blob_survives_a_restart`.

---

### B399 — A kill as a file is made leaves an empty conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-26, a kill run of the Windows client (`proton-drive-windows`)
**Where:** `Drain::queue_local_node_authorized` in `crates/pdfs-vfs/src/drain/enqueue.rs`

**Repro:** Make a file, kill the daemon at that moment, start it, and make the file again. Drive gets the file, and an
empty `name (sync-conflict …)` beside it. On Windows the client itself makes the file again at the next start, so
once is enough.

**Cause.** The create was queued in one transaction, and the file's place in its folder was written in a later one.
Killed in between, the daemon started with a queued file that no folder showed. The next one of that name was
another file, and the two met on Drive.

**Fix.** Both are written in one transaction (`Db::enqueue_new_node`).

**Test:** `db::tests::a_queued_create_is_known_with_its_op`.

---

### B439 — A file changed while it is made available offline cannot be read offline

**Status:** Fixed (unverified)
**Found:** 2026-12-27, `a_file_kept_offline_stays_on_disk_through_changes_made_elsewhere` failed once in many runs
**Where:** `Core::pin` in `crates/pdfs-fuse/src/pins.rs`

**Repro:** Make a large file available offline, and save it on another device while it downloads. It is listed as available
offline, but opens only with a network. The same can happen to a file made available offline just as its upload finishes.

**Cause.** The file is downloaded first and marked as kept offline after that. The copy is stored under the time and size the
file had before the download, so after a change it counts as old. The check that downloads such files again runs when the change
comes in, and passes over a file that is not marked yet. A folder downloads a file again when it changed meanwhile, and one file
alone did not.

**Fix.** One file is downloaded the same way as those of a folder, and checked once more when it is marked.

**Test:** `sim::daemon::tests::a_file_changed_while_it_is_made_available_offline_reads_offline`, which fails without the fix.

---

### B433 — A crash of the app can save the password in a core dump

**Status:** Fixed (unverified)
**Found:** 2026-12-22, reading how each program is started
**Where:** `main` in `crates/pdfs-gui/src/app/main.rs`

**Repro:** Start `pdfs-app` where core dumps are on, and look at `Max core file size` in its `/proc/<pid>/limits`. It is not 0,
so a crash while someone signs in saves the password with the rest of the memory.

**Cause.** The app signs in by itself, and B240 left it out: a non-dumpable process hides its `/proc` entries from the desktop
portal, which needs them to see who is asking.

**Fix.** `forbid_core_files` sets the soft limit for core files to 0. The process stays dumpable, so the portal works as before.
systemd-coredump honours the limit and stores no core. Another process of the same user can still trace the app.

**Test:** `kernelkey::tests::the_core_limit_is_off_and_can_be_raised_by_a_child`.

---

### B444 — A deleted file lets go of a name an unanswered rename may have given it

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading what a delete makes of queued renames, after B440
**Where:** `Db::replace_ops_with_trash` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Rename `a` to `b`, and lose Drive's answer. Rename it to `c`, delete it, and make a new file `b`, before the queue has
sent the rest. The new file can land as a conflict copy.

**Cause.** On Drive the file may be `a`, `b` or `c` until its trash lands, and a new file of one of those names waits for that. The
trash took over the name on Drive and the one the queued rename was to give (B318, B358), but not those that earlier renames were sent
with, which the queued rename carries since B440. So nothing held `b`.

**Fix.** The trash takes over the names the rename was sent with too.

**Test:** `db::tests::a_trash_replacing_a_rename_holds_the_name_an_unanswered_one_was_sent_with`, which fails without the fix.

---

### B398 — A change queued as its file is deleted is tried for ever

**Status:** Fixed (unverified)
**Found:** 2026-12-26, a test of the Windows client that changes the same files from several threads
**Where:** `Db::complete_trash_op` in `crates/pdfs-store/src/db/nodes.rs`

**Repro:** Delete a file while its last save or a rename is being queued by another thread. On Windows the watch
queues saves while Windows announces deletes. The queue never becomes empty.

**Cause.** Deleting a file drops what is queued for it. A rename or an edit queued just after that stayed. Once the
trash had landed, the rename found the file in the trash and the edit found its staged bytes gone, at every try.

**Fix.** A trash that lands takes with it what was queued for the file after it, and nothing is queued any more
for a file that was deleted here.

**Test:** `db::tests::a_landed_trash_takes_what_was_queued_after_it`.

---

### B397 — Windows: a file replaced just before a restart comes back

**Status:** Fixed (unverified)
**Found:** 2026-12-26, a kill run of the Windows client (`proton-drive-windows`)
**Where:** `Drain::retire_trash_op` in `crates/pdfs-vfs/src/drain/trash.rs`

**Repro:** On Windows, rename a file over another one and end the client at once. Start it again. The replaced file
can be there again beside the new one under an escaped name, and a later rename or delete under that name is
refused.

**Cause.** A listing leaves out the files deleted here. It asks the queue, and a list in memory that a delete adds
to. After a restart that list was empty, and a listing that Drive answered before the trash landed was compared
with the queue after it. The daemon on Linux fills the list when it starts.

**Fix.** The drain adds the file to the list before the trash leaves the queue.

**Test:** `standalone::tests::a_trash_an_earlier_run_queued_hides_the_file`.

---

### B396 — Windows: a move under a new name is refused for the old one

**Status:** Fixed (unverified)
**Found:** 2026-12-26, a kill run of the Windows client (`proton-drive-windows`)
**Where:** `DriveHost::move_rename_remote` in `crates/pdfs-vfs/src/standalone.rs`

**Repro:** On Windows, move `docs\a.txt` to the folder above as `b.txt`, where another `a.txt` is.

**Cause.** The host of the Windows client sent a move and then a rename. The move came first, under the old
name, which the other file had. Drive refused it, the conflict name did not help because the move came first there
too, and the move was tried again for ever. What waited for the name in the folder it came from waited as well.
The daemon on Linux sends one request (B122).

**Fix.** The Windows host sends the same one request.

**Test:** `standalone::tests::a_move_under_a_new_name_meets_neither_name_on_the_way`.

---

### B395 — An on-demand folder stays dead after the daemon was killed

**Status:** Fixed (2026-12-26)
**Found:** 2026-12-25, acceptance suite on a real account, "a daemon killed at any moment loses nothing that was
synced" in an on-demand folder
**Where:** `is_stale_mount` in `crates/pdfs-fuse/src/mount.rs`

**Repro:** Use an on-demand folder, and kill the daemon. The next one starts, but the folder answers "Transport
endpoint is not connected" until the daemon is started once more.

**Cause.** The daemon clears a dead mount before it mounts the folder again. It asked for the attributes of the
mount's root to find out. The kernel keeps those for a while and answers for the dead daemon. The mount passed
for a live one, reading the folder failed, and it was skipped. My files was not affected, since its mountpoint is
always cleared.

**Fix.** The question goes past the kernel's cache.

**Test:** `sim::kill::tests::a_dead_mount_the_kernel_still_answers_for_is_stale`, and the acceptance case.

---

### B394 — A crash right after a new file landed makes the next save a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seed 42
**Where:** `Db::finish_create` in `crates/pdfs-store/src/db/ops.rs`, `Drain::create_local_node` in
`crates/pdfs-vfs/src/drain/create.rs`

**Repro:** Save a new file, and kill the daemon in the moment between the upload and the read-back of what Drive
made. Start it again, save the file and rename it.

**Cause.** The queue entry of a new file goes as soon as the upload is through. What Drive made of it is read
back and stored after that. After a kill in between, the file was known without its revision, so the next save
was compared by the file's time on Drive. Drive changes that time on a rename, and the change was taken for
another device's.

**Fix.** The revision the upload made is recorded as our own in the same transaction that removes the queue
entry. The check for conflicts already lets a save follow our own revision.

**Test:** `sim::daemon::tests::a_write_after_a_kill_during_a_landing_is_not_a_conflict`,
`db::tests::a_landed_create_leaves_its_revision_as_ours`, and the kill runs.

---

### B393 — A killed daemon can leave a program hanging for good

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seed 8
**Where:** `end_hung_mount` in `crates/pdfs-fuse/src/mount.rs`, called by `prepare_mountpoint` and
`Core::restore_sync_folders`

**Repro:** Delete a file in the mount at the moment the daemon hears of a change in the same folder, and kill the
daemon right then (out of memory, or `kill -9`). The deleting program never returns, and cannot be killed
either.

**Cause.** The deleting program holds the folder's lock in the kernel until the daemon answers. The daemon's
notice of the change waits for that lock, in a wait that not even `SIGKILL` ends. So the daemon's last thread
stayed, and with it the connection the program waited on. The next start removed the mount with a lazy unmount,
which hides it and leaves what waits on it waiting. If the kernel no longer had the mount's attributes cached,
the start hung as well, on its first look at the mountpoint.

**Fix.** A start asks a mount that is there already for its attributes, past the kernel's cache. If no answer
comes within ten seconds, it aborts the connection, which it finds in the mount table. The program gets an
error, and the old daemon ends. A daemon that is alive answers and is left alone.

**Test:** `sim::kill::tests::a_call_held_up_by_a_killed_daemon_ends_with_the_next_start`, which makes the kernel
hold a real call, and the kill runs.

---

### B392 — A file moved away at the same moment makes a new one a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seed 22
**Where:** `holds_name` in `crates/pdfs-vfs/src/drain.rs`, used by `Drain::adoptable_twin`,
`Drain::withdrawn_twin_in` and `Drain::listed_holder`

**Repro:** Move `a.txt` to `y/b.txt` and save a new `b.txt` next to where it was. The connection drops before
Drive's answer for `b.txt` arrives.

**Cause.** The next try looks for `b.txt` in the folder, to take over what the lost answer was about. It lists the
folder and then reads what it found, which are two requests. The moved file was still in the list, and was
read with its new name. It was taken for the holder of the name, and as it is a file this computer knows, the
search ended there. The new file landed again as `(sync-conflict …)`.

**Fix.** A file counts only when it is in the folder that was searched.

**Test:** `drain::tests::a_node_read_in_another_folder_does_not_hold_the_name`.

---

### B437 — A full disk can stay full although the cache could give way

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading `cache.rs`
**Where:** `ContentCache::emergency_evict` in `crates/pdfs-store/src/cache.rs`

**Repro:** Keep ten files or more available offline, read others in the mount, and let the disk run full while a program saves
a file. The save fails with "No space left on device", and so does every later one, while the cache holds files it could drop.

**Cause.** A save that finds the disk full makes the cache free some space, so that the next one can succeed (B28). It looked at
the ten files read longest ago only. When all ten were kept offline, it freed nothing, each time. Otherwise it freed one file,
however small. It never looked at the cache of file parts, and if the list of offline files could not be read it took
every file for one it may delete.

**Fix.** The full disk uses the same eviction as the size limit of the cache, which goes on past the files kept offline. It frees
256 MiB: parts of files first, then the whole files read longest ago. Without the list of offline files it deletes no file.

**Test:** `a_full_disk_frees_what_is_not_pinned`, which fails without the fix, and
`a_full_disk_frees_blocks_first_and_no_more_than_asked`.

---

### B391 — A synced folder never follows a file that became a folder

**Status:** Fixed (verified 2026-12-27: "regression B391" passed in a synced folder on the account run).
**Found:** 2026-12-25, mirror runs (`docs/TESTING.md`), outage seed 3
**Where:** `crates/pdfs-sync/src/kinds.rs`, `Syncer::settle_kinds` in
`crates/pdfs-sync/src/mirror/reconcile.rs`

**Repro:** In a folder synced in mirror mode, delete a folder and save a file under its name, here or on another
device. Or the other way round.

**Cause.** A pass plans each path as a file or as a folder, whichever it is here. A folder here with a file of that
name on Drive was planned as a folder on both sides, and found in step. The two stayed different, and the
folder read as synced. A file here with a folder on Drive failed on every pass.

**Fix.** Such a path is taken apart first. The side that did not change since the last sync gives way: this pass
deletes the old one, with all the checks a deletion has, and the next pass, which follows at once, syncs the new
one. When both sides changed, the one here is kept as a conflict copy. A folder is kept with what is in it.

**Test:** `kinds::tests` in `pdfs-sync`,
`sim::daemon::tests::a_mirror_follows_a_path_that_changes_between_file_and_folder`, and the mirror runs.

---

### B390 — Deleting a file can trash another device's empty file

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), slow link seed 2
**Where:** `Drain::withdrawn_twin` in `crates/pdfs-vfs/src/drain/trash.rs`

**Repro:** Save a new file and lose the connection before Drive's answer arrives. Rename the file and delete it.
Another device has meanwhile made an empty file under the new name.

**Cause.** Drive may have made the file, so the deletion looks for it there. It looked under the name the file had
last, and only then under the names it was sent with. It was never sent under the last one. An empty file
there passed for the lost one, since a file can be made empty before its bytes follow. That file went to the
trash, and the real one stayed on Drive.

**Fix.** The deletion looks only where the file was sent.

**Test:** `sim::daemon::tests::a_file_renamed_and_deleted_does_not_take_another_s_empty_file_along`, and the kill
runs.

---

### B434 — A file moved on another device stays in its old folder too

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading `apply_update`
**Where:** `apply_update` in `crates/pdfs-fuse/src/background.rs`

**Repro:** Open a folder in the mount. On another device, move a file from it to a folder that was not opened here. The
file stays in the old folder in the mount until that folder is listed again for another reason.

**Cause.** The event for a move names the file and the folder it is in now. Only that folder was listed again. When it
had never been listed here, nothing took the file out of the old one.

**Fix.** The mount knows where it had the file. When the event names another folder, the old one is listed again too.
It also forgets where our own change put the file (B427). For a minute after that change, the old folder took the file back
from its row, since a listing without it looked like one from before.

**Test:** `sim::daemon::tests::a_file_moved_on_another_device_leaves_the_folder_it_was_in` and
`a_file_moved_elsewhere_right_after_we_made_it_leaves_its_folder`. The fake Drive's device can move a node now.

---

### B389 — A synced folder deletes a file another device just changed

**Status:** Fixed (unverified)
**Found:** 2026-12-25, mirror runs (`docs/TESTING.md`), good link seed 2
**Where:** `Syncer::trash_remote_file` and `Syncer::trash_remote_dirs` in
`crates/pdfs-sync/src/mirror/reconcile.rs`

**Repro:** Another device saves a file in a folder synced in mirror mode. Delete the file here before the
change has been noticed.

**Cause.** A pass acts on its last walk of Drive, which can be minutes old, and on the events since. An upload
over a file on Drive asks for the file's revision first (B249), and so does a deletion here (B213). A
deletion on Drive did not. The other device's version went to the trash without ever having been on this
computer. A folder deleted here took a file with it that another device had just put in it.

**Fix.** The pass reads the file before it trashes it, and lists a folder once what was synced in it is gone.
What changed since the walk stays, and the next pass downloads it. That is one more request for each file
or folder deleted.

**Test:** `sim::daemon::tests::a_mirror_does_not_trash_what_another_device_wrote_since_its_walk`, and the
mirror runs.

---

### B388 — A renamed file whose upload was not answered is uploaded twice

**Status:** Fixed (unverified)
**Found:** 2026-12-25, reading the code for B390 and B392
**Where:** `State::known_as_other` in `crates/pdfs-vfs/src/tree.rs`, `Drain::adoptable_twin` and
`Drain::withdrawn_twin_in` in `crates/pdfs-vfs/src/drain/`

**Repro:** Save a new file and lose the connection after Drive made it and before its answer arrives. Rename the
file, and list the folder before the upload is tried again.

**Cause.** The next try looks for the file the lost answer was about and takes it over. A file already in the
tree did not count: it was one an answer or a listing had told of. But the listing can be the first to tell
of our own file, under the name it was sent with. The upload then landed a second time. If the file had been
deleted here meanwhile, it stayed on Drive.

**Fix.** The tree remembers which files it knows only from a listing, until something here renames or writes
them. Such a file may still be the one a create made, and the checks of its bytes and age decide as before.
A restart works it out again (B403).

**Test:** `sim::daemon::tests::a_listing_ahead_of_a_lost_answer_does_not_make_the_file_another_s`.

---

### B387 — An append after two crashes writes zeros over the file

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seeds 6 and 21
**Where:** `Core::hydrate` in `crates/pdfs-fuse/src/recovery.rs`

**Repro:** Save a new file and kill the daemon as the file is closed. Start it, and kill it again right after
the upload lands. Start it once more and append to the file: what was there before is zeros, here and on
Drive.

**Cause.** The first start finds the synced bytes and queues them, and shows the file at their size. It did not
store that size. Nothing is queued any more once the upload has landed, so the second start had only the
stored size, which was 0. The append was made over a file taken for empty. Where the stored size was that of
an earlier save, the file could not be opened for writing.

**Fix.** The start stores the size of every queued write it restores.

**Test:** `sim::daemon::tests::a_start_stores_the_size_of_a_queued_write`, and the kill runs.

---

### B386 — A crash during a rename over a file loses that file

**Status:** Fixed (verified 2026-12-27: "regression B386" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seed 15 and slow link seed 9
**Where:** `Recovery::settle_replaces` in `crates/pdfs-fuse/src/recovery.rs`, `settle_from_queue` in
`crates/pdfs-vfs/src/namespace.rs`

**Repro:** `mv new.txt report.txt` over an existing file, with the daemon killed between the two steps
of the rename: the old file's removal is queued, the rename is not.

**Cause.** The next start undid such a rename (B302): it dropped the queued trash, so that the old file
stayed. Two cases have nothing to go back to. The trash may have reached Drive already, with the daemon
killed before it heard so: then the old file was in Drive's trash, though the mount showed it. And an old
file that was never uploaded was gone with its queued upload. Programs save a file by writing a new one and
renaming it over the old, so the file was missing under its name until someone looked at the other one.

**Fix.** The next start finishes the rename once the old file is removed here. That needs no answer from
Drive, so it works offline too. A trash that reached Drive with nothing left in the queue is still undone
there, as before.

**Test:** `sim::daemon::tests::a_replace_cut_off_after_queueing_its_trash_is_finished`,
`a_replace_cut_off_over_a_file_whose_create_was_sent_is_finished`, and the kill runs.

---

### B385 — A crash during an upload makes the next save a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seed 23 and slow link seed 4
**Where:** `Drain::revision_conflict` and `Drain::drain_revision` in
`crates/pdfs-vfs/src/drain/revision.rs`

**Repro:** Save a file, save it again while the first upload is on the wire, and kill the daemon. The
upload lands. The next daemon keeps the second save as `(sync-conflict …)`, and the file has the first.

**Cause.** Drive then holds a revision this machine sent and never heard of. The bytes it sent say that it is
ours (B157, B320), but only the daemon's memory had them, and hashed them only once an upload had failed. A
write that changes part of a file was never matched this way at all.

**Fix.** The SHA-1 of an upload goes into the database before its first byte is sent (table `sent_upload`,
schema 55), as a create's does (B331), and is forgotten once the revision is recorded in `own_sealed_rev`. A
partial write goes over such a revision too, if it saw the file at the size Drive has. Once the gaps of a
partial write are filled, the description beside its bytes says that it is whole; only the queue did, and a
daemon killed right after the upload went by the description.

**Test:** `uploads_are_noted_until_their_revision_is_known`, and the kill runs.

---

### B453 — A file name can send codes to the terminal

**Status:** Fixed, checked on 2026-12-30 on a live account
**Found:** 2026-12-30, reading the CLI
**Where:** the `print!` macros of `crates/pdfs-cli/src/main.rs`, `encode_line` in `crates/pdfs-gui/src/fzf.rs`

**Repro:** Make a folder whose name holds an escape character, such as `a\u{1b}[31mb`, and run `pdfs ls`. The rest of the line is red.

**Cause.** The CLI printed names as they are. A terminal acts on control characters: a name can hide or rewrite lines, change the title
or, in many terminals, set the clipboard. The names in `pdfs invitations list` and `pdfs shared-with-me` are chosen by others.

**Fix.** Everything the CLI prints passes one writer that shows a control character the way a string literal writes it, `\u{1b}`. Line
breaks and tabs stay. Errors take the same way. The launcher for fzf leaves them out. JSON output already escaped most of them, and
now escapes the rest (U+007F to U+009F) in the form that JSON has for it.

**Tests:** `plain::tests::a_name_cannot_send_codes_to_the_terminal`, `plain::tests::other_text_is_printed_as_it_is`,
`plain::tests::json_stays_json`.

---

### B384 — A crash between two steps of a save loses a synced write

**Status:** Fixed (unverified)
**Found:** 2026-12-25, kill runs (`docs/TESTING.md`), good link seed 5
**Where:** `ContentCache::stage_write_at` in `crates/pdfs-store/src/cache.rs`, `Drain::queue_revision` in
`crates/pdfs-vfs/src/drain/commit.rs`, `Recovery::reconcile_staging` in
`crates/pdfs-fuse/src/recovery.rs`

**Repro:** `sim::daemon::tests::a_kill_while_a_write_is_queued_keeps_the_newest_bytes`: save a file twice,
with `fsync`, and kill the daemon while it takes the second save into its queue.

**Cause.** Closing a file moves its bytes to `staging/`, writes down what they are, queues them, and then
drops the save they replace. A daemon killed in between left the newest bytes in `staging/` with an older
save of the file in the queue. The next start took whatever was not queued for the older one and kept it
aside, with a warning in the log only. The file went back to the save before, though `fsync` had returned.
Killed a step earlier, the bytes had no description and could not be matched to a file at all.

**Fix.** The description is written before the bytes move, and the note `fsync` left stays until they have.
The next start tells from the staged names which of two saves is later: it queues one that was never queued
and drops one that was replaced.

**Test:** The test above, `a_synced_write_is_described_wherever_staging_it_stopped`, and the kill runs.

---

### B383 — Two stores of one file at once can fail, or cache the wrong revision

**Status:** Fixed (unverified)
**Found:** 2026-12-25, `pinning_a_file_in_an_on_demand_folder_keeps_that_folders_copy` failed once in a full
simulation run on a busy computer: "cache store: io: No such file or directory".
**Where:** `store`, `store_file`, `store_block` and `store_thumbnail` in `crates/pdfs-store/src/cache.rs`.

**Repro:** `cache::tests::stores_of_one_file_at_once_keep_content_and_tag_together` and
`cache::tests::stores_of_one_block_at_once_keep_content_and_tag_together`.

**Cause.** A store writes a temp file, renames it over the cached one and then writes the tag that says which
revision it is. The temp name was made from the node alone. A pin that downloads a file while its upload
lands stores the same node twice at once, and one store took the other's temp file away: the pin failed.
Under names of their own, two stores could still take turns between content and tag. The content of one
revision then stayed under the tag of the other, and with the same size nothing told the reads. A crash between
the two steps left the same mix.

**Fix.** Each store has a temp file of its own, and content and tag are put in place under a lock. The tag of
another revision is removed before the content is replaced.

**Verified:** with the shared name the file test fails in 3 of 3 runs. Without the lock the block test fails in
4 of 10, with it in none of 10.

---

### B452 — Tab in bash can put a command from a file name on the command line

**Status:** Fixed, checked on 2026-12-30 in bash and PowerShell on a live account
**Found:** 2026-12-30, reading `complete.rs`
**Where:** `crates/pdfs-cli/src/complete.rs`

**Repro:** Make a folder called `zq$(touch PWNED)` in My files. In bash, type `pdfs du zq`, press Tab and then Enter. The file
`PWNED` is there. A name with a space becomes two arguments.

**Cause.** bash and PowerShell put a candidate on the command line as it is, and the scripts of `clap_complete` leave the quoting to
the program. zsh, fish and elvish quote what they insert. Names on Drive can come from someone else who can add files to a shared
folder.

**Fix.** For these two shells `pdfs` writes each candidate so that the shell reads it back as the name, also inside quotes the user has
opened. A name with a control character is not offered. A script from an older release is protected as well.
A `~` after `=` or `:` is quoted too, since bash expands it there.

**Tests:** `complete::tests::bash_reads_a_completed_name_as_the_name`,
`complete::tests::powershell_reads_a_completed_name_as_the_name`.

---

### B382 — A restore on a new computer syncs what the old one left out

**Status:** Fixed (verified 2026-12-27: a computer restored on a test account had the old one's ignore pattern).
**Found:** 2026-12-25, restoring on an empty profile against a dedicated account (B68)
**Where:** `crates/pdfs-fuse/src/profile.rs`, `restore_sync_folders` and `resume_save`

**Repro:** `pdfs sync ignore add '*.labbtest'`, then restore the computer's folders on a new one. There
`pdfs sync ignore check` says of such a file: "Synced: no pattern matches it".

**Cause.** Two gaps. The backup of a computer's settings has held the ignore patterns all along, and
`RECOVERY.md` lists them under what survives, but no restore read them. And the app and `pdfs` write the
patterns to `config.json` themselves, so the daemon did not know that they had changed: they reached the
backup only when a folder or a pin changed later.

**Fix.** Restoring this computer's own backup takes over the patterns of the computer it continues, before
the first folder is attached. It does so only where no folder is synced yet and the patterns are
untouched, so it never changes what a computer in use syncs. The daemon remembers which settings the last
backup held and compares them at its start, when the link is back and on "sync all", which the app and
`pdfs` ask for after a change. A `config.json` that is there and cannot be read reads as the defaults
(B223), so nothing is saved until it is readable again: the defaults would replace the patterns in the
backup. A restore that could not take over the patterns says so in its answer and under Activity.

**Test:** `sim::daemon::tests::a_new_computer_leaves_out_what_the_old_one_left_out`, which fails in 3 of 3
runs without either half, and `a_new_computer_takes_the_patterns_of_the_one_it_continues`.

---

### B380 — A file renamed as its upload finishes stays under its old name too

**Status:** Fixed (unverified)
**Found:** 2026-12-24, simulation `one_client_on_a_slow_link` (profile `one-client-wifi`, seed 3), once in
several hundred runs.
**Where:** `Drain::retire_create` in `crates/pdfs-vfs/src/drain/create.rs`; `State` in
`crates/pdfs-vfs/src/tree.rs`.

**Repro:** `sim::daemon::tests::a_file_renamed_and_listed_as_its_create_lands_is_there_once`.

**Cause.** Drive lists a new file before it has answered the create. With the file renamed here meanwhile,
a listing of its folder has it twice: from Drive by the old name, and from the queue by the new one. The two
had an inode each. When the answer came, the uid Drive gave was pointed at the inode of the second, and
nothing led to the first any more. It stayed in the folder under the old name, and since a delete goes by
the uid, no delete could take it out. A file made under that name later was mistaken for it: deletes and
renames went to the old file, which was in the trash by then, and the rename was refused for good.

**Fix.** The landing takes the entry the listing made out of the tree, and moves what it held to the one
that stays (`State::land`).

**What is left.** Between the listing and the answer the file still shows under both names. The names it
was sent with are known (`pending_op.sent_to`), but another device's file may have the same name, and
nothing tells the two apart until Drive answers.

**Verified:** without the fix the simulation test fails in 3 of 3 runs, with it 3 of 3 pass. That the seed 3
run hit this is read from its log: the same node was trashed four times and was found by its name after each.
### B381 — A settings change can give up while another process saves several

**Status:** Fixed (unverified)
**Found:** 2026-12-25, `concurrent_changes_to_different_settings_are_all_kept` failed in a full test run on a
busy disk: "config.json is being changed by another process; try again".
**Where:** `lock_config` in `crates/pdfs-core/src/config.rs`.

**Cause.** A change waits up to 5 s for the lock on the settings, and asked for it every 10 ms. While another
process makes one change after the other, the lock is free only for a moment between two of them, and most of
the questions came while it was taken.

**Fix.** The wait is left to the kernel, which wakes a waiter each time the lock is let go. It is done on a
thread, so that it can still end after 5 s.

**Verified:** two threads making 100 saves each on a busy disk, five runs each way. The longest wait was
7.1 s with the questions, over the limit, and 3.0 s with the kernel's wait.

---

### B363 — A rename made while its folder is listed comes undone

**Status:** Fixed
**Found:** 2026-12-24, by reading the listing after `sim::run::tests::one_client_on_a_good_link` failed
once with seed 4: a file renamed from `e.md` to `a.txt` was not found as `a.txt`. Drive had the new name
and the file's row the old one. That this is what happened there is not shown.
**Where:** `Core::list_children` in `crates/pdfs-fuse/src/listing.rs`; `State::rename_in_place` in
`crates/pdfs-vfs/src/tree.rs`.

**Repro:** `sim::daemon::tests::a_rename_made_while_its_folder_is_listed_keeps_its_name`.

**Cause.** A rename looks its folder up first, so it usually waits for a listing under way. A rename over
a folder then lists that folder, to see that it is empty. Meanwhile an event can drop the listing, and
another program have the folder listed again. That listing read Drive and the queue before the rename was
in either, and was put in the tree after it: the old name was back, and so was the folder the rename had
replaced. The queue read on both sides of Drive's answer (B166, B339) does not help, as the rename is
queued after both reads.

**Fix.** A rename counts as a change to the listing of both its folders, as an event that drops it does
(B359). A listing on its way is then taken again.

**Verified:** without the fix the old name and the replaced folder are listed again (3 of 3 runs, with the
fix of B359 in place); with it, only the new name is (6 of 6 runs).

---

### B362 — A change made before the event feed was first read is never seen

**Status:** Fixed
**Found:** 2026-12-24, while the test for B361 was written: 2 of 6 runs failed before they got to it.
**Where:** `run_event_sync` in `crates/pdfs-fuse/src/background.rs`.

**Repro:** `sim::daemon::tests::a_change_made_before_the_feed_was_first_read_is_seen`.

**Cause.** Without a stored cursor, on a first start or with a new database, the cursor starts where the
feed stands when it is asked. A folder listed before that was still taken as complete, and no event
names what changed in it in between. The gap is the time of one request, or longer when the request
fails and is tried again. The SDK's entity cache and the mirror folders' saved walks were already
dropped here for the same reason; the listings were not.

**Fix.** Every listing is dropped once the head of the feed is known, before the cursor is stored. One
on its way from Drive is taken again (B359): `State::invalidate_all_listings` reaches those too, also
when the feed reports that it lost its place.

**Verified:** the test fails without the fix, 3 of 3, and passes with it, 8 of 8.

---

### B361 — A stop while remote changes are applied can lose one of them

**Status:** Fixed
**Found:** 2026-12-24, by reading the event code for what B57 leaves open.
**Where:** `run_event_sync` in `crates/pdfs-fuse/src/background.rs`; `Changes::acknowledge` in
`crates/pdfs-vfs/src/changes.rs`.

**Repro:** `sim::daemon::tests::a_change_from_another_device_survives_a_stop_while_a_later_one_is_applied`:
two folders change on another device, and the service is restarted between the two events.

**Cause.** The cursor was stored after each event, but the listings a batch changes are dropped together
at its end, so that a burst of events lists a folder once. A stop or a crash in between left the
cursor past an event whose folder was still marked as listed in the database. After the restart nothing
named the change again, and a new file stayed out of sight until its folder changed once more.

**Fix.** The cursor is stored once per batch, after its listings are dropped (`Changes::save`). A stop
before that offers the events again, and applying one twice only drops cached state once more. An event
that fails still holds the cursor back for the next poll. This is also one database write per batch
instead of one per event.

**Verified:** the test fails without the fix, 3 of 3, and passes with it, 8 of 8.

---

### B379 — A lookup compares the name with every file of the folder

**Status:** Fixed (2026-12-25)
**Found:** 2026-12-24, by reading the code for a performance review of the suite.
**Where:** `lookup` in `crates/pdfs-fuse/src/filesystem.rs`, and the four other places that found a child by
name: `resolve.rs`, and `headless.rs`, `standalone.rs` and `namespace.rs` in `crates/pdfs-vfs`.

**Repro:** `tree::kids::tests::*`.

**Cause.** A listed folder is a list of inodes, and the names are in the entries. A lookup went through the
list and compared names until one matched. The kernel looks up every name after a listing, so `ls -l` or a
file manager in a folder of n files compared about n²/2 names, all under the lock of the tree.

**Fix.** Lookups go through `State::child`. The first one in a folder with 64 children or more builds an
index from the hash of each name to its inodes. The tree notes every entry it hands out to be changed, and
the index reads those notes before it answers, so it cannot miss a rename.

**Verified:** debug builds index every folder and compare each answer with the old search, so all tests of
the tree, the daemon and the simulated mounts check the index too.

---

### B378 — A volume that was closed to us is polled forever

**Status:** Fixed (unverified)
**Found:** 2026-12-24, comparing the client with the official SDK
**Where:** `pdfs-fuse/src/background.rs`, `proton-drive-rs` `enumerate_events`

**Cause:** Drive answers the event feed of a volume the account may no longer
read with HTTP 422 and code 2011 or 2501. The SDK returned that as an ordinary
error, so the poll loop logged it and tried again every 10 seconds, and the
handling of `ScopeAccessLost` never ran.

**Fix:** The SDK reports it as `ScopeAccessLost` (0.19). The loop applies it
once, then asks once an hour.

---

### B377 — An invitee who joins Proton stays invited as external

**Status:** Fixed (unverified)
**Found:** 2026-12-24, comparing the client with the official SDK
**Where:** `pdfs-fuse/src/account.rs`, `proton-drive-rs` `convert_external_invitations`

**Repro:** Invite an email address without a Proton account. The person signs up
with it. They never get access, and `pdfs members` goes on showing them as
invited without an account.

**Cause:** The share's key can only be encrypted to the invitee once they have
one, and only a client of the inviter can do that. Drive says in the event feed
which shares have such invitees. The SDK did not read that part of the answer.

**Fix:** The shares named are stored with the event cursor, and each invitation
is replaced by one for the Proton account after its signature is checked. One
that fails is tried again every hour, for a day.

---

### B446 — Clearing the cache can delete files kept offline

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading `cache.rs` after B437
**Where:** `ContentCache::clear_unpinned` in `crates/pdfs-store/src/cache.rs`

**Repro:** Clear the cache in the settings, or with `pdfs cache clear`, at a moment when the database does not answer.

**Cause.** Clearing the cache deletes every whole file that is not kept offline. When the list of those that are could not be read, it
counted as empty, so all of them were deleted too. The size limit of the cache, and a full disk since B437, already keep every file
then.

**Fix.** Without the list, no whole file is deleted. Parts of files and thumbnails, which are never what is kept offline, still go.

**Test:** `cache::tests::clearing_the_cache_without_the_pins_deletes_no_whole_file`, which fails without the fix.

---

### B376 — Read-ahead never grows past two blocks

**Status:** Fixed (2026-12-25)
**Found:** 2026-12-24, by reading the code for a performance review of the suite.
**Where:** `Prefetch::window` in `crates/pdfs-vfs/src/reads.rs`.

**Repro:** `reads::prefetch_tests::reads_smaller_than_a_block_ramp_up_too`.

**Cause.** A sequential reader earns a window of 2, 4 and then 8 blocks. The window grew when a read
began at the block after the last one read, and any other read counted as a seek. A block is 4 MiB and
the kernel asks for 128 KiB to 1 MiB, so the second read of every block was a "seek" that set the window
back to nothing. The next block started again at 2. The tests read whole blocks, and so did not show it.

**Fix.** A read inside the blocks the reader has already reached keeps the window and loads nothing. So
does one in the block before, because reads of one file are served by several threads and can arrive out
of order. A read that begins in one block and ends in the next goes on too.

A window of 8 is as large as the budget for all read-ahead. Blocks already on their way asked for a second
permit whenever the window moved on, which left none for the block at its far end. They no longer do.

**Verified:** the test reads five blocks 4 KiB, 128 KiB, 1 MiB and 4 MiB at a time and expects the same
window for each. On a live account, a 96 MiB file read through the mount took 6.6, 7.2 and 7.4 seconds,
against 9.1, 10.1 and 10.0 with the client before it. Six files of 32 MiB read at once took about 12
seconds with either. Both received the same amount of data, and the bytes were right.

---

### B375 — Reading files from the mount ignores the download limit

**Status:** Fixed (2026-12-25)
**Found:** 2026-12-24, reading the code while the limits were added to the Windows client.
**Where:** `Reads::read_block` in `crates/pdfs-vfs/src/reads.rs`.

**Repro:** `reads::service_tests::reads_of_an_open_file_keep_to_the_download_limit`.

**Cause.** The limit is charged by registered transfers: whole-file downloads for files kept offline,
synced folders, photos and shared files. A file opened in the mount is read block by block, and no block
was ever counted. The user guide and the changelog of the limit both say such reads are included.

**Fix.** Each downloaded block counts, and the next read that needs Drive waits until there is room again.
It waits before its network timeout starts, so a low limit does not look like a lost connection. Nothing is
read ahead while the limit is used up. One read waits at most 30 seconds, so reads of open files can go
over a limit below about 140 KB/s.

**Verified:** the test fails without the count, and without the wait. Without a limit nothing waits.
On a live account, 24 MiB took 4.3 seconds without a limit and 20.4 seconds at 1 MiB/s.

---

### B374 — An album still shows a photo just taken out of it

**Status:** Fixed (unverified)
**Found:** 2026-12-24, by the acceptance suite against a live account, in one of its four runs that day:
"the album still holds 1 photo(s) after the removal".
**Where:** `refresh_album` and `refresh_albums` in `crates/pdfs-fuse/src/photos/albums.rs`.

**Repro:** `photos::albums::tests::a_photo_taken_out_is_gone_when_the_feed_reports_it_during_the_refresh`.

**Cause.** After a change to an album the daemon reads it again before it answers. What it read is not
stored when the event feed changed the photos meanwhile, because it could be older than the event. The
feed reports our own change as well, a moment later, so it could land in just that time. The refresh
then gave up, and the album kept its old contents until it was opened a second time. The list of albums
had the same fault: a new album could be missing from it.

**Fix.** Such a refresh starts over, up to three times.

**Verified:** the test fails without the second attempt. The daemon's log of the acceptance run shows
the refresh giving up between the removal and the wrong answer.

---

### B435 — An open album does not show what changed on another device

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading `photos/albums.rs`
**Where:** `Photos::album_photos` in `crates/pdfs-fuse/src/photos/albums.rs`

**Repro:** Open an album in the app and add a photo to it on another device. The album stays as it was, often until it
is closed and opened again.

**Cause.** An album is served from disk, and read again behind the answer when a photo event has made it stale. The window
asks again at that event, gets what is on disk, and starts the read. Nothing told it when the read was done, as the timeline
and the list of albums do. The window also asks page by page, and each page started a read of its own.

**Fix.** The read tells the window when it is done. One read of an album runs at a time, and the other requests join it.

**Test:** `photos::albums::tests::an_album_read_behind_the_window_tells_it_and_runs_once`. The simulated Drive has no
photos, so the way from the event to the window is not covered.

---

### B373 — History opens with its first heading out of sight

**Status:** Fixed (unverified)
**Found:** 2026-12-24, in the screenshots of the reworked pages.
**Where:** `paint_activity` in `crates/pdfs-gui/src/app/pages/activity.rs`.

**Repro:** `scripts/screenshots.sh --only conflicts`: the list starts at the first row, "Today" is above it.

**Cause.** GTK keeps the first row at the top edge when rows are put into a list view, and the heading of
its section is laid out above that edge.

**Fix.** A feed that was at the top is scrolled back there once its rows are measured.

---

### B372 — File thumbnails stay away after a folder is read again

**Status:** Fixed (unverified)
**Found:** 2026-12-24, in the screenshots of the reworked pages.
**Where:** `load_browser` in `crates/pdfs-gui/src/app/pages/browser.rs`,
`crates/pdfs-gui/src/app/widgets/thumbnails.rs`.

**Repro:** Open a folder with pictures while the service reconnects or something in the folder changes.
The pictures keep their generic icon until the folder is opened again.

**Cause.** Every load cancels the thumbnail requests of the listing before. A reload of the folder on
screen keeps the rows that did not change, and only a newly bound row asks for its thumbnail.

**Fix.** `show_entries` fills every file list and asks again for the tiles that still show their icon.

---

### B371 — Markers of single photos on the Places map stay empty

**Status:** Fixed (unverified)
**Found:** 2026-12-24, reading the code for B369.
**Where:** `flush_thumbs` in `crates/pdfs-gui/src/app/pages/photos.rs`.

**Repro:** Zoom in on the Places map until photos have markers of their own. A photo whose thumbnail no
other page has loaded keeps a plain disc.

**Cause.** The thumbnail queue drops what no picture on screen waits for, so that a fast scroll does not
download every row it passes. The map draws its markers itself and waited with a picture that is never
on screen, so its requests were dropped.

**Fix.** The map's requests are kept in a set of their own, `GalleryState::map_covers`, which the queue
and the decoder respect. Markers a zoom only passes ask for nothing.

---

### B436 — A synced folder deletes what it just uploaded when the event feed starts over

**Status:** Fixed (unverified)
**Found:** 2026-12-27, mirror runs (`docs/TESTING.md`), outage seed 1, once in many runs
**Where:** `Syncer::start_walk` in `crates/pdfs-sync/src/mirror/walk.rs`

**Repro:** Upload a file to a synced folder and stop the client before its next pass. Start it when it has no place in Drive's
event feed to go on from, or when the feed has lost it. The file is deleted here, and downloaded again by the next pass. If the
network goes away in between, it is gone until the network is back.

**Cause.** A pass starts from the saved walk of Drive and lists again the folders marked dirty since. The first pass of a start
waits up to 30 seconds for the event feed. When the feed cannot say what changed, the saved walk is dropped together with its
marks. The pass had read the walk before it waited, and read the marks after. So it used an old walk with nothing marked, and
what the walk did not hold read as deleted on Drive. Changes made on another device were missed until a later pass.

**Fix.** The pass waits first, then reads the marks, and the walk last. Dropped at any point, the walk is missing, and the
pass walks Drive in full.

**Test:** `sim::daemon::tests::a_saved_walk_dropped_while_a_pass_waits_for_the_events_is_not_used`. Without the fix the files are
new ones after the start.

---

### B370 — Places reads the whole library again after every change

**Status:** Fixed (unverified)
**Found:** 2026-12-24, reported by a user: the map "always keeps rescanning".
**Where:** `Photos::refresh_timeline` in `crates/pdfs-fuse/src/photos/timeline.rs`, `load_places` in
`crates/pdfs-gui/src/app/pages/places.rs`.

**Repro:** `a_photo_drive_has_no_answer_for_is_settled` in `crates/pdfs-store/src/db/tests.rs`
for the photos asked for over and over.

**Cause.** Three things that looked alike:

- A change on Drive marks the photos it touches as stale. Reading those again showed the same progress
  as the first read of the library, counted over all of it.
- A photo Drive gave no answer for stayed pending, so every poll started a refresh for it.
- The page was cleared and built anew for each listing, and it asked for a new one every 2 s while a
  progress was shown.

**Fix.** Progress is shown only for a library that is read for the first time. An unanswered photo is
settled until the next change on Drive. The page asks for one listing when the daemon says that
something changed, and changes only what differs; the map keeps its position.

---

### B369 — Most photos with a location are missing from Places

**Status:** Fixed (unverified)
**Found:** 2026-12-24, reported by a user: the map "doesn't show everything". Proton Gallery
had found a location for more than three times as many photos of the same library.
**Where:** `crates/pdfs-fuse/src/photos/locations.rs`, `crates/pdfs-store/src/db/photo_locations.rs`.

**Repro:** `a_location_read_from_a_file_survives_every_refresh` in `crates/pdfs-store/src/db/tests.rs`.

**Cause.** The location was taken only from the metadata Proton keeps for a photo. It is there only when
the uploader wrote it, which the web app and older apps do not. Photos taken far from any town were left
out as well, because the page listed towns.

**Fix.** The location is also read from the photo's own EXIF data, once per photo and content. Locations
Proton Gallery has read on this computer are taken over; downloading the rest starts only when the user
asks for it. The map shows every located photo, with or without a town.

---

### B368 — A new file can stay empty when the database is busy for a moment

**Status:** Fixed (unverified)
**Found:** 2026-12-24, by the acceptance suite against a live account, in one of its runs so far: one file
of 128 written at once showed no bytes ("wrong sizes in a wide directory").
**Where:** `Db::open_configured` in `crates/pdfs-store/src/db/mod.rs`.

**Repro:** `db::tests::a_transaction_that_reads_first_waits_for_a_competing_writer`.

**Cause.** The row of the new file was not written: "db write-through failed error=database: database is
locked". Without a row nothing could say who may write the file, so what was written to it was refused
when it was closed. The bytes were kept in `staging/`, but the file was uploaded empty.

The transaction began as a reader, as SQLite's do by default, and asked for the write lock at its first
change. The five-second timeout does not cover that: SQLite refuses at once, since waiting could end in
a deadlock. The daemon has a single write connection. A read connection takes the write lock too, for a
moment, when it catches a commit half-way through the WAL index, and that is the only other holder in
the daemon.

**Fix.** Transactions on the write connection take the lock when they begin, which waits.

**Verified:** the test holds the lock from a second connection. Without the fix it fails with the same
error, with it it passes. That a read connection held the lock in the acceptance run is read from
SQLite's code; 25 seconds of reads and writes at once did not hit it.

---

### B367 — A new file whose size was not read back shows a wrong size and cannot be opened offline

**Status:** Fixed (unverified)
**Found:** 2026-12-23, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7): 1 failure in 6,803 runs. Writing over a file made seconds earlier
answered `Input/output error`, and the log said "could not settle the size of the base for a write
open".
**Where:** `Drain::create_local_node` in `crates/pdfs-vfs/src/drain/create.rs`.

**Repro:**
`sim::daemon::tests::a_created_file_listed_before_it_is_read_back_opens_for_writing_offline`.

**Cause.** An upload of a new file seals a revision, and the SDK's `upload_file_from` did not say
which. The id came from reading the file back. When the link went down before that, the file stayed
in the tree with its size and no revision. The next listing gave it a revision and, being the cheap
kind, no size. `State::keep_revision_mtime` keeps a known size only for the same revision, which
nothing here could tell it was, so the size was dropped. With the link down again before
`Core::upgrade_sizes` had fetched it, `stat` showed the ciphertext size (517 bytes for a file of 5)
and an open for writing failed.

**Fix.** The upload answers with the revision it sealed (`upload_file_sealed` in the SDK). A create
that cannot be read back is adopted with that revision and the size it sent
(`Drain::adopt_as_sent`), so the listing is seen to be of the same content. Drive's own time stamp
is still read before anything else is sent for the file (B143). A listing that shows another
revision, from another device, replaces the size as before.

**Verified:** without the fix the simulation test fails in 6 of 6 runs, with the size 517 and the
`EIO`; with it, it passes in 6 of 6, for a file with content and for an empty one.
`a_created_file_never_read_back_takes_another_devices_revision` covers the other device. That the
looped run hit this is read from its log and the code.

---

### B366 — A folder read as an event drops its listing keeps the old one

**Status:** Fixed (unverified)
**Found:** 2026-12-24, by `sim::daemon::tests::a_daemon_on_the_fake_drive_syncs_both_ways`, once in a run
of the suite and then in 6 of 668 runs on a loaded machine: a file made on another device never showed.
**Where:** `Core::list_children` in `crates/pdfs-fuse/src/listing.rs`.

**Repro:** `sim::daemon::tests::a_folder_read_as_an_event_drops_its_listing_is_listed_again`.

**Cause.** An event drops a folder's listing from the tree under the lock, and the lock is let go before
the database is told (`StateGuard`). A lookup or `readdir` in between found no listing in the tree and
the folder still marked as listed in the database, so it put the old listing back from there. The mark
was cleared a moment later, but the tree had its listing and did not ask again. The file stayed missing
until something else changed in the folder. A program that waits for a file by looking for it again and
again is the one most likely to hit this.

The same listing could be put back when it was dropped between the read of the database and the lock,
and offline, when the link came back in between (`Core::relist_offline_listings`).

**Fix.** Before the database is read for a listing, the changes the tree owes it are written
(`StateGuard::settle`). A listing dropped after that is noted as for B359 (`State::listing_asked`), and
the one read from the database is taken again.

**Verified:** the simulation test slows down the write that clears the mark. Without the fix it fails in
3 of 3 runs, with it 3 of 3 pass.

---

### B365 — A file renamed as its create lands can keep its old media type

**Status:** Fixed (unverified)
**Found:** 2026-12-24, by `standalone::tests::a_renamed_file_gets_the_media_type_of_its_new_name`, which
failed once in the Windows job of CI: Drive had `a.pdf` as `application/octet-stream`.
**Where:** `State::media_type_renamed` in `crates/pdfs-vfs/src/tree.rs`.

**Repro:** `tree::tests::a_file_the_tree_does_not_have_yet_gets_its_media_type_from_its_row`.

**Cause.** A landed create gives its row the real uid first, reads the node back from Drive, and only
then gives the tree that uid. A rename made in between is queued against the real uid, and another
worker can send it at once. The media type for the new name (B353) was looked up in the tree, which
did not know the uid yet, so the rename went out without one.

**Fix.** A node the tree does not have is looked up in its row.

**Verified:** the unit test fails without the fix. That this caused the CI failure follows from the
code; the failure was not replayed.

---

### B364 — A file renamed as its create is adopted can still get its old name back

**Status:** Fixed
**Found:** 2026-12-24, by `sim::run::tests::one_client_on_a_good_link`, once with seed 4 and once with
seed 7: a file just renamed was not found under its new name. Drive had the new name and the file's row
the old one. In both, the rename had landed before the create was done being adopted.
**Where:** `Drain::adopt_real_uid` in `crates/pdfs-vfs/src/drain/create.rs`.

**Repro:** `standalone::tests::a_rename_made_as_a_create_is_adopted_keeps_its_name`.

**Cause.** Adoption asks for a queued rename, and then notes where the tree has the node, so that a rename
made while Drive answers is seen as a changed place (B309). A rename queues its op and moves the node under
the tree's lock. One made between the two steps was not queued yet for the first, and the second, waiting
for that lock, noted the new name. If the rename landed before Drive's answer was taken in, no op was left
and the place had not changed. The answer's old name was put back in the tree and in the file's row, and
the file was not found under the name Drive had.

**Fix.** The place is noted first and the queue asked after it, as the adoption of an upload already does
(B172). A rename is then either queued by the time the queue is asked, or changes the place later.

**Verified:** the test makes the rename between the two steps and lets it land while the answer is held.
It fails without the fix and passes with it, 20 of 20. That this was the cause of the two failures fits
their logs, but was not replayed.

---

### B360 — A file cannot be kept offline while its upload waits

**Status:** Fixed
**Found:** 2026-12-24, by reading the pin code; the simulation tests confirmed it.
**Where:** `Core::pin` in `crates/pdfs-fuse/src/pins.rs`.

**Repro:** `sim::daemon::tests::a_new_file_pinned_before_its_upload_is_kept_offline` and
`sim::daemon::tests::an_edited_file_pinned_before_its_upload_keeps_the_edit`: pause syncing, write the
file, and pin it.

**Cause.** `Core::pin` downloads a file before it records the pin. For a new file it asked Drive for the
stand-in uid, which Drive does not know, so the pin failed with "file not found". For an edited file it
downloaded the revision the edit replaces. `kept_file` tells the keeper and folder pins to leave a
queued file to the drain, but a pin on the file itself took its `None` for an unknown size and went on.

**Fix.** A file whose upload is queued is pinned without a download. The landed upload stays in the
cache as the file's content, as it does for every pinned file, and `finish_create` moves the pin to the
uid Drive gives the file. A pin recorded just after that is moved by `Core::pin_queued`.

**Verified:** without the fix the new file's pin fails, and the edited file's pin starts a download;
with it both are kept offline once the upload lands.

---

### B359 — A change made while a folder is listed is missed

**Status:** Fixed
**Found:** 2026-12-24, by `sim::run::tests::three_clients_one_writer_each` in CI, once with seed 1 and not
again in 22 replays: a client never showed another client's whole folder. The code is older.
**Where:** `Core::list_children` in `crates/pdfs-fuse/src/listing.rs`.

**Repro:** `sim::daemon::tests::a_change_made_while_a_folder_is_listed_is_not_missed`.

**Cause.** An event for a folder drops its cached listing, and the next access asks Drive again. When the
folder was being listed at that moment, there was nothing cached to drop. The answer on its way could be
older than the change, and was put in after the event. It was recorded as complete, so a file made on
another device stayed missing, also after a restart, until something else changed in that folder. The
longer a listing takes, the wider the window: a large folder over a slow link takes seconds. Shared
folders were not affected; their listings are checked against a generation (B327).

**Fix.** The tree notes when a listing is dropped while one is on its way (`State::listing_asked`), and
such an answer is taken again. After four attempts it is taken as it is: a folder that changes without
pause has to be listed too, and its next change drops the listing again.

**Verified:** the simulation test holds a listing back while another device makes a file. Without the fix
the file is missing; with it, it is there.

---

### B358 — A file renamed onto one that was just renamed itself gets a conflict name

**Status:** Fixed
**Found:** 2026-12-24, by `sim::run::tests::one_client_on_a_good_link`, once with seed 5 and not again in
26 replays.
**Where:** `Db::replace_ops_with_trash` and `Db::has_pending_trash_named` in
`crates/pdfs-store/src/db/ops.rs`.

**Repro:** `sim::daemon::tests::a_file_renamed_onto_one_whose_own_rename_is_landing_is_not_a_conflict`.

**Cause.** `old` is renamed to `c.txt`, and another file is renamed onto `c.txt` at once. The trash of
`old` takes the place of its queued rename, and since B318 it holds the name `old` had before, because
the rename may never have been sent. Here it was already on the wire. Once it landed, `old` was `c.txt`
on Drive. The second rename found the name taken, saw no trash of ours that held it, and landed as
`c (sync-conflict …).txt`. Nothing was lost, but the file was missing under its name.

**Fix.** The trash also records where the rename was going (`pending_op.sent_to`) and holds that name
too. A rename or create that finds it taken waits for the trash, and is woken when the trash lands. If
the rename never landed, the name is free and nothing waits.

**Verified:** the simulation test holds the calls in this order. Without the fix the second file lands
under a conflict name; with it, as `c.txt`.

---

### B357 — A new file that is written slowly is uploaded twice

**Status:** Fixed
**Found:** 2026-12-24, by the acceptance case "perf: 50 small files" on the code for
4.5.0: 346 and 319 calls to Drive against a budget of 240. 4.4.3 does it too.
**Where:** `Drain::queue_local_node_authorized` in `crates/pdfs-vfs/src/drain/enqueue.rs`.

**Repro:** `sim::daemon::tests::a_new_file_still_being_written_is_sent_once`.

**Cause.** The bytes of a new file ride on its create, which is why queueing the create does not wake
the drain. It was due at once all the same. A worker that was busy with other files took it as soon as
it was free, while the program still wrote the file. Drive got the file empty, and then its bytes as a
second revision. Nothing was lost, but each such file took nearly twice the requests, and Drive kept
an empty first version of it. With slow local writes this happened to 46 of 50 files.

**Fix.** The create of a new file is due five seconds after it is queued (`CREATE_OPEN_GRACE`). Closing
the file makes it due at once, with bytes (`Db::attach_blob_to_create`) or without
(`Db::create_due_now`). A file that stays open for longer is still made on Drive before it is closed.

**Verified:** the simulation test keeps a file open while a worker is busy. Without the grace Drive has
the empty file; with it, the file is made once, with its bytes. On 2026-12-24 the acceptance case passed
in all five places it ran in, in a full run on two accounts.
---

### B356 — A request for a new file fails as its create lands

**Status:** Fixed (unverified)
**Found:** 2026-12-24, `pinning_a_file_in_an_on_demand_folder_keeps_that_folders_copy` failed once in
a run of the simulation suite.
**Where:** `Core::resolve` in `crates/pdfs-fuse/src/resolve.rs`.

**Repro:** `sim::daemon::tests::a_request_for_a_new_file_as_its_create_lands_finds_it`.

**Cause.** When a create lands, the database has the uid Drive gave the file a moment before the tree
does, and the create is out of the queue by then. A request by path took the stand-in uid from the
tree and sent it to Drive, which knows no such file. Pinning the file failed with "file not found".
Every request by path goes through `Core::resolve`: rename, move, share and revisions too.

**Fix.** A path that resolves to a stand-in whose row already has the real uid waits for the tree to
have it, as a trash does (`LandingCreates::wait_for`), and is resolved again.

**Verified:** without the fix the simulation test fails in 3 of 3 runs, with it 5 of 5 pass. It pins
the file; the other requests have no test of their own.
---

### B355 — A new file deleted as its create lands comes back

**Status:** Fixed (unverified)
**Found:** 2026-12-24, simulation `one_client_on_a_slow_link` (profile `one-client-wifi`, seed 3).
**Where:** `Drain::adopt_real_uid` in `crates/pdfs-vfs/src/drain/create.rs`.

**Repro:** `sim::daemon::tests::a_new_file_deleted_while_it_is_read_back_stays_deleted`.

**Cause.** After a create lands, the drain reads the node back and writes its row. A file deleted
while Drive answered was no longer in the tree, and its row was written all the same, under the name
the create was sent with. The next listing of the folder from the database showed the deleted file.

In the simulation a new `y/c.bin` got the same name as such a file. The delete of `y/c.bin` and the
rename of the next one both took the old node. The deleted file stayed on Drive, and the rename was
refused for good: "is in Proton Drive Trash. Restore it before retrying this move."

**Fix.** The row is not written for a node this mount has deleted (`WriteState::hidden`). A rename
that replaces a file now marks it before it takes it out of the tree, as a delete does.

**Verified:** without the fix the simulation test fails in 3 of 3 runs, with it 5 of 5 pass. That
the seed 3 run hit this is read from its log and its database: the row of the trashed node had the
name of its create. The run fails too rarely to show it gone.
---

### B354 — A mirror pass takes its own upload for another computer's edit

**Status:** Fixed (unverified)
**Found:** 2026-12-24, reading which results of the SDK's uploads the client drops.
**Where:** `landed_as_sent` in `crates/pdfs-sync/src/mirror/apply.rs`.

**Repro:** `sim::daemon::tests::a_mirror_edit_read_back_one_revision_behind_is_not_kept_as_a_conflict`.

**Cause.** The read after an upload tells whether another computer changed the file right after it
(B250). It compared digests, and the id of the revision the upload sealed was dropped:

- Drive can answer with the revision before for a moment (B334, B340). That was taken for another
  computer's edit, and nothing was recorded. A file edited again before the next pass was then in
  conflict with this computer's own upload.
- Another computer's revision without a digest was recorded as synced, and would not arrive.
- Drive does not list a new file at once. Its row then had no revision id, and the next pass read
  every new file in full to get one, one key unlock each.

**Fix.** The upload of a new file returns the sealed revision too, and the read-back compares ids.
The revision that was replaced, or no answer, means that Drive is behind: what was sent is recorded,
with the sealed id. A third revision with other bytes, or without a digest, is another computer's.
An edit whose row has no revision id is uploaded over the revision its check just read.

**Verified:** without the fix the simulation test fails in 3 of 3 runs, with it 4 of 4 pass. In
`a_mirror_pass_reports_where_its_time_went` the pass after three new files read three nodes in full,
and now reads none. The case without a digest, and the row without an id, have no test of their own.
---

### B353 — A renamed file keeps the media type of its old name on Drive

**Status:** Fixed (unverified)
**Found:** 2026-12-24, reading which options of the SDK's rename the client uses.
**Where:** `Core::rename_remote` and `Core::move_rename_remote` in `crates/pdfs-fuse/src/remote.rs`,
`DriveHost::rename_remote` in `crates/pdfs-vfs/src/standalone.rs`, `media_type_for` in
`crates/pdfs-drive/src/lib.rs`.

**Repro:** `sim::daemon::tests::a_renamed_file_gets_the_media_type_of_its_new_name`.

**Cause.** Drive keeps a media type beside the name, and the client never sent one with a rename. A
file saved as `report.new` and renamed to `report.pdf` stayed `application/octet-stream`. The SDK
also asks for the current type with every rename of a file, and sends `null` without one.

`media_type_for` knew twelve extensions. Videos, office documents, archives and most images were
uploaded as `application/octet-stream` too.

**Fix.** A rename, and a move that renames, sends the type of the new extension. An extension that
says nothing keeps the type the file has, and a Proton Docs document keeps its own. The tree changes
the type with the name, so the next rename starts from the right one. Types come from `mime_guess`,
which reqwest already brings in. `.ts` stays without a type: the table has it as video, and it is
mostly TypeScript.

**Not covered:** files already on Drive keep their type until they are renamed.

**Verified:** without the fix the simulation test fails in 2 of 2 runs, on the first rename. How
Drive itself takes the `null` was not checked.
---

### B352 — An edit saved on another device just before an upload is replaced by it

**Status:** Fixed (unverified)
**Found:** 2026-12-23, repeating the simulation
`attached_my_files_views_preserve_concurrent_edits`: in 1 of 145 runs a mirror folder and My files
sent an edit of the same file within milliseconds. One replaced the other, and no conflict copy was
made.
**Where:** `Drain::drain_revision` in `crates/pdfs-vfs/src/drain/revision.rs`.

**Repro:** `sim::daemon::tests::an_upload_does_not_replace_a_revision_made_after_its_check`.

**Cause.** A queued write first reads the file on Drive, to see that nothing changed since the
revision it is based on. The upload that followed was a revision of whatever Drive had by then.
Between the two, gaps are filled from Drive and a thumbnail is rendered. An edit another device, or
a mirror of the same folder, saved in that time was replaced, and stayed only in the version history.
B249 was the same fault in mirror folders.

**Fix.** The upload goes only over the revision the check saw (`upload_new_revision_over`), which
costs no request. When the file has changed, nothing is sent. The write is tried again soon, and the
check then keeps it as a conflict copy. The simulated Drive now refuses a revision over one that is
no longer the file's, also when it changed after the upload's own read.

A small file goes to Drive in one request. When Drive does not take it that way, the SDK sends it in
blocks. In proton-sdk 0.18.0 that second way read the file's revision again and replaced whatever it
found. proton-sdk 0.18.1 checks the expected revision there too, and tests it in the SDK.

**Not covered:** a write with no recorded base is sent as before.

**Verified:** without the fix the simulation test fails in 3 of 3 runs, with the other device's edit
gone from the file; with it, it passes in 4 of 4.

---

### B351 — An open file reads as damaged when it is replaced just as its create lands

**Status:** Fixed (unverified)
**Found:** 2026-12-23, by the acceptance case "rename patterns" on My files: 1 failure in 3 runs.
`pread` through a handle opened before the replace returned 0 bytes instead of 12.
**Where:** `Drain::withdraw_queued_ops` in `crates/pdfs-vfs/src/drain/enqueue.rs`, `Drain::drain_trash`
in `crates/pdfs-vfs/src/drain/trash.rs`.

**Repro:** `sim::daemon::tests::a_file_replaced_as_its_create_lands_still_reads_through_an_open_handle`.

**Cause.** When a create lands while a newer write is queued, `retire_create` moves the queued write
and the row from the stand-in uid to the uid Drive gave the file, and only then renames the node in
the tree. A rename over the file in between lost the bytes in two ways:

1. It knew the file by the stand-in. It dropped the queued ops, looked for the bytes to keep under the
   stand-in, found none, and removed them.
2. It queued the old file's trash under the real uid, and another worker sent it before the tree had
   that uid. The trash found no open file under it, so it dropped the bytes, and it deleted the row, by
   which a read gets from the stand-in to the real uid. Such a read answers as an empty file.

The open handle was left with what the create had sent, an empty file, or `EIO`. The new file itself
was not affected.

**Fix.** `withdraw_queued_ops` also looks under the uid the create landed with. The trash of a file
whose create is landing waits until the tree has the uid (`DrainState::landing_creates`), which takes
milliseconds, and a read that finds no row any more asks the tree. With `local_first` off,
`remove_replaced` keeps the bytes of a file that was open under its stand-in. An `unlink` of an open file goes through the same functions.

**Verified:** the simulation test holds the landing until the trash could have gone. It fails in 20 of
20 runs with only the first part of the fix, and passes in 85 of 85 with both, eight at a time. That
the acceptance run hit this is read from its log and the code.

---

### B350 — A folder can read as empty for a moment, and a rename can replace it with its files

**Status:** Fixed (unverified)
**Found:** 2026-12-23, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7): 1 failure in 6,803 runs. The client made a second `c.bin` in a folder
that had one. The next rename of `c.bin` took the old file, so `z/b.txt` got the wrong bytes on
Drive, and the new file was left as `c.bin`.
**Where:** every reader of a folder's listing after `Core::ensure_children`: `serve_lookup`,
`serve_opendir` and `serve_readdir` in `crates/pdfs-fuse/src/filesystem.rs`, `Core::lookup_child`,
`Core::list_dir`, `Core::ensure_remote_folder`, `Core::pin_subtree_files`, and
`Namespace::authorize_replace` in `crates/pdfs-vfs/src/namespace.rs`.

**Repro:** `sim::daemon::tests::a_folder_whose_listing_is_dropped_under_a_request_keeps_its_files`,
which refreshes a folder over and over while it is looked up, listed and renamed over.

**Cause.** `ensure_children` makes a listing resident and lets go of the lock, and its caller takes
the lock again to read it. An event or a refresh that dropped the listing in between left nothing
to read, and "unknown" was read as "empty". A lookup answered `ENOENT` for a file that is there,
after which an open with `O_CREAT` made a second one. `readdir` and `pdfs ls` showed an empty
folder. A rename over a folder took it for empty and replaced it, with the files in it going to the
trash.

**Fix.** `Core::listed` lists the folder and reads the listing in one step, and lists it again when
it was dropped before it was read. On the dispatch loop, which must not wait for Drive, that second
listing is left to a worker. The check that a folder is empty, for a rename over it and for
`rmdir`, does the same (`Namespace::is_empty_folder`).

**Verified:** without the fix the simulation test fails in 5 of 5 runs, on the lookup, `readdir`,
`pdfs ls` and the replaced folder alike; with it, it passes in 10 of 10. The unit test
`a_folder_whose_listing_was_dropped_is_not_replaced_as_empty` covers the rename alone. That the
looped run hit this is read from its log and the code; the loop is too rare a failure to show it
gone.

---

### B349 — A deleted file stays on Drive when the request to trash it is lost

**Status:** Fixed (unverified)
**Found:** 2026-12-23, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7) on 4.4.3: 4 failures in 6,810 runs, each `no loss` with one deleted file
`only in Drive`. In each log the file's trash got no answer at least once, and then logged
`withdrawn create never landed; trash op satisfied`.
**Where:** `Drain::drain_trash` in `crates/pdfs-vfs/src/drain/trash.rs`

**Repro:** `sim::daemon::tests::a_withdrawn_create_whose_trash_was_lost_is_trashed_again`. Drive
makes a file and its answer is lost, the file is deleted, and the first request to trash it never
reaches Drive.

**Cause.** The trash of a withdrawn create names only the create's stand-in, and each attempt looks
for the node the create may have made (B151). An attempt that found it hid the node (B303) and then
asked Drive to trash it. When that request was lost, the next attempt looked again, and
`withdrawn_twin_in` passes over hidden nodes, since they are ones this mount trashed (B193). It
found nothing, and the hidden node counts as known for the name check of B315, so the trash was
taken for done.

**Fix.** Once the node is found, the queued trash is pointed at it, with the folder and name it has
on Drive (`Db::point_trash_at`), before the node is hidden and the request goes out. A retry is then
an ordinary trash of that node, also after a restart, as when a create's own answer names the node
(B129).

**Verified:** the simulation test fails without the fix and passes with it. Looping the same
simulation for the same four hours with the fix gave no such failure in 6,803 runs; in 264 of them
such a trash got no answer and was sent again. Two of those runs failed for other reasons.

---

### B348 — gnome-keyring crashed and asked for the password again while many pdfs commands ran

**Status:** Fixed (unverified)
**Found:** 2026-12-20, during 4.4.3 acceptance runs: the desktop asked to unlock the keyring in
the middle of a run. The journal showed five gnome-keyring 51.1 aborts in two days, each during an
acceptance run: `plain_negotiate: assertion 'session' failed` (once `aes_negotiate`), then
`g_variant_new: expected GVariant of type 'v' but received value has type '(null)'` and SIGABRT.
**Where:** `unlock_within` in proton-auth-rs (`crates/proton-auth-rs/src/secret_service.rs`),
which every keyring call of `pdfs_core::auth` goes through.

**Repro:** Under `dbus-run-session` with a throwaway gnome-keyring, keep it busy with searches and
send `OpenSession` from clients that close their connection without waiting for the reply. The
keyring aborts with the same messages. The desktop then has a new gnome-keyring with every keyring
locked, and the next program that needs a secret shows the unlock prompt.

**Cause.** gnome-keyring looks up the caller of `OpenSession` among its connected clients. A
client that has already left is not found, no session is made, and the reply is built from a NULL
value, which aborts the daemon. That is a gnome-keyring bug, also on its main branch. pdfs made it
likely: before each keyring call, `unlock_within` opened a new connection with a `plain` session,
whose calls dbus-secret-service gives up after 2 seconds. The acceptance suite runs many short
`pdfs` commands and two daemons, each reading the keyring, and kills commands that take too long.

**Fix.** Searching, reading the `default` alias and unlocking need no session. proton-auth-rs
0.6.1 does all of it on the bus directly, with 25 seconds per call, so the unlock opens no session
at all. The store's own session is opened once per process, as before.

**Verified:** against a throwaway gnome-keyring with `dbus-monitor` on the bus, the unlock sends
only `SearchItems`, `ReadAlias` and `Unlock`, answers at once when the keyring is open, and gives
up after its timeout when nobody answers the prompt. Not yet confirmed over a full acceptance run.

---

### B347 — A large photos library kept the daemon at full CPU on a slow machine

**Status:** Fixed (unverified)
**Found:** 2026-12-20, by cm-01 ([#347](https://github.com/narrrl/proton-drive-linux/issues/347)):
pdfs 4.3.1 on a ThinkPad T480s ran at 100% CPU for more than a day, logging `background timeline
refresh failed error=read photo metadata: proton api error RequestTimeout (http 408): no answer
within 20s` every 20 seconds.
**Where:** `Photos::refresh_timeline` and `spawn_timeline_refresh` in
`crates/pdfs-fuse/src/photos/timeline.rs`; the event loop in `crates/pdfs-fuse/src/background.rs`

**Repro:** A photos library whose metadata is not read yet, on a CPU where reading the metadata
of 150 photos takes longer than 20 seconds.

**Cause.** The timeline refresh reads photo metadata 150 photos at a time. Each request unlocks
every photo's keys and name, and it had the 20-second limit of an interactive call. On a slow CPU
a full chunk never finished in time. The refresh failed, and the event loop started it again at
the next poll, on the same 150 photos. The work was thrown away each time and never saved, so the
daemon stayed at full CPU without making progress.

**Fix.** A metadata request has the 60-second limit of a batch call. When one runs out of time,
the refresh halves the chunk, down to 10 photos, and asks again; a chunk that comes back quickly
doubles it again. The chunk size is kept for later refreshes. When a background refresh fails
anyway, the event loop waits 30 seconds before the next one, doubling to at most 30 minutes.

**Verified:** unit tests `only_our_own_limit_counts_as_no_answer` and
`failed_timeline_refreshes_back_off_to_half_an_hour`. Not yet confirmed by the reporter.

---

### B346 — An edit of a Proton Docs document in a mirror folder is refused on every pass

**Status:** Fixed (unverified)
**Found:** 2026-12-16, by André J while reviewing #299
([#305](https://github.com/narrrl/proton-drive-linux/issues/305)).
**Where:** `MirrorEngine` planning in `crates/pdfs-sync/src/mirror.rs`; `RemoteItem` in
`crates/pdfs-sync/src/model.rs`

**Repro:** Mirror a folder that holds a Proton Docs document. Its link file appears as
`notes.protondoc`. Write something else into that file.

**Cause.** The planner saw a local edit of a file and planned a new revision of it. Drive refuses a
revision of file bytes over a document, so the upload failed on every pass, and after five failures
the folder reported it as blocked. Nothing ever settled it.

**Fix.** The walk records which remote files are documents, and a saved walk keeps that (schema 53).
The planner keeps a local edit of a document as a conflict copy and puts the document's link back,
as for any other conflict. The edit is kept, and the folder matches Drive again.

**Verified:** the simulation test `a_mirror_edit_of_a_proton_document_is_kept_as_a_conflict_copy`,
which fails without the fix.

---

### B345 — A create gives up on a queued rename that is only slow, and lands as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-16, by André J in the simulation runs: `one_client_on_a_slow_link` seed 12
failed 3 of 69 runs, `one_client_on_a_flaky_link` seed 16 failed 2 of 55
([#298](https://github.com/narrrl/proton-drive-linux/issues/298)).
**Where:** `Drain::name_is_held` in `crates/pdfs-vfs/src/drain.rs`

**Repro:** Rename `c.bin` while a revision upload of it is queued, and make a new `c.bin`. Lose
one answer to the revision upload, so it backs off.

**Cause.** B138 made an op wait for a queued rename to free the name it wants, but only for
`NAME_HOLD_ATTEMPTS` (4) attempts, so that two files swapping names do not wait for each other
forever. The rename here was queued behind the upload that was backing off, so the new file used up
its four attempts and landed as `c (sync-conflict …).bin`, 0.36 s before the rename freed the name.

**Fix.** Past the four attempts, an op still waits for a queued rename that is not itself waiting
for a name, up to `NAME_HOLD_PATIENCE` (30) attempts, about a minute. Only renames that wait for a
name can be in a cycle, and those still end after four attempts. The rename's landing wakes the
waiting op at once.

**Verified:** the unit test `a_rename_waiting_for_a_name_itself_does_not_hold_one_past_the_short_wait`.

---

### B344 — A daemon started while gnome-keyring restarted could wait forever

**Status:** Fixed (unverified)
**Found:** 2026-12-19, acceptance run 7 on 4be48f9: gnome-keyring crashed (SIGABRT, `assertion
'client' failed`) during the durability restart. The new daemon logged nothing at all, and the run
stopped early when it never came back.
**Where:** `KeyringStore` in proton-auth-rs; `with_keyring` in `crates/pdfs-core/src/auth.rs`

**Repro:** Make gnome-keyring restart, so it comes back with the login keyring locked, as a daemon
starts and reads its session.

**Cause.** B341 bounded the unlock prompt that `KeyringStore` shows itself before a call. While
gnome-keyring was restarting, that unlock failed for another reason, which was logged at debug
level only, and the call went on to the store. By then the item was locked, so the store showed its
own unlock prompt, and dbus-secret-service waits a year for that one. The daemon read its session
before it logged anything, and sat there.

**Fix.** proton-auth-rs 0.4.0 runs every keyring call on its own thread when a prompt timeout is
set. A call that has not answered after the timeout and 15 s more fails as locked, and the
connection is dropped. The daemon then waits for the keyring as B341 set up: it says the keyring is
locked and asks again later.

**Verified:** proton-auth-rs `a_call_the_keyring_does_not_answer_in_time_fails_as_locked` and
`a_call_answered_in_time_goes_through`. A daemon started by hand against the locked keyring warned
after 60 s and kept waiting.

---

### B343 — A file deleted as its upload lands can be listed again

**Status:** Fixed (unverified)
**Found:** 2026-12-19, in acceptance run 6 on the integration of #328 and #331, in an on-demand
sync folder: the B48 case listed `moved in.txt` again after it was unlinked and the folder was
refreshed, and in the other folder `rm -rf` of the wide directory failed with `Directory not
empty`.
**Where:** `Listings::fetch` in `crates/pdfs-vfs/src/listings.rs`; `Db::queued_trashes_in` in
`crates/pdfs-store/src/db/ops.rs`

**Repro:** Create a file and delete it while its create is on the wire, then list its folder
before the create's answer arrives.

**Cause.** A create that a delete withdrew after it was sent may already have made its node on
Drive. The drain hides that node and trashes it once the create's answer lands (B129, B303). A
listing taken after Drive made the node and before the answer arrived had it under a uid nothing
here knew, and laid nothing over it: the queue held only the trash, under the create's stand-in
uid. The deleted file was listed again until the trash landed, so `rm -rf` found the folder not
empty.

**Fix.** A listing of an own folder leaves out every node a queued trash takes by uid, and a node
nothing here knows under a name a withdrawn create holds in the folder, under its name now or one
it was sent with. The queue is read before the hidden set, so the node is covered from the moment
it is deleted until its trash is retired.

**Verified:** `pdfs-vfs` `a_withdrawn_create_drive_already_made_is_not_listed` and
`a_node_a_queued_trash_takes_is_not_listed`, both failing without the fix.

---

### B342 — A file renamed while its create is sent takes its old name back when it lands

**Status:** Fixed (unverified)
**Found:** 2026-12-19, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7) with B337 to B339 fixed. One run in about 1,000 failed: `unlink
z/y/b.txt` answered `Permission denied`. A debug line in `upsert_node_tx` showed the row of the
file written as `b.txt` while a rename to `d` was queued, from `Db::finish_create`.
**Where:** `adopt_placeholder_row_tx` in `crates/pdfs-store/src/db/nodes.rs`

**Repro:** Create `b.txt`, and while its create is on the wire, rename it to `d`. Drive lists the
folder before the create's answer comes back, with the new file as `b.txt`. When the create is
retired, the file is listed as `b.txt` again, and `d` is gone.

**Cause.** A rename of a file whose create is still queued only rewrites the create (B142). When
the create was already sent, `Db::finish_create` queues a rename to the new name, and
`adopt_placeholder_row_tx` hands the placeholder's row to the uid Drive gave the file. A listing
taken before the create's answer had already stored that uid, as Drive had it: under the name it
was sent with. `adopt_placeholder_row_tx` keeps that row's node, as newer than the placeholder's,
name and parent included. The row then had the old name while the rename to the new one was
queued, and a folder lists a node a rename put there as its row has it (B164). In the run that
found it, a new `b.txt` was written into the landed file, its later rename and trash were sent
against a node already in Drive's trash, and the unlink of the new `b.txt` was refused.

**Fix.** `adopt_placeholder_row_tx` still keeps the listed node, but gives it the parent and name
of the newest rename queued on the row: the listing was taken before that rename reached Drive.

**Verified:** `db::tests::a_create_renamed_on_the_wire_and_listed_first_keeps_its_new_name`
renames a file whose create was claimed, stores Drive's listing of it under the sent name, and
retires the create. Without the fix the row is `b.txt` while the rename to `d` is queued (3 of 3
runs); with it, `d` (3 of 3 runs).

---

### B341 — A locked keyring left the daemon waiting forever to start or to exit

**Status:** Fixed (unverified)
**Found:** 2026-12-19, in the durability case of an acceptance run: the daemon was stopped and
never exited, and the restart timed out after 3 minutes.
**Where:** `keyring()` in `crates/pdfs-core/src/auth.rs`; `KeyringStore` in proton-auth-rs

**Repro:** Lock the login keyring (or let gnome-keyring restart without the login password), then
start the daemon, or stop one that has a session to save.

**Cause.** gnome-keyring crashed (SIGABRT, `gkd_secret_service_get_pkcs11_session: assertion
'client' failed`) while the stopping daemon saved its session. The keyring store saw the platform
failure and reconnected (B285), and the restarted gnome-keyring had the login collection locked.
The retried call asked the store, which showed the unlock prompt and waited for an answer for as
long as the process ran. Nobody answered, so the daemon never exited. A daemon started then hung
the same way reading its session, before it logged anything.

**Fix.** proton-auth-rs 0.3.1 adds `KeyringStore::prompt_timeout`: a locked item, or the default
collection, is unlocked first with a prompt that gives up after the timeout, and the call then
fails as locked (`NoStorageAccess`) without asking the store. The daemon, the app and the CLI wait
60 s, long enough to type the password. A daemon that cannot read its session at start waits and
asks again, from 5 s up to every 2 minutes, where it used to exit. Tokens it could not save on the
way out are kept in the kernel keyring (B61).

**Verified:** unit tests in proton-auth-rs over the mock store: an unanswered unlock fails the
call without connecting, and a reconnect unlocks again before it retries.
`pdfs-daemon` `a_locked_keyring_is_waited_on_and_asked_less_often`.

---

### B340 — An upload read back while Drive still shows the revision before keeps the old size

**Status:** Fixed (unverified)
**Found:** 2026-12-19, running the full sim suite on 1dc7432: B334's
`a_refresh_right_after_an_upload_keeps_the_revision_it_sealed` failed with `[("f.bin", 5)]` in
place of `[("f.bin", 18)]`. It failed in 7 of 88 runs on a loaded machine, on `main` and with
#325 and #326.
**Where:** `Drain::refresh_after_upload` in `crates/pdfs-vfs/src/drain/revision.rs`;
`DriveApi::upload_new_revision_from_dyn` in `crates/pdfs-drive/src/lib.rs`

**Repro:**
`sim::daemon::tests::an_upload_read_back_before_drive_shows_its_revision_keeps_the_new_size`.
Drive answers the two reads after a file's second revision with the first. Before the fix the
folder listed the file at 5 bytes, the first revision's size, in place of 18.

**Cause.** After an upload the drain reads the file back and takes the answer for the revision it
sealed: the tree, the cached content's stamp and B334's sealed note all come from it. Drive can
answer that read with the revision before, as it does a listing half a second after a commit
(B334). The drain could not tell: `upload_new_revision_from` dropped the revision id the SDK's
`upload_new_revision_sealed` returns. The note then said the sealed revision was the one it
replaced, so a listing still at that revision kept the old size. B334's test hit it when its
`pending()` check returned while the read-back was still on the wire, and the read-back took one
of the reads it set to answer behind.

**Fix.**
- `upload_new_revision_from` returns the `SealedUpload`, with the id Drive gave the revision.
- The read-back asks again every 0.5 s, for up to 10 s, while Drive answers with another
  revision. An answer still behind after that is handled like one that never came: the bytes
  are noted as sealed and unread (B320), and the tree keeps its stamp.
- B334's test waits for `drained()`, so its reads are answered behind only after the read-back.

**Verified:** the new test fails 3 of 3 runs without the fix and passes 3 of 3 with it. B334's
test passed 36 of 36 runs, three at a time, where it failed 1 of 36 before.

---

### B339 — A file moved out of a folder as the folder is listed comes back to it

**Status:** Fixed (unverified)
**Found:** 2026-12-18, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7). One run in about 2,600 failed with `truncate z/b.txt` answering
`ENOENT` a few seconds after `rename c.bin -> z/b.txt` succeeded. A debug line showed the listing
of the old folder moving the node back, under its old name.
**Where:** `Listings::fetch` in `crates/pdfs-vfs/src/listings.rs`

**Repro:** Move a file into a folder that is not on Drive yet, so the move waits in the queue.
The old folder is listed, and the move lands while Drive's answer is on the wire.

**Cause.** A listing of a folder of the account lays the queue over Drive's answer (B132): files
queued into the folder are added, and files queued away from it are taken out. It reads the queue
before Drive is asked as well as after, so a create that lands meanwhile is kept (B166), but it
only took out what was still queued away after Drive answered. A move that landed in between had
left the queue by then, while Drive's answer was from before it landed and still had the file in
the old folder. The tree took the listing and put the file back there, under its old name. The
new path was not found, and the old one was back.

**Fix.** A file queued away from the folder when Drive was asked, and no longer queued after, is
taken out of the answer too if the database has it in another folder now. One moved back in the
meantime is in this folder in the database, and is listed.

**Verified:** `sim::daemon::tests::a_listing_taken_before_a_move_away_lands_leaves_the_file_moved`
moves `f.txt` into a folder whose create is held, holds Drive's answer to the root's listing, and
lets the move land before the answer goes on. Without the fix the root has `f.txt` again (3 of 3
runs); with it, the file is only in `z` (3 of 3 runs).

---

### B338 — A change written to the database after a newer one can undo it

**Status:** Fixed (unverified)
**Found:** 2026-12-18, [issue #320](https://github.com/narrrl/proton-drive-linux/issues/320),
looping the simulation `one_client_on_a_slow_link` (profile `one-client-wifi`, seed 7) with a check
in `upsert_node_tx` that logged a row written with another name than the node's queued rename.
**Where:** `StateGuard::drop` in `crates/pdfs-vfs/src/tree.rs`; `Core::apply_size_upgrade` in
`crates/pdfs-fuse/src/sizes.rs`; `Drain::enqueue_staged_write` in
`crates/pdfs-vfs/src/drain/commit.rs`

**Repro:** A file's upload lands, or its folder's sizes are counted, while the file is renamed. With
B337 fixed, a write put the old name in the node's row after the rename was queued in 6 of 2,585
runs of the loop, and one of those runs ended with a conflict copy.

**Cause.** A guard changes the tree under its lock and writes the rows it owes after it lets the
lock go, so that a large listing does not hold the lock while SQLite writes. Two guards could then
write in the other order than they changed the tree: the one that held the lock first could write
last, and its row had the name from before the other's rename. Folder sizes and
`enqueue_staged_write` did the same with nodes they copied under the lock and wrote after it,
outside the guard. A listing of the folder lays the queued rows over Drive's answer (B166), so the
old name came back, and a write to the new one made a conflict copy (B337 closed one way in).

**Fix.** A guard with writes takes a turn under the lock and writes when the turns before it have.
The lock is still let go before the writes; only writers wait for each other, and they already share
one connection. Folder sizes write through the guard, and `enqueue_staged_write` through
`StateGuard::finish_with`, which still returns the write's error.

**Verified:** `tree::tests::guards_write_through_in_the_order_they_held_the_lock` lets a guard write
5,000 rows and then a node, while a second guard writes the node after it. Without the fix the row
keeps the first guard's name (5 of 5 runs); with it, the second's (5 of 5 runs).

---

### B337 — A file renamed as its upload lands can get its old name back

**Status:** Fixed (unverified)
**Found:** 2026-12-18, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7) with B329 to B333 fixed. About one run in 1,200 failed the no-loss
check: `b.txt` on Drive kept the old content, and the new one was in a conflict copy.
**Where:** `Drain::queue_rename_authorized` in `crates/pdfs-vfs/src/drain/enqueue.rs`

**Repro:** Write `d`, and while its upload is on the wire, `mv d b.txt` over an older `b.txt`.
The upload lands a few milliseconds after the rename is queued. The folder is listed again after
the rename has landed, and a write to `b.txt` then makes a new file, kept as a conflict copy.

**Cause.** A queued rename put its op in the queue first, and moved the node in the tree after,
under the tree's lock. An upload that landed in between held the lock, saw the rename queued, and
kept the name the tree still had as the user's (`Drain::place_landed`, B146, B172): the old one.
It wrote that name to the node's row when it let the lock go, and that write could reach the
database after the rename had written the new name. The row then had the old name while the
rename was queued, and after it landed. A listing of the folder lays what the queue held when it
began over Drive's answer (B166). Drive had the new name, but the listing took the row's, and
put the file back under `d`. `b.txt` was then not found, and the next write to it made a new
file, which Drive refused under that name and kept as a conflict copy.

**Fix.** The rename op is queued under the same guard that moves the node in the tree, so whoever
holds the lock sees both or neither.

**Verified:** `standalone::tests::a_queued_rename_is_queued_and_in_the_tree_at_once` holds the
tree's lock while a rename is queued over a queued one, and compares the queued name with the
tree's. Without the fix the queue has `b.txt` while the tree still has `c` (fails every run);
with it they agree (5 of 5 runs). In the loop that found it, a write put the old name over a
queued rename about once in 44 runs before the fix, and 6 times in 2,585 runs after it. Four of
those 6 came from a landing and two from folder sizes (`apply_size_upgrade`). Each had read the
tree before the rename and reached the database after the rename was queued, which is issue #320
and not this window. One run failed for it.

---

### B336 — A restart during a sync pass showed the folder as a sync error

**Status:** Fixed (unverified)
**Found:** 2026-12-19, in the account run before 4.4.1. A restart case stopped the daemon while a
mirror pass was uploading an 8 MiB file. The shutdown waited its 10 s for the pass and went on
without it, and the next start logged `sync: folders left syncing by the last run set to error`.
The run took the folder's `error` for a failed pass and stopped.
**Where:** `Db::sync_folders_reset_syncing` in `crates/pdfs-store/src/db/sync.rs`, called when
the engine starts in `crates/pdfs-sync/src/mirror/engine.rs`

**Cause.** B294 made the engine move a folder left in `syncing` out of that state when it starts,
since its next pass can be hours away. It chose `error`. A pass cut short by a restart, or by a
shutdown that did not wait for it, has not failed: the next pass carries on from where it
stopped. Until then the app showed "sync error", the folder counted as one that needs attention,
and `pdfs diagnose` warned about it. A real error in the next pass did not notify either, as the
folder was already in `error`.

**Fix.** The engine sets such a folder to `interrupted`. The app shows "waiting to resume sync",
and the folder does not count as needing attention. It is not `idle`, so a switch to on-demand
still waits for a pass that finishes.

---

### B335 — A refresh and a restore left the kernel showing the old file for up to 30 s

**Status:** Fixed (unverified)
**Found:** 2026-12-19, reading why `pdfs versions lists and restores an earlier revision` took 34 s
in the account run before 4.4.1. The restore went out at 23:58:42; the daemon downloaded the file
once, 0.4 s later, and then neither listed the folder nor read the file again until 23:59:07,
though the case ran `pdfs refresh` and read the file about once a second.
**Where:** `Core::refresh_dir` in `crates/pdfs-fuse/src/requests.rs`; `Revisions::restore` and
`Core::content_replaced` in `crates/pdfs-fuse/src/revisions.rs`

**Repro:** `sim::daemon::tests::a_refresh_shows_another_devices_revision_at_once`. Another device
writes a longer revision of a file this mount has read; no event brings it, and the folder is
refreshed. Before the fix a stat of the file still gave the old size, 5 bytes instead of 31.

**Cause.** Two gaps.
- `pdfs refresh` (and the app's Refresh) dropped the daemon's listing of the folder only. The
  kernel keeps entries and attributes for `TTL` (30 s), so a stat or open of a name it knew never
  reached the daemon, and the folder was not listed again until the entry expired.
- Drive applies a restore in the background. The read right after the restore got the old
  content, which was cached again, and the tree and the kernel kept the old size.

**Fix.** A refresh drops the kernel's entries of the folder's children too, so their next lookup
lists the folder again. A restore asks Drive for the file's active revision before it sends the
restore, and afterwards waits up to 10 s, asking every 0.5 s, for a different one. It then drops
the cached content, the parent's listing and the kernel's entry of the file. If Drive has not
applied it by then, the event of the swap still brings it, as before.

---

### B334 — A refresh right after an upload can show the file at its old size

**Status:** Fixed (unverified)
**Found:** 2026-12-19, in the account run before 4.4.1. `a write made while the daemon is frozen
lands once it thaws` failed on one on-demand folder of four: "the file is 0 bytes after the thaw,
expected 3145735". The daemon log has the revision committed at 00:18:56.958 (`pending upload
landed … len=3145735`), and the case's `pdfs refresh` listing the folder 0.5 s later.
**Where:** `Listings::stamp_pending_sizes` in `crates/pdfs-vfs/src/listings.rs`, and
`WriteState` in `crates/pdfs-vfs/src/writes.rs`

**Repro:** `sim::daemon::tests::a_refresh_right_after_an_upload_keeps_the_revision_it_sealed`.
A file's second revision lands; the next reads of it answer with the first, and the folder is
refreshed. Before the fix the daemon listed it at 5 bytes, the first revision's size, instead of
18.

**Cause.** Drive answered the listing with the revision before the one it had just committed.
The read-back after the upload saw the new revision (B317), but a refresh drops the folder's
listing and takes it again, and the new listing put the old revision's size in the tree. The
file then read back short, here empty, until the folder was listed again. A queued write's size is
laid over a listing (B11), but nothing covered a revision that had already landed.

**Fix.** When an upload lands, `WriteState::note_sealed` keeps the node as read back and the
revision it replaced, for `SEALED_LISTING_WAIT` (60 s). Every listing goes through
`stamp_pending_sizes`, which now first calls `WriteState::lay_sealed_over`: a file listed at the
replaced revision, or with none, gets the sealed revision's size and stamp. A file listed at the
sealed revision, or at a revision this mount does not know, which is another device's write, is
left as Drive lists it, and the note is dropped. A restore of an earlier version from this
mount drops it too, since it may bring back the replaced revision. One from another device within
the 60 s shows once the note expires.

The fake drive's `answer_reads_one_revision_behind` answers reads of a file with the revision
before its newest.

---

### B333 — A create retried before Drive lists its node lands twice, or as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-17, by looping `one_client_on_a_slow_link` (`one-client-wifi` seed 7). In
about 2,300 runs, 2 left a renamed file on Drive under its old name (`z/f.txt: only in Drive`),
and 1 landed a new file as `a (sync-conflict …).txt` next to an empty `a.txt`. In each, the file's
create had lost its answer (`RequestTimeout`) and was retried a moment later. A run with a log
line in `Drain::adoptable_twin` showed why: `none listed … name="f.txt" names=["b.txt=…"]`, the
folder's listing did not have the node yet.
**Where:** `Drain::create_local_node` in `crates/pdfs-vfs/src/drain/create.rs`

**Repro:** `sim::daemon::tests::a_file_renamed_after_its_create_lost_its_answer_lands_once_before_it_is_listed`
and `a_create_retried_before_its_node_is_listed_is_not_a_conflict`. Drive lists a new node 5 s
after it answers. A create of `f.txt` reaches Drive and loses its answer; in the first test the
file is then renamed to `g.txt`. Before the fix both failed 3 of 3: Drive held `f.txt` and
`g.txt` with the same bytes, or `f.txt` and `f (sync-conflict …).txt`.

**Cause.** The same as B315, on the create's retry. The retry looks for the node an earlier
attempt made in the folder's listing (B127, B184), and Drive lists a new node a moment after it
answers the create. The profile's listings lag by 800 ms, and the retry came sooner, after the
link came back. Under a new name, it found no node where the file was sent before and made a
second one. Under the same name, Drive refused the name, the listing had no node under it, and
the retry took its own node for someone else's and landed under a conflict name.

**Fix.** When the retry finds no earlier node, it asks the same question as the trash of a
withdrawn create (`Drain::sent_create_unlisted`, split out of
`Drain::withdrawn_create_unlisted`): is a name the create was sent under taken on Drive, with no
node this mount knows listed under it, less than `UNLISTED_CREATE_WAIT` (60 s) after the create
went out? Then it fails and retries, and adopts the node once it is listed. A listed node it
would adopt under a name it was sent with before counts too; under the name it is sent with now,
the create itself finds and adopts it.

**Verified:** Seed-7 loop, six at a time for two hours: before the fix, 3 of about 2,300 runs ended
this way; with all six fixes, none of 1,820. The same seed-7 loop with all six fixes (#314, B134,
B275, B331, B332, B333), six at a time for two hours, failed 1 of 1,820 runs, in a way none of them
covers (a new `b.txt` landed as a conflict copy after `rename d -> b.txt` replaced the old one).

---

### B332 — A new file under a name a lost create was sent as lands as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-17, by looping `one_client_on_a_slow_link` (`one-client-wifi` seed 7): 3 of
about 1,700 runs failed with `z/y/d (sync-conflict …)` on Drive and no `z/y/d`. In each kept
daemon log another file's create had lost its answer (`RequestTimeout`), and a new `z/y/d` then
logged `name is taken remotely; creating under a conflict name`. The steps show that file made
in `z/y`, renamed to `d` and then away from it.
**Where:** `Drain::drain_local_node` in `crates/pdfs-vfs/src/drain/create.rs`, and
`wake_ops_waiting_for_tx` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** `sim::daemon::tests::a_new_file_under_the_name_a_lost_create_was_sent_as_keeps_it`.
A create of `f.txt` reaches Drive and loses its answer. Offline, the file is renamed to `g.txt`
and a new `f.txt` is written. Before the fix it failed 4 of 8 runs: Drive held `g.txt` and the
new file as `f (sync-conflict …).txt`.

**Cause.** The node the lost answer left keeps the name it was sent with until the retry adopts
it and the rename follows (B184). Nothing told the new file's create so: the record of where a
create was sent is only read for the op itself, and a create on the wire counts only while its
attempt runs. So the new create was sent, found the name taken, and after its waits landed under
a conflict name. Its waits went by in milliseconds, too, because its own failure woke it again
(`Db::wake_ops_waiting_for` only knew of a queued trash or rename).

**Fix.** A create is not sent while another queued create was sent under the same name
(`Db::has_create_sent_as`), for as many attempts as it waits for a rename
(`NAME_HOLD_ATTEMPTS`). Waking the ops that wait for a name leaves them alone while such a create
is queued.

The wait is before the create is sent, not after Drive refuses it. A first version that waited
only after the refusal failed 1 run in 8 the other way: while the new create was on the wire,
the retry left the node alone, as one the new create might be making (B147), and made a second
file under the new name, so Drive held the old file twice.

**Verified:** Seed-7 loop, six at a time for two hours: with #314, B134 and B275, 3 of 1,706 runs
ended this way; with all six fixes, none of 1,820. The same seed-7 loop with all six fixes (#314,
B134, B275, B331, B332, B333), six at a time for two hours, failed 1 of 1,820 runs, in a way none of
them covers (a new `b.txt` landed as a conflict copy after `rename d -> b.txt` replaced the old
one).

---

### B331 — A deleted file's trash took a new file's node on its way to Drive for its own

**Status:** Fixed (unverified)
**Found:** 2026-12-17, by looping `one_client_on_a_slow_link` (`one-client-wifi` seed 7): 2 of
about 2,300 runs failed with `z/y/d (sync-conflict …)` on Drive and no `z/y/d`. Both daemon logs
have `a withdrawn create had landed unanswered; trashed it … twin=simvol~L16 name="f.txt"`, and
then `pending create landed … real=simvol~L16 name="d"` for a new file sent as `f.txt` and
renamed to `d`, whose next write found its node `trashed remotely`.
**Where:** `Drain::withdrawn_twin_in` in `crates/pdfs-vfs/src/drain/trash.rs`

**Repro:** `sim::daemon::tests::a_withdrawn_create_leaves_a_new_file_whose_create_is_on_the_wire`.
A create is sent as `f.txt` and refused, and the file is renamed to `q`. A new, empty `f.txt` is
sent, and its answer held. `q` is deleted, and its trash runs while the answer is held. Before
the fix it failed 4 of 4: the new file's node went to the trash, and Drive held nothing.

**Cause.** The trash of a deleted file whose create was sent looks in each folder and name the
create was sent under for a node the create made without an answer, and trashes it. It takes an
empty file made after the create was first sent for one. A new file sent under the same name
whose answer is still on the way is exactly that: it is not in the tree yet, and nothing is
queued for its uid. `adoptable_twin` already skips a name another create on the wire was sent
under (B147); the trash did not.

**Fix.** Both ask `Drain::another_create_sent_as`, and the trash leaves such a node alone.

To hold the new file's answer, the fake drive's `hold_reply_to_next_create` now also holds the
answer to an empty file's create, and a create Drive refuses no longer uses up the hold.

**Verified:** Seed-7 loop, six at a time for two hours: with #314 alone, 2 of 2,299 runs ended this
way; with all six fixes, none of 1,820. The same seed-7 loop with all six fixes (#314, B134, B275,
B331, B332, B333), six at a time for two hours, failed 1 of 1,820 runs, in a way none of them covers
(a new `b.txt` landed as a conflict copy after `rename d -> b.txt` replaced the old one).

---

### B330 — A new folder whose create lands while its parent is listed loses what is made in it

**Status:** Fixed (unverified)
**Found:** 2026-12-17, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7) with B329 fixed. About one run in 1,200 failed with
`rename z/y/d -> z/y/f.txt` answering `ENOENT`, a moment after the folder `z` landed.
**Where:** `Core::list_children` in `crates/pdfs-fuse/src/listing.rs`

**Repro:** Make the folder `z`, and `z/y` in it, while the create of `z` is on the wire. The
root's listing is dropped by an event and listed again. It reads the queue while `z` is still
queued, and the create of `z` lands before the listing is put in the tree. Making anything in
`z` by its path then fails with "parent folder not found", and a lookup of `z/y` can fail.

**Cause.** A listing of a folder of the account's own reads what the queue holds for it, then
takes the tree's lock to put it in (B132, B166). A create that lands in between gives its node
the real uid, first in its row (`Db::finish_create`), then in the tree (`Drain::retire_create`,
`Drain::adopt_real_uid`). The listing still held the node under its stand-in uid, which the tree
no longer knew. It was put in as a node of its own, under a new inode and a new row, and it
replaced the folder in its parent. Lookups of `z` found that inode: what was made in `z` by its
path went to a parent Drive never had. In the run that was kept, the landing put the real uid
on the new inode and the old one was left with `z/y` in it, so `z/y/d` was not found.

**Fix.** The drain counts each create that lands, right after its row has the real uid. A
listing reads the count before it reads the queue. When the count has moved by the time the
listing is put in the tree, and the listing holds a stand-in that has no row any more, the
listing answers `EAGAIN`, and `ensure_children` takes it again (B159), which finds the node as
it landed. A listing with no landing in between does not touch the database under the lock.

**Verified:** `sim::daemon::tests::a_listing_taken_before_a_new_folder_lands_keeps_what_is_in_it`
holds the root's listing after it has read the queue (`DriveApi::listed`, a new hook for a
simulation, like `DriveApi::landing`), lets the create of `z` land, and makes a folder in `z`
through the daemon. Without the fix that is refused with "parent folder not found" (2 of 2
runs); with it the folder reaches `z` on Drive and the database lists `z` once, with both
folders in it (4 of 4 runs). The seed-7 loop with the fix, eight at a time for two hours, had no
`rename … ENOENT` in 2,299 runs, against 2 in 2,433 before it.

---

### B329 — A file moved into a folder not yet on Drive can lose its new name to a listing

**Status:** Fixed (unverified)
**Found:** 2026-12-16, looping the simulation `one_client_on_a_slow_link` (profile
`one-client-wifi`, seed 7). About one run in 800 failed with `ENOENT` on a file just renamed or
moved: `truncate z/b.txt to 21`, `unlink a.txt`, `rename d -> b.txt`, `rename z/y/d -> z/y/f.txt`.
**Where:** `Drain::queue_rename_authorized` in `crates/pdfs-vfs/src/drain/enqueue.rs`

**Repro:** `c.bin` is on Drive. Make the folder `z` next to it and, before its create lands,
`mv c.bin z/b.txt`. While the move is queued, the listing of the folder `c.bin` was in is dropped
and listed again. `z/b.txt` is then not found, and `z/c.bin` is the moved file.

**Cause.** The same as B135, on the queued path. A move into a folder that is not on Drive yet is
queued, and the queue moves the node in the tree with `State::rename_in_place`. It took the inode
lock directly (`tree.lock()`), not through the guard that writes what a mutation owes the
database when the lock is released. So the queued rename op was in the database, but the node's
row was still in its old folder under its old name, until some other thread released a guard.
A listing of the old folder in that time reads what the queue holds for it
(`Db::queued_children`): a node with a queued rename whose row is in the folder counts as moved
in. The listing put the node back in the old folder under its old name, in the tree and in the
database. The destination folder still held the inode, now under the old name. In the run that
was kept, `z/b.txt` became `z/c.bin`, a new `z/c.bin` truncated it, and `unlink z/c.bin` sent it
to the trash.

**Fix.** The move goes through the guard, so the row has moved before the rename answers.

**Verified:** `standalone::tests::a_queued_move_is_in_the_database_when_the_rename_returns`
moves a file on Drive into a folder whose create is queued, and asks the database what the old
folder holds. Without the fix it still lists the file under its old name; with it, the file is
moved out. The
simulation loop on seed 7, eight at a time for two hours each, failed with `ENOENT` 3 times in
2431 runs before the fix and 0 times in 2428 runs after it.

---

### B447 — A save on a full disk fails although the cache then gives way

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading what a write does on a full disk, after B437
**Where:** `Files::write` in `crates/pdfs-vfs/src/files.rs`

**Repro:** Fill the disk while the cache holds files that are not kept offline, and copy a file into the mount. `cp` fails with "No
space left on device". The same command run again works.

**Cause.** A write that finds the disk full makes the cache free 256 MiB, but only for the next one (B28, B437). The write itself was
answered with `ENOSPC`, and a program gives up at that.

**Fix.** The write is tried once more when the cache gave something back. A sync that finds the disk full is not repeated: the system
may have dropped the bytes, and a second sync would then succeed without them.

**Test:** `cache::tests::a_write_on_a_full_disk_is_tried_again_once_the_cache_gave_way`.

---

### B328 — A file in a freshly listed large folder read back with zeros after its end

**Status:** Fixed (2026-12-17)
**Found:** 2026-12-16, the acceptance suite on test accounts (`My files`, `pdfs trash, restore
and delete-forever round trip`): `trashed-831c6b97.bin after the restore: got 307266 bytes,
expected 307207; got the expected content plus trailing data`. The case's Drive calls show three
cheap enumerations taking 25.6 s and seven size fetches 35.4 s on a busy machine.
**Where:** `Core::upgrade_sizes_for_parent` and `Core::run_size_upgrade` in
`crates/pdfs-fuse/src/sizes.rs`, `lookup`/`getattr` in `crates/pdfs-fuse/src/filesystem.rs`

**Repro:** A folder of about 90 files in `My files`. Trash one file with `rm`, then `pdfs restore`
it and `pdfs refresh` the folder. Read the file through the mount: it is 59 bytes longer than
written, and the extra bytes are zeros.

**Cause.** The refresh lists the folder cheaply, so every file in it gets its ciphertext size,
and starts one size upgrade for the folder. The restored file's `lookup` joins that upgrade and
waits up to 10 s for its own size. The upgrade fetched the folder in requests of up to 150 nodes,
one key derivation each, in listing order. With 87 files that one request outlasted the wait, so
the `lookup` answered with the ciphertext size and the kernel cached it for 30 s. The read itself
settles the real size and returns 307207 bytes, but the kernel reads up to the size it holds and
fills the rest with zeros.

**Fix.** A `lookup` or `getattr` that waits on an upgrade asks for its own node first: the
upgrade fetches the nodes asked for in its next request, ahead of the rest of the folder, and
requests are 32 nodes. A reply that still carries a ciphertext size, because the wait ran out
anyway, is kept by the kernel for 1 s instead of 30 s, so the next `stat` asks again.

**Verified:** `sizes::tests::a_node_a_stat_waits_on_is_fetched_before_the_rest_of_its_folder` and
`sizes::tests::a_wanted_node_outside_the_batch_is_fetched_too`. On 2026-12-17 the acceptance
suite passed on test accounts A and B with a release build of `368406b5` (194 passed, 34 skipped,
none failed); `pdfs trash, restore and delete-forever round trip` read the restored file back at
307207 bytes on `My files`.

---

### B314 — A Proton Docs document fails every read with `EIO`

**Status:** Fixed (unverified)
**Found:** 2026-12-14, on 4.3.1: a double-click on a document in Dolphin asked which program to use.
**Where:** `crates/pdfs-drive/src/documents.rs`; `content_access` in `crates/pdfs-vfs/src/tree.rs`

**Repro:** Create a document on drive.proton.me and read it in the mount. The log shows `the
revision's block table disagrees with the node size` with `fsize=1059 reader_size=0`.

**Cause:** A document has no file content. Its revision has no blocks and no claimed size, so the
size on storage was shown, and no read could match it. Nor has it an extension on Drive, and on a
FUSE mount KDE goes by the extension alone.

**Fix:** The `Documents` adapter gives a document a link to it on docs.proton.me as its content, and
the extension Proton's other clients use, which it takes off again in every name sent to Drive.
`represent_files` does the same once to the nodes an older version stored. The packages install the
file type and `pdfs open-document`, which opens only docs.proton.me. The content is read-only in the
mount, and a synced folder's edit of the link is refused before it can replace the document.

**Verified:** `documents::tests` in `pdfs-drive` and
`a_proton_document_opens_as_a_link_and_refuses_writes` in `pdfs-fuse`. Opened from a simulated mount
with KIO 6.32's `OpenUrlJob` (2026-12-14).
### B326 — A name a rename on the wire landed under read as free while the next rename waited

**Status:** Fixed (unverified)
**Found:** 2026-12-16, `wifi` seed 14 in a night of replays with B322-B325 applied: `L4` was
renamed to `e.md` and moved to another folder while that rename was on the wire. The first landed
(`pending rename landed uid=simvol~L4 name=e.md`), and a new `e.md` made in the root found the name
taken and landed as `e (sync-conflict …).md`, a second before the second rename moved `L4` away.
**Where:** `Db::finish_rename` in `crates/pdfs-store/src/db/ops.rs`, `Drain::drain_rename` in
`crates/pdfs-vfs/src/drain/rename.rs`

**Repro:** `sim::daemon::tests::a_name_a_rename_on_the_wire_lands_under_waits_for_the_rename_behind_it`
holds the node read each rename starts with. On `main` the new file became a conflict copy.
`db::tests::a_rename_behind_one_that_landed_starts_where_that_one_put_the_node` holds the row.

**Cause.** A rename does not replace one already claimed (`enqueue_op`), so a rename made while
another is on the wire is a row of its own, and `enqueue_rename` gave it the claimed row's start.
Once the claimed one landed, the node was under the name it put it, but the row behind still said
it started under the name before. A create of the landed name asks `has_pending_move_from` whether
a queued rename frees it, and that compares with the row's start: it did not wait.

**Fix.** A rename that lands starts the node's queued rename from where it put the node.

**Verified:** the two tests above.

---

### B322 — A write queued over an upload that was not read back forked after a restart

**Status:** Fixed (unverified)
**Found:** 2026-12-15, `one_client_on_a_flaky_link` (`one-client-flaky`) seed 6 on `main` after
#288, and 3 of the 10 seed-4 failures kept for B320: an upload logged `refreshing metadata after an
upload failed`, the daemon restarted with a newer write of the file queued, and that write logged
`queued write conflicts … based on revision rev2, remote now at rev6`.
**Where:** `Drain::refresh_after_upload` and `revision_changed` in
`crates/pdfs-vfs/src/drain/revision.rs`

**Repro:** Write a file, hold its upload's read-back, write it again, lose the read-back, and
restart before the newer write drains.
`sim::daemon::tests::a_write_queued_over_an_upload_not_read_back_survives_a_restart` failed 5 of 5
runs on `main`: Drive kept the upload's bytes and the newer write landed as `f (sync-conflict …).txt`.

**Cause.** The newer write was queued while the upload was on the wire, so it is based on the
revision before. When the read-back fails, only `DrainState::sealed_unread` says the revision Drive
now holds is ours (B157), and that lives in memory. A restart forgot it, the write found a revision
it did not know, and forked a copy of the user's own file.

**Fix.** When the read-back fails and a newer write is queued, its sidecar is rebased onto the
upload, in memory and in the database (`Drain::rebase_pending_onto`): the base is the upload's
size and SHA-1, the only things known about the revision. `revision_changed` compares such a base,
with no revision id, by the bytes Drive reports.

**Also.** A newer write made while the upload was still on the wire replaces its op and discards
its blob, but the upload may have read it all and land. With the blob gone, its bytes could not be
hashed, so neither the note in memory nor the sidecar said the revision was ours, and the newer
write forked at once (`one-client-flaky` seed 6, with the fix above applied). The upload now keeps
a handle on what it sends and hashes through it. Repro:
`sim::daemon::tests::a_write_that_replaced_an_upload_landing_unread_is_not_a_conflict`, which
uses a new `FakeClient::hold_next_revision`; it failed 3 of 3 before this and passes 5 of 5.

**Verified:** the sim test above passes 20 of 20 with the fix; a unit test,
`a_base_known_only_by_its_bytes_is_compared_by_them`, covers the comparison.

---

### B324 — A new file deleted while open came back under its name

**Status:** Fixed (unverified)
**Found:** 2026-12-16, in a night of replays under load. `wifi` seed 14: a rename of `y/d`
answered `EBUSY` (`queued create vanished under a rename uid=local~39`), right after `offline:
listing a folder from what the DB knows`. `one-client-flaky` seed 13, 6 runs: a restart came
right after `unlink x/x/e.md while open`, and the file made again under the name wrote into the
deleted one (`local node was unlinked before creation; dropping revision`), so Drive never got it.
**Where:** `Drain::withdraw_queued_ops` in `crates/pdfs-vfs/src/drain/enqueue.rs`,
`Db::tombstone_withdrawn` in `crates/pdfs-store/src/db/nodes.rs`

**Repro:** `sim::daemon::tests::a_new_file_deleted_while_open_stays_out_of_its_folder`: offline,
make `y/d`, open it, delete it, make `y/d` again, and drop the folder's cached listing. On `main`
the folder listed `d` twice. `db::tests::a_withdrawn_node_s_row_is_no_child_of_its_folder` holds
the row's state.

**Cause.** A node removed while a handle has it open keeps its row until the final close. A node
on Drive is hidden through its queued trash; a new file, whose create is only withdrawn, had
nothing to say it was gone, and its row still read as a live child of its folder. A listing read
from the database, or the tree rebuilt after a restart before the close, put it back under its
name, ahead of the new file of that name.

**Fix.** Withdrawing a node's ops marks its row trashed. Listings and the restart skip trashed
rows; the row keeps its local id, which tells a create that landed meanwhile (B176), and goes at
the final close as before.

**Verified:** the two tests above.

---

### B325 — A create renamed after it was sent left a name free that its trash still looked under

**Status:** Fixed (unverified)
**Found:** 2026-12-16, `wifi` seed 19, 3 runs in a night of replays under load: `local~34` was
sent as `y/d`, lost its answer, was renamed to `a.txt` and deleted. `local~94`, renamed to `y/d`,
then found `y/d` taken and adopted it (`the name is held by our own unanswered create`), and the
withdrawn create's trash took the same node (`a withdrawn create had landed unanswered; trashed it
uid=local~34 twin=simvol~L7`). Drive lost `x/z/d`.
**Where:** `Db::has_withdrawn_create` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** `db::tests::a_withdrawn_create_holds_the_name_it_was_sent_under`: a create sent as
`d`, renamed to `a.txt` and withdrawn. On `main` `d` did not wait for its trash.

**Cause.** B151 makes a create wait while a withdrawn create's trash is queued under its folder
and name, because the trash finds that create's node by them. B184 lets the trash look under every
folder and name the create was sent with, but the wait still checked only the trash's own name,
the file's name at the delete. The name it was sent under was free for a create, which adopted the
withdrawn create's node as its own lost answer.

**Fix.** The wait also matches the folders and names the withdrawn create was sent with.

**Verified:** the store test above.

---

### B327 — Listing a shared folder after its owner renamed something in it panicked

**Status:** Fixed (2026-12-16)
**Found:** 2026-12-16, the first two-account run of the acceptance suite (`shared editor folder`,
`a rename by the owner while the member reads the file`). The member's `readdir` of the folder
answered EIO for a minute; its log showed `panicked at crates/pdfs-fuse/src/listing.rs:320:36:
foreign refresh has a generation` and `Reply not sent for operation …, replying with I/O error`
for each try.
**Where:** `Core::list_children` in `crates/pdfs-fuse/src/listing.rs`

**Repro:** Account B shares a folder with A as editor. A lists it. B renames a file in it. Within
a minute of A's listing, A lists the folder again: every `readdir` fails with EIO until the
folder's 60 s freshness runs out.

**Cause.** A shared folder's listing is published only if no newer one replaced it meanwhile,
checked against a generation counter read before the fetch. The counter was read only when the
fetch was a refresh of a stale listing. The owner's rename dropped A's cached listing while the
folder was still fresh, so the next listing was a first listing of a shared folder: it carried no
generation, and the check's `expect` panicked the mount thread.

**Fix.** Every shared folder's fetch reads the generation, and the publication no longer unwraps
it or the freshness key.

**Verified:** `tests::a_shared_folder_listed_again_after_an_owner_change_does_not_panic`, and on
2026-12-16 the acceptance suite's share cases on two test accounts with this build: all five
passed, B34 and B34b too, and the daemon logged no panic.
### B323 — A file deleted while its create was on the wire stayed on Drive when the first trash failed

**Status:** Fixed (unverified)
**Found:** 2026-12-16, `three_clients_one_writer_each` (`three-clients`) seed 19, 4 runs in a night
of replays under load: `a create landed after its file was deleted; trashing it … real=simvol~L8`,
then `trashing a withdrawn create failed; queued … no answer`, and the retry logged `withdrawn
create never landed; trash op satisfied uid=local~14`. Drive kept `b.txt` with the deleted file's
bytes.
**Where:** `Db::finish_create` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** `db::tests::a_withdrawn_create_s_trash_names_the_landed_node_while_the_placeholder_row_remains`:
a create withdrawn while it uploads, with the placeholder's node row still there, and the trash
sent at once failing. The retry claimed the trash under the placeholder's uid on `main`.

**Cause.** B129 points the trash at the landed node by setting the row's `uid`, but the row's `lid`
still named the placeholder, whose row the delete leaves for now. Every read of a queued op takes
the uid through its `lid` first (`UID_NOW`), so the retry got the placeholder's uid back. A trash of
a local uid is a withdrawn create's (B151), which looks for its node by name, did not find it, and
was satisfied.

**Fix.** `finish_create` recomputes the row's local ids after pointing it at the landed node, as the
path that queues a new trash already did.

**Verified:** the store test above.

---

### B321 — A mirror folder waited two minutes after a reconnect for a change made on Drive

**Status:** Fixed (unverified)
**Found:** 2026-12-15, the 4.4.0 pre-release acceptance run (`managed move ondemand/mirror`,
`move into My files and out again`). The tree moved into the mirror folder at 21:21; the link
dropped at 21:21:48 for 68 s, the mirror pass for the move failed at 21:22:15 with `sync: reconcile
failed … HTTP transport error`, and the next pass ran only at 21:24:14 on the two-minute poll. It
downloaded the three files at 21:24:27, a few seconds after the case's 180 s limit.
**Where:** `Core::after_reconnect` in `crates/pdfs-fuse/src/link.rs`

**Repro:** Move a folder into a mirror folder on Drive, and drop the network before the pass the
move's event started has listed it. The pass fails; when the link is back, nothing runs it again
until the engine's poll, up to two minutes later.

**Cause.** A mirror pass on a change made on Drive is started by the event that names it. The
event feed had read and acknowledged that event before the drop, so the failed pass had no second
trigger. A reconnect relists offline listings, wakes the queue and rechecks pins (B282), but did not
reach the mirror engine.

**Fix.** A reconnect sends the engine `SyncMsg::ReconcileAll`. A pass over a folder nothing changed
in lists only the folders changed on Drive, so this costs little; a paused sync still skips it.

**Verified:** `tests::a_reconnect_runs_the_mirror_passes_the_outage_failed`. A live drop during a
mirror pass has not been run since.

---

### B320 — A write after one whose answer was lost was a conflict copy of the user's own file

**Status:** Fixed (verified 2026-12-27: "regression B320" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-12-15, `one_client_on_a_flaky_link` (`one-client-flaky`) seed 4: 3 runs in 171 on
`main`, and once in CI. An upload logged `pending upload failed; will retry … no answer`, the file
was written again, and the newer write logged `queued write conflicts … based on revision rev4,
remote now at rev6`.
**Where:** `Drain::drain_revision` in `crates/pdfs-vfs/src/drain/revision.rs`

**Repro:** Write a file, lose the answer to its upload, and write it again before the retry.
`sim::daemon::tests::a_write_after_one_whose_answer_was_lost_is_not_a_conflict` failed 3 of 3 runs
on `main`: Drive kept the lost upload's bytes and the newer write landed as `f (sync-conflict …).txt`.

**Cause.** Drive made the revision and lost only its answer. A retry of the same bytes finds them
there and is no conflict (B155). But the newer write replaced the op before the retry, inherited
the base from before the lost upload, and its bytes were not the ones Drive held, so nothing said
the revision was ours. B157 notes the bytes of an upload whose read-back went unanswered, but not
of one whose own answer did.

**Fix.** An upload that fails, other than by a newer write cancelling it, notes the bytes it sent
in `DrainState::sealed_unread` as possibly ours. That now keeps several per file, so an upload that
did not land cannot hide one that did, and is cleared when the file is next read back. A write
that finds Drive holding exactly those bytes chains onto them. A refusal from Drive (HTTP 4xx, not
a timeout) is its answer that nothing landed, so it notes nothing and the blob is not read again.
A file keeps the newest 8, and a read-back that fails to hash its blob keeps the ones noted before.

**Verified:** the sim test above, with the fix: see the pull request.

---

### B319 — A partial write over a create whose read-back failed was a conflict copy of it

**Status:** Fixed (unverified)
**Found:** 2026-12-15, replaying `one_client_on_a_slow_link` (`one-client-wifi`) seed 2 with
B315, B317 and B318 applied, 1 run in 120: `reading back a landed create failed; adopting it
later`, then `queued write rebaselined onto the revision just uploaded … mtime=…924`, and 400 ms
later `queued write conflicts … expected 37 bytes at mtime …922, found 37 at …924`.
**Where:** `Drain::drain_op` in `crates/pdfs-vfs/src/drain/queue.rs`

**Repro:** Make a file offline, let its create land and the link drop before it is read back,
empty the cache, and write part of the file. The write lands as a conflict copy.
`sim::daemon::tests::a_partial_write_over_a_create_whose_read_back_failed_is_not_a_conflict`
failed 3 of 3 runs on `main`.

**Cause.** B143 finishes adopting the node before the drain sends anything else for it, and
adopting rebases a queued write onto the create's revision (`rebaseline_pending`), in memory and
in the database. The drain then went on with the op as it had claimed it, whose sidecar still had
the file as it was made here. A write that covers the file got past that as a chain onto our own
revision; one that does not cannot, because its gaps refer to the base, and it forked.

**Fix.** `Drain::finish_adoption` says whether it adopted the node, and `drain_op` then reads the
revision's sidecar again (`Db::op_meta`) before sending it.

**Verified:** the sim test above, with the fix: see the pull request.

---

### B318 — A file made under the name a deleted file still had on Drive got a conflict name

**Status:** Fixed (unverified)
**Found:** 2026-12-15, replaying `one_client_on_a_slow_link` (`one-client-wifi`) seed 2, 2 runs
in 147: a rename of `a.txt` to `e.md` lost its answer and did not land, the file was then
replaced, and a rename of another file to `a.txt` logged `rename target name is taken; using a
conflict name`.
**Where:** `Db::replace_ops_with_trash` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Rename `a.txt` to `b.txt` and delete it before the rename goes out, then make a new
`a.txt` while the trash waits. The new file lands as `a (sync-conflict …).txt`.
`sim::daemon::tests::a_file_made_under_the_name_a_deleted_file_still_has_on_drive_is_not_a_conflict`
holds the trash: it failed 2 of 2 runs on `main`.

**Cause.** A delete, or a rename over the file, replaces the file's queued ops with a trash, and
the trash was queued under the name the file had in the mount. The rename it replaced had not
reached Drive, so there the file still had its old name and folder. A create or rename that
wanted that name asks whether a queued trash of ours holds it (`Drain::name_is_held`); none did
by that name, so it did not wait, and took a conflict name.

**Fix.** When a queued rename of the file has yet to land, the trash is queued under the name
and in the folder the rename recorded as the file's place on Drive (`RenameMeta`). The op that
wants the name then waits for the trash. A stand-in for a file not yet on Drive keeps no folder,
as before. A trash that names a folder is not one of that folder's queued ops: deleting the
folder later keeps it, so a file whose rename did land, unanswered, still leaves Drive.

**Verified:** the sim test above, with the fix: see the pull request.

---

### B317 — A write while the last upload was read back landed as a conflict copy of itself

**Status:** Fixed (unverified)
**Found:** 2026-12-15, replaying `one_client_on_a_slow_link` (`one-client-wifi`) seed 2: `a.txt`
was written again while its last upload landed, and the drain kept the new bytes as `a
(sync-conflict …).txt` with the reason "based on revision rev20, remote now at rev21". rev21 was
the daemon's own upload, whose read-back waited on a lost answer.
**Where:** `Drain::drain_revision` in `crates/pdfs-vfs/src/drain/revision.rs`

**Repro:** Write a file, and write it again while the first upload is being read back. The second
write lands as a conflict copy, and the file keeps the first write's bytes.
`sim::daemon::tests::a_write_while_the_last_upload_is_read_back_is_not_a_conflict` holds the
read-back: 2 of 3 runs failed on `main`.

**Cause.** The drain retires an upload's op before it reads the node back, so that a crash in
between cannot send the revision twice. Retiring it makes the next write to the file due, and
that write can go out while the read-back is still on the wire. The revision Drive now holds is
then neither recorded as ours (`own_sealed_rev`, B70) nor noted as ours but unread
(`sealed_unread`, B157), so the write's conflict check takes it for another device's.

**Fix.** The drain notes the file as being read back before it retires the op, and stops noting
it once the read-back has recorded the revision, or failed and noted it as unread, on every path
out (`ReadingBack`). A write to a file being read back waits (`ReadBackPending`) and is retried
after the shortest wait, as one waiting for a held name is, not after a failure's doubling
backoff, and finds the revision recorded as ours.

**Verified:** the sim test above, with the fix: see the pull request.

---

### B315 — A file deleted while its unanswered create was still unlisted stayed on Drive

**Status:** Fixed (unverified)
**Found:** 2026-12-15, replaying `one_client_on_a_slow_link` (`one-client-wifi`) seed 2 in seven
loops side by side: 5 failures in 116 runs, each `liveness: the queues did not drain within
30s` with `b.txt: only in Drive`.
**Where:** `Drain::drain_trash` and `Drain::withdrawn_twin_in` in
`crates/pdfs-vfs/src/drain/trash.rs`

**Repro:** `b.txt` is created and deleted 12 ms later. The create's upload reaches Drive, but
the answer is lost (`pending upload failed; will retry … no answer`). The trash the delete left
runs 440 ms later and logs `withdrawn create never landed; trash op satisfied`. Drive keeps
`b.txt` with the deleted file's bytes.

**Cause.** B151 made the trash look for the node a withdrawn create may have made, but it looks
in the folder listing, and Drive lists a new node a moment after it answers the create. The
profile's listings lag by 800 ms; the trash looked after 440 ms, found nothing, and took the
create for one that never landed.

**Fix.** `Drain::withdrawn_create_unlisted`: when no twin is listed, the trash asks Drive's name
check, which sees a new node at once, about each target the create was sent to. While the name
is taken, no node this mount knows holds it in the listing, and the create went out less than
`UNLISTED_CREATE_WAIT` (60 s) ago, the trash fails and retries, and finds the node once it is
listed. A name held by a node this mount knows, such as a file the user made since under the
same name, says nothing about the create, and after the wait a taken name is someone else's: in
both cases the trash is satisfied as before. So is a name held by a listed node of another device
that the create would not have made: Drive keeps names unique in a folder, so the create did not
land under it, and the trash does not wait out the minute for it.

**Verified:** `sim::daemon::tests::a_file_deleted_after_its_create_lost_its_answer_leaves_drive_before_it_is_listed`
fails without the fix and passes with it (3 of 3 each), and
`a_file_replaced_by_a_rename_after_its_create_lost_its_answer_leaves_drive` passes. The same seed
in loops side by side: 5 of 116 runs left the file on Drive before; none of 246 after. A first
version, which waited whenever the name was taken, held the trash for a minute when the user made
a new file under the name (1 of 303 runs).

---

### B316 — A simulation killed mid-request leaves a stuck process that stops the machine suspending

**Status:** Fixed (unverified)
**Found:** 2026-12-15, while replaying `one_client_on_a_slow_link` in eight loops side by side.
Stopping the loops killed the test processes. Three of eight stayed behind as zombies, each with
one thread in `D` state (`rename` → `fuse_lookup` → `fuse_chan_send`), and the laptop could no
longer suspend: `Freezing user space processes failed after 20.002 seconds (3 tasks refusing to
freeze)`. Only a reboot or writing the connections' `abort` files cleared them. A loop that kills
a running simulation at a random moment left a thread behind 2 times in 18.
**Where:** `Daemon::start` and `guard_from_outside` in `crates/pdfs-fuse/src/sim/daemon.rs`

**Cause.** A simulation serves its mount and makes requests to it in one process. A request the
kernel has sent is waited on uninterruptibly, even through `SIGKILL`. Killing the process takes
the threads that would answer, but not the waiting one, and that thread keeps the process, and
with it `/dev/fuse`, open. So the kernel never ends the connection. The threads that abort it in
the test, `sim-lifetime` (after 20 minutes) and the teardown, die with the process. Any kill does
it: a stopped test run, a CI timeout, `kill`.

**Fix.** `Daemon::start` starts a guard outside the test process, in a process group of its own,
which a signal to the test's group does not reach. While the mount is still there under its
connection, the guard checks the test process each second. Once the process is gone, or only its
zombie is left, the guard aborts the connection and lazily unmounts. The waiting thread then
returns, and the process is reaped. The guard stops on its own when the daemon unmounts. It
matches the mount by its device and its path, and the test process by its start time, so a
reused connection id or pid leaves it alone.

**Test:** `sim::daemon::tests::a_killed_simulation_leaves_no_thread_waiting_on_its_mount` starts a
simulation in a child process, holds a listing there until the kernel has sent it, kills the
child, and waits 10 s for it and its connection to go. Without the guard, it fails every time and
then aborts the connection itself. With the guard, it passes.

---

### B313 — A change on Drive whose apply failed was skipped when it came back

**Status:** Fixed (unverified)
**Found:** 2026-12-13, while writing the Cloud Files adapter's change follower in
proton-drive-windows: a test whose first apply failed saw nothing on the next poll.
**Where:** `Changes::is_repeat` and `Changes::acknowledge` in `crates/pdfs-vfs/src/changes.rs`;
the event loop in `crates/pdfs-fuse/src/background.rs`

**Repro:** A node update whose SDK cache convergence or apply fails. The loop keeps the stored
cursor and breaks, and the next poll offers the event again. It is skipped as already applied,
the next event's acknowledgement moves the cursor past it, and the mount never shows the change
until something else touches the node or a rebuild relists its folder.

**Cause:** `is_repeat` recorded an event as applied when it was first asked, before the adapter
had applied it. A failure afterwards left it recorded.

**Fix:** `is_repeat` only asks. `acknowledge` records the event once it is stored as applied, so
an event that failed is no repeat when it comes back, and a duplicate of an applied one still is.

**Verified:** `a_failed_event_is_no_repeat_when_it_comes_back` in `pdfs-vfs` (2026-12-13).

### B312 — Every rescan of the home folder rewrites the whole local index

**Status:** Fixed (unverified)
**Found:** 2026-12-11, on the maintainer's laptop. The daemon took noticeable CPU after start and
again every 15 minutes. The log showed `local index rebuilt walked=267472 indexed=267472` with
`elapsed_ms` between 12,713 and 37,001 at each rescan.
**Where:** `Db::local_upsert_batch` and `Db::local_finish_scan` in
`crates/pdfs-store/src/db/local.rs`; `localindex::scan` in `crates/pdfs-core/src/localindex.rs`

**Repro:** Run the daemon with a home folder of a few hundred thousand files and watch its CPU when
`local index rebuilt` is logged. On the laptop above, 8 walker threads used about 1.25 cores for
13 s, about 16 s of CPU per scan. A plain `find` over the same tree with a `stat` of every entry
took 2.6 s of CPU.

**Cause:** A scan stamped every row it found with its generation, so that the end of the scan could
prune the rows it did not find. The stamp rewrote each row, its `scan_gen` index entry and its
name index entry, and wrote all of it to the WAL again, for every file in the home folder, even
when nothing had changed. That was most of the cost. The walk also ran up to 8 threads, although
the writes behind them run one at a time.

**Fix:**
- A row the scan finds unchanged is not written. Its id goes into `temp.local_seen`, an in-memory
  temp table on the write connection, and the end of the scan prunes every row not in it.
- A changed row updates only `is_dir`, `size` and `mtime`. `name` is derived from `path`, the key,
  so it cannot change.
- `local_finish_scan` refuses a generation that is not the latest, so a scan that another scan
  overtook prunes nothing.
- The walk uses 2 threads.

**Verified:** `a_rescan_leaves_unchanged_rows_alone` and `an_overtaken_scan_prunes_nothing` in
`crates/pdfs-store/src/db/tests.rs`, and the existing prune and rescan tests. Not yet measured on
the laptop that found it.

### B311 — Suspend fails over and over while a read waits on the network

**Status:** Fixed (unverified)
**Found:** 2026-12-10, [issue #236](https://github.com/narrrl/proton-drive-linux/issues/236). A
laptop with its lid closed tried to suspend 50 times in one night and stayed awake. The report
includes a short repro: two `dd` reads of large uncached files, then `systemctl suspend`.
**Where:** `crates/pdfs-fuse/src/sleep.rs`, `link::bounded_by`, `Core::read_range_remote`

**Repro:** Start reading files that are not cached, then suspend. Every attempt ends with
`Freezing user space processes failed after 20 seconds`, and the reader is listed in state D
inside FUSE (`request_wait_answer`, or `folio_wait_bit_common` under `vfs_read` or `fuse_open`).
After two minutes the systemd watchdog kills the daemon, and every open file returns `EIO`.

**Cause:**
1. NetworkManager takes the link down in the same second that logind announces the suspend, so
   every download in flight stalls.
2. Two seconds later, systemd freezes `user.slice`, and the daemon with it.
3. A program waiting on the mount is in an uninterruptible FUSE wait and cannot be frozen, so the
   suspend aborts.
4. The 120-second read deadline (B107) cannot help, because the thread that enforces it is
   frozen too. Between attempts nothing is answered, and the cycle repeats.
5. The frozen daemon also misses its watchdog pings.

**Fix:** The daemon holds a logind sleep inhibitor in delay mode and listens for
`PrepareForSleep`.
- When the system is about to sleep, it closes a process-wide gate. Every remote call a handler
  waits on (`link::bounded_by`) and every read fetch then gives up at once, as on a lost link:
  - Reads fail with `EIO`.
  - Metadata calls take their offline paths, and changes are queued.
  - Uncached reads no longer wait 30 s for the link.
- The daemon stretches its watchdog to 10 minutes and marks the mount offline. It then waits up
  to 3 s for the FUSE workers to go idle and releases the lock, well inside logind's default
  `InhibitDelayMaxSec` of 5 s.
- On resume, it opens the gate, restores the watchdog and takes the lock again. The link probe
  brings the mount back online, as after any outage.
- Without a system bus or logind, nothing changes.
- Not done here: keeping the page cache on open (`FOPEN_KEEP_CACHE`). An open waited on a page
  that an in-flight read held locked. That read now ends at the gate.

**Verified:** Unit tests: `link::tests::a_call_gives_up_when_the_system_goes_to_sleep`,
`a_call_started_while_asleep_fails_at_once`, and the gate and settle tests in `sleep::tests`.
`sleep::tests::takes_a_sleep_delay_lock` (ignored; it needs logind) takes the lock on a live
system bus. Not yet checked: a real suspend with reads in flight.

### B310 — A write soon after a create landed was kept as a conflict copy of it

**Status:** Fixed (unverified)
**Found:** 2026-11-28, CI on `main` at `d79c26f`
([run](https://github.com/narrrl/proton-drive-linux/actions/runs/46152926170), artifact
`simulation-diagnostics`): `one_client_on_a_good_link` seed 5. `e.md` was created with 28
bytes, and 0.6 s later `write e.md at 27 (47 bytes)` took 111 ms. The write landed only as
`e (sync-conflict …).md`, and `e.md` kept its 28 bytes. The daemon logged `the remote revision
changed under the queued write (expected 28 bytes at mtime 1795875819, found 28 at
1795875820)`. Seed 5 passed 30 runs locally on the same commit, and 25 on `9667b7d`.
**Where:** not located; the write's baseline, from `Files::install_writer` through
`Core::remote_baseline`, against `placeholder_base` in `crates/pdfs-fuse/src/drain.rs`

**Cause.** Not known. The baseline has no revision id and the placeholder's local mtime, one
second before the stamp Drive gave the create. That is the base of a write opened over the
create's placeholder (B113). But the create had landed long before the write, and the tree
should have had Drive's node with its revision id by then. `placeholder_base` maps exactly this
base to the create's revision, but only while the `placeholders` entry exists. Either the tree
still had the placeholder's stamp, or the entry was gone or never written. The log does not say
which.

**Reproduced** on 2026-12-15 with `one-client-echoes` seed 1, which shows the same symptom
(B275 recorded it on 2026-11-19), at about one run in a hundred with six copies running side by
side. The debug log of a failing run: a write opened `c.bin` over the placeholder (23 bytes,
local mtime …349) and grew it to 60 bytes. The create landed 30 ms later, stamped …350, and no
`rebased open write handle` line followed, so the release had already taken its handle out of
the tree. The write queued 17 ms after that, based on the placeholder, and was kept as a
conflict copy. The `placeholders` entry had never been written.

**Cause.** `adopt_real_uid` took the placeholder's size from the tree, after the open write had
grown it to 60 bytes. The entry is written only when that size equals what the create sent
(23), so no entry was written, and `placeholder_base` had nothing to map the write's base to.

**Fix.** `placeholder_record` records the placeholder's mtime with the size the create sent,
`node_size` of the landed node, whatever the tree says by then.

**Verified:** `drain::tests::the_placeholder_record_has_the_size_the_create_sent`. Seven loops of
`one-client-echoes` seed 1 and `one-client-wifi` seed 2: before the fix, 6 failures in 646 runs,
all of them this conflict. After it, 0 failures in 1669 runs, 2026-12-15.

---

### B309 — A file renamed while its create was read back went back to its old name

**Status:** Fixed
**Found:** 2026-11-28, looping `one_client_on_a_good_link` seed 5 on `d79c26f` with debug logging,
after a CI failure of the same seed on that commit. It failed once in 38 runs:
`liveness: the queues did not drain within 4s`, with a rename owing `b.txt is still held by a node
whose trash or rename is queued`. Drive had `b.txt` with the bytes of the file created as `d`,
and the model had the file renamed over it.
**Where:** `Core::adopt_real_uid` in `crates/pdfs-fuse/src/drain/create.rs`

**Repro:** Create `d` and let its create land. While the drain reads the new node back, rename
`d` to `b.txt`, and let the rename land before the read-back answers.

**Cause.** Adoption keeps the tree's name while a rename is queued. It asks once before the
read-back (B161) and once under the tree lock (B152). A rename queued after the first look and
landed before the second leaves no op for either to see, and the read-back still has the old name.
The tree took `d` back while Drive had `b.txt`. A later `rename z/b.txt b.txt` then found no
`b.txt` to replace, so it queued no trash. On Drive the name was taken. The rename also counted
as a move away from `b.txt` (it left `z/b.txt`), so it waited on itself for four attempts.

**Fix.** Adoption notes where the tree has the node before the read-back. The tree moves an
entry when its rename is queued, so a placement that changed meanwhile keeps the tree's name and
folder, like a queued rename.

**Verified:** sim test `a_file_renamed_while_its_create_is_read_back_keeps_its_new_name`, which
holds the adoption's read-back until the rename has landed. It fails without the fix (the mount
shows `d`) and passes with it.

The CI failure of seed 5 itself is a different bug, B310.

---

### B308 — A write opened over a queued edit took the tree's older size

**Status:** Fixed (unverified)
**Found:** 2026-11-28, looping `one_client_with_stale_hashes_and_reordered_echoes` seed 4 under
`stress-ng --cpu 4 --cpu-load 70` while chasing B307. Three runs of 89 failed with `liveness: the
queues did not drain within 6s`, none with B307's 20 s stall. Run 45 ended with `a.txt` holding
`mnopqrstcdefhijk…` where the model has `mnopqrst\0\0\0\0hijk…`, and run 33 with `f.txt` cut at 62
bytes of 81.
**Where:** `crates/pdfs-vfs/src/files.rs` (`Files::install_writer`) and
`crates/pdfs-fuse/src/drain/revision.rs` (`Core::place_landed`)

**Repro:** Create `a.txt` with 23 bytes and let its upload start. As it lands, open `a.txt` with
`O_TRUNC`, write 8 bytes and close. Then open it again and write 4 bytes at offset 12.

**Cause.** Two steps, each harmless alone:

- `place_landed` asks `rebaseline_pending` whether a write is queued, and if none is, puts the node
  it read back into the tree. A write queued between the two stamps its own size first, and the
  landed node then puts the old size back. The tree said 23 bytes while the queued edit held 8.
- `install_writer` copies the queued blob into the new handle's scratch file and marks `[0, 8)` as
  written, but it started the handle at the tree's size. With 23, the write at 12 left `[8, 12)`
  unmarked, and the commit filled it from the 23-byte revision instead of zeros. Run 33 was the
  same with a tree size below the queued edit's, so the handle was cut short.

**Fix.** A write open over a queued edit starts at the edit's length, since the blob is the whole
file. `place_landed` applies queued sizes to the node it read back before putting it in the tree,
as listings already do.

**Verified:** `a_write_open_over_a_queued_edit_takes_the_edits_length` in `pdfs-vfs` fails
without the fix (`left: 23, right: 16`) and passes with it. The seed-4 loop under load has not
been rerun on the fix yet.

The third failure, run 59, is likely the same cause by another route. The edit to `a.txt`
landed only as a conflict copy ("based on revision rev2, remote now at rev5"). The handle had
started at the tree's 23 bytes over the queued 8, so the hole at `[8, 12)` was unauthored and
the write was queued with `complete: false`. `is_own_self_supersede` only chains a complete write
onto a revision this daemon sealed, so the incomplete one forked. With the length fixed, the hole
counts as written and the write is complete.

---

### B307 — A write in the echoes simulation can wait 20 s for a Drive call that never answers

**Status:** Open
**Found:** 2026-11-28, CI on #210 ([run](https://github.com/narrrl/proton-drive-linux/actions/runs/46140440107)):
`one_client_with_stale_hashes_and_reordered_echoes`, profile `one-client-echoes` seed 4, failed
with `liveness: client 0: write c.bin at 25 (4 bytes) took 20.961719651s, over 2s`. #210
changes only the GUI, and the same seed passed 28 times locally on `cf2632a`. In the same run,
`three_clients_one_writer_each` seed 2 failed with `truncate c.bin to 12 took 2.089572866s`, which is
just over the budget and looks like runner load.
**Where:** not located; a foreground call bounded by `INTERACTIVE_CALL_TIMEOUT` in
`crates/pdfs-fuse/src/link.rs`

**Repro:** The client creates `c.bin`, writes to it, renames `d` over it, and lets the queue
settle. The next write into `c.bin` then succeeds, but only after 21 s.

**Cause.** Not known. 21 s is the 20 s `INTERACTIVE_CALL_TIMEOUT` plus about a second, so a
call the write waited on got no answer from the fake Drive and timed out. The echoes profile
delays, duplicates and reorders events, but it never drops a reply or stalls a call. So the
call either waited on something held elsewhere, or the fake left it without an answer.

**Fix.** Not done. Needs a reproduction under load with the state directory and `daemon.log`
of a failing run, which the simulation keeps.

**Tried again (2026-12-25).** Seed 4 passed 364 of 364 times on `419f7f52` plus the B57 fix, eight runs at a
time for eight minutes. Not reproduced, so the cause is still not known.

**Tried again (2026-12-26).** Seed 4 passed more than 130 times on `fc0a6c28` plus the B422 fix, on a machine kept
busy with other work. As many runs over a smaller number of new seeds passed too. Not reproduced.

**What is needed.** The files of a run that fails this way: its steps, Drive's journal and `daemon.log`. CI
uploads them as `simulation-diagnostics` when the job fails. Save them before they expire.

---

### B306 — A change made as its node's create lands is refused with "Permission denied"

**Status:** Fixed (unverified)
**Found:** 2026-11-28, from two simulation failures on #204, a GUI-only change.
`one_client_with_stale_hashes_and_reordered_echoes` seed 5: `write e.md` was kept in staging
with "access changed before the staged write could be queued", and the queues did not drain.
`a_move_blocked_by_trash_can_be_retried_after_restore`: `mkdir source/nested` right after
`mkdir source` failed with `EACCES`. The evidence logging from #177 said
`refused=Unknown persisted=Ok(Some(Owner)) live=[Owner]`. By the time the evidence was read,
both authorities called the node writable.
**Where:** `Db::effective_node_access` in `crates/pdfs-store/src/db/share_access.rs`

**Cause.** B174's fix was incomplete. It finds a stand-in's row by local id, then checks that a
row with the uid it found exists, then walks the ancestors. Each statement on a pooled reader is
its own read, so each sees whatever was last committed. When a create landed between the first
two, the first statement found the stand-in uid and the second checked a row that by then had
Drive's uid. The answer was "no such node", which is `WriteAuthority::Unknown`, and the change
was refused.

**Fix.** The statements run in one read transaction, so they see one snapshot.

**Verified:** `a_stand_in_is_never_missing_while_its_create_lands` lands 300 creates on a
file-backed database while another thread asks for the stand-in's access. Without the fix it read
the stand-in as missing 37 to 47 times in each of four runs. With the fix it read none in five
runs.

### B305 — A mirrored file whose upload went unanswered gets a conflict copy of its own edit

**Status:** Fixed (unverified)
**Found:** 2026-11-27, writing the simulation for the case the effect reducer is meant to handle
(`FURTHER_IMPROVEMENTS.md`): a create accepted by Drive, the reply lost, a restart, and a newer
local edit. The simulation failed on the first run. Drive held `new.txt` with the first bytes and
`new (sync-conflict …).txt` with the edit.
**Where:** the `FilePlan::Conflict` arm of the plan in `crates/pdfs-sync/src/mirror.rs`, and
`Pending::Adopt` in `crates/pdfs-sync/src/mirror/apply.rs`

**Repro:** In a mirror folder, write a new file. Lose the answer to its upload after Drive has
made the file. Stop the daemon, write the file again, and start the daemon.

**Cause.** The upload failed as far as the daemon knew, so no baseline was recorded. The next pass
found the path on both sides with no baseline and different bytes, which is what two computers
writing one new file look like, so it kept the local copy as a conflict copy. The edit itself is
not lost. The one-request small upload makes this ending of a lost reply the usual one: it
leaves a whole file, never a draft for the next attempt to replace.

**Fix.** An upload that hears no success back notes the SHA-1 of the bytes it streamed in its
effect intent (`sent_sha1s`, schema 52). Before keeping a conflict copy, the plan checks the
intents. If Drive's file holds exactly bytes an unsettled upload of that path sent, the file is
this daemon's own. The local bytes then go up as a revision of it. A first-sync adopt of a
same-size file with other bytes does the same. A file that holds those bytes by chance loses
nothing either: they are what this computer sent.

**Verified:** `a_mirror_create_whose_reply_was_lost_is_adopted_after_a_restart_and_its_edit_lands`
fails without the fix and passes with it. `an_upload_notes_each_digest_it_sent_once` covers the
store.

### B304 — A write released while its file's create lands is kept as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-11-27, from a CI failure of the `one_client_with_stale_hashes_and_reordered_echoes`
simulation (seed 5): the queues did not drain in time, and Drive held a conflict copy of `e.md`.
The daemon log said "the remote revision changed under the queued write (expected 28 bytes at
mtime 1795799834, found 28 at 1795799835)".
**Where:** `Core::adopt_real_uid` in `crates/pdfs-fuse/src/drain/create.rs` and
`Core::revision_conflict` in `crates/pdfs-fuse/src/drain/revision.rs`

**Repro:** Make a file with some content, and let its create reach Drive in a later second than
the file was made locally. As the create lands, write part of the file and close it. Rare: the
close has to fall in a window of a few milliseconds.

**Cause.** The write opened over the create's placeholder, whose base is the local mtime and no
revision id. Landing the create rebases the handles open on the file and the writes queued for
it onto the node Drive made. A release takes its handle out of the tree before it queues the
write, so a release that started before the rebase and queued after it was caught by neither.
The drain then had no revision id to compare and fell back to the mtime, which Drive had stamped
a second later. The write was not complete, so the check that chains a write onto a revision this
daemon sealed did not apply either, and the write went up as a conflict copy of the file's own
create.

**Fix.** Landing a create remembers the placeholder's mtime and size with the revision the create
sealed. A base with no revision id and that stamp is read as that revision: its bytes are the ones
the create sent. The record goes once a later upload of the file lands, or the file is trashed.

**Verified:** `a_write_based_on_a_landed_create_placeholder_is_not_a_conflict` checks the
comparison. The race itself is not reproduced on demand; 40 local replays of the seed passed.

### B303 — A file made where a withdrawn create was listed refuses every write

**Status:** Fixed (unverified)
**Found:** 2026-11-27, from a CI failure of the `one_client_on_a_slow_link` simulation (seed 3):
`rename y/d -> y/c.bin` answered EACCES, and the daemon log had two "access changed before the
write could be queued" errors for the node.
**Where:** `Core::trash_withdrawn_create` and `Core::drain_trash` in
`crates/pdfs-fuse/src/drain/trash.rs`

**Repro:** Make a file and delete it while its create is on the wire, on a slow link. Drive makes
the node and lists it before the drain has the answer. Refresh the folder in that window. Once the
drain has trashed the node, make a file under the same name, write to it and rename it. The write
is kept in staging with "access changed before the write could be queued", and the rename fails
with EACCES.

**Cause.** The drain hid the node Drive made, so later listings left it out, but it did not take
it out of a listing already in the tree. The refresh had put the node there under the deleted
file's name. A new file under that name opened the existing entry, which was the node being
trashed. Once the trash landed its row was gone, the node had no write authority, and every
write and rename of it was refused.

**Fix.** `Core::withdraw_landed` hides the node and also removes it from every mount, and drops
the kernel's entry for its name. Both places that trash a withdrawn create's node call it.

**Verified:** `a_listing_taken_while_a_withdrawn_create_lands_does_not_keep_it` holds the answer to
a create, deletes the file, refreshes the folder, then lets the answer through. It fails without
the fix and passes with it.
### B302 — A stop during a replacing rename leaves the replaced file in the trash

**Status:** Fixed (unverified)
**Found:** 2026-11-27, from the review of the mounted filesystem in `FUSE.md`, while moving the
namespace operations toward `pdfs-vfs` (step 5 of `docs/ARCHITECTURE.md`). It was not seen in a
run.
**Where:** `serve_rename` and `ReplaceJournal` in `crates/pdfs-fuse/src/filesystem.rs`;
`Recovery::settle_replaces` in `crates/pdfs-fuse/src/recovery.rs`; `Db::begin_replace` in
`crates/pdfs-store/src/db/replace.rs`; the settle rules in `crates/pdfs-vfs/src/namespace.rs`

**Repro:** Save a file with an editor that writes a temporary file and renames it over the
original. Stop the daemon (a crash, a power loss or a `kill -9`) after the original has gone to the
trash and before the rename. Online, the original is in Drive's trash and the new content is under
the temporary name. With local-first or offline, the queue holds the original's trash and no rename,
so the next start sends the trash. Either way, the file is gone from its name.

**Cause.** Drive has no rename that replaces its destination, so `rename(2)` over an existing name
removes the destination first and renames the source second (B13). A failure between the two steps
puts the destination back (`restore_replaced`), but a stop between them left nothing to say that a
rename was half done.

**Fix.** A replacing rename writes a journal entry before it removes the destination, with a synced
commit, and removes the entry when it returns, whichever way it returns. The entry lives in
`sync_state`, so the schema does not change. On the next start, and on the drain's idle passes
while Drive could not be asked, each entry from an earlier run is settled:
- the source's rename, or the create it rewrote, is queued: the rename stands;
- the destination's trash is queued and the rename is not: the queued trash is dropped;
- otherwise Drive is asked. If the source has its new name, the rename stands. If the destination is
  in the trash, it is restored. If the destination never got there, nothing is undone.

Entries are tagged with the opening of the database that wrote them, so a rename in progress is
never settled under it. A source created here whose create landed under the rename is known to Drive
by a uid the entry does not have; it is logged and left as it is.

**Verified:** `a_replace_cut_off_after_its_trash_brings_the_replaced_file_back` and
`a_replace_cut_off_after_queueing_its_trash_keeps_the_replaced_file` start a daemon on the state a
stop leaves, and fail without the settle. They write that state directly; no test stops a daemon in
the middle of a rename.

---

### B301 — Two overlapping fsyncs can leave the older one's record on disk

**Status:** Fixed (unverified)
**Found:** 2026-11-27, from the review of the mounted filesystem in `FUSE.md`, while moving the
fsync into `pdfs-vfs` (step 5 of `docs/ARCHITECTURE.md`). It was not seen in a run.
**Where:** `Files::fsync` in `crates/pdfs-vfs/src/files.rs`; `WriteHandle::generation` and
`WriteHandle::barrier` in `crates/pdfs-vfs/src/open.rs`

**Repro:** Write a file and call `fsync` from two threads on the same open file, with a write in
between. Each fsync runs on a worker. If the first one finishes after the second, its record of the
file goes to disk last. Kill the daemon before the file is closed. The restart recovers the file
as the first fsync saw it and loses the bytes the second one had made durable.

**Cause.** An fsync copied what the handle held (length, written ranges, base), synced the scratch
file and then wrote that copy as the sidecar a restart recovers from. Nothing ordered two of these
on the same file, so the copy that was written last was not always the newest.

**Fix.** Each write handle counts its changes in `generation` and carries a `barrier` lock. An
fsync takes the barrier before it reads the handle and holds it until the sidecar is written, so a
later fsync records at least what an earlier one did. The barrier also keeps the generation last
made durable, and an fsync with nothing new since then skips the sidecar.

**Verified:** `an_fsync_records_what_the_file_holds_when_its_turn_comes` holds the barrier, writes
while an fsync waits for it, and checks that a restart recovers the later bytes. No test drives
this through a mount.

---

### B300 — A read during a release can be served the revision the write replaced

**Status:** Fixed (unverified)
**Found:** 2026-11-27, by reading the code while moving the open files into `pdfs-vfs` (step 5 of
`docs/ARCHITECTURE.md`). It was not seen in a run.
**Where:** `OpenFiles::release` and `OpenFiles::reader` in `crates/pdfs-vfs/src/open.rs`;
`Core::read_local` in `crates/pdfs-fuse/src/reads.rs` and the `read` callback in
`crates/pdfs-fuse/src/filesystem.rs`

**Repro:** Keep one read-only handle open on a file, and read through it from a second thread.
Write the file through another handle and close it. A read that lands after the release took the
write state out of the open files, but before the release queued the new revision, finds neither
of them, and is answered with the revision on Drive from before the write.

**Cause.** The release removed the writer first and queued the revision second. Each read looks for
an open writer, then for a queued revision, then goes to the cache or Drive. The release runs on the
dispatch loop, so an `open` and `read` issued after `close(2)` are served after it. A read already
running on a worker, through a handle opened earlier, is not ordered that way.

**Fix.** A release now keeps a read view of the writer (its scratch file, length, base and written
ranges) until the revision is queued. `OpenFiles::reader` answers from the open writer, or from that
view, and both read paths ask it first. The view was already kept in one form, as the set of inodes
being released, which only the check for unsaved changes looked at.

**Verified:** `the_last_release_hands_back_the_write_and_marks_it_releasing` checks that a read finds
the write until `finish_release`. No test drives the race through a mount.

---

### B299 — A synced folder in the trash blocks attaching any other folder

**Status:** Fixed (unverified)

**Found:** 2026-11-26, by the live one-edit benchmark: a run cut short left its synced folder
behind after the folder had been removed on Drive, and every later `pdfs sync attach` failed.

**Where:** `attach_sync_folder` in `crates/pdfs-fuse/src/attach.rs`

**Repro:** Attach a folder, then move its Drive folder to the trash (from the web or another
client) without removing the synced folder. Attach any other folder: it fails with "remote sync
folder is in the trash", which names neither folder. The simulation
`a_synced_folder_trashed_on_drive_does_not_block_attaching_another` does this.

**Cause.** To refuse overlapping folders, attach walks each existing synced folder's ancestry on
Drive, and that walk fails on a folder in the trash. The overlap check passed the failure on, so
one dead synced folder failed every attach, whatever was being attached.

**Fix.** The overlap check walks through the trash: a trashed folder keeps its parent, so the
check still refuses to attach a folder above it. A folder that no longer exists on Drive lies
below nothing and is skipped. The new folder's own walk still refuses the trash.

**Verified:** `a_synced_folder_trashed_on_drive_does_not_block_attaching_another`.

### B298 — A synced-folder edit whose upload lost its answer is kept as a conflict copy of itself

**Status:** Fixed (unverified)
**Found:** 2026-11-26, in the 4.0 review of the mirror planner. B155 fixed the same symptom in
the mount's drain; the mirror engine has its own path.
**Where:** `plan_file` in `crates/pdfs-sync/src/planner.rs`

**Repro:** Edit a file in a mirrored folder. Drive makes the new revision, but the answer to
the upload never comes back. The next pass sees the local file changed since the baseline,
and the file on Drive changed too, so it keeps the local file as `a (sync-conflict …).txt`
and downloads Drive's copy, which holds the same bytes. The simulation
`a_mirror_edit_whose_reply_was_lost_is_not_kept_as_a_conflict` does this with a lost
revision reply.

**Cause.** The planner hashed the local file against Drive's digest only on a first sync,
with no baseline. With a baseline, both sides changed always meant a conflict.

**Fix.** When both sides changed, the sizes match and Drive has a digest, the planner asks
for the same hash check whether or not there is a baseline. The same bytes record a new
baseline without a transfer. Different bytes take the conflict path as before.

**Verified:** `a_mirror_edit_whose_reply_was_lost_is_not_kept_as_a_conflict`, which fails
without the fix, and the planner test
`a_new_remote_revision_is_a_change_even_at_the_same_mtime_and_size`.

---

### B297 — The simulations fail and hang when run in parallel, and nothing stops that

**Status:** Fixed (unverified)
**Found:** 2026-11-25, while running the full simulation suite several times each for #134, #135
and the 4.0 crate moves, with `cargo test -p pdfs-fuse --lib -- --ignored sim::`. That command
leaves out `--test-threads=1`, which CI and [TESTING.md](TESTING.md) use, so libtest ran up to
eight simulations at once in one process.
**Where:** `crates/pdfs-fuse/src/sim/daemon.rs`, `Daemon::start` and `Daemon::shut_down`

**Repro:** Run the suite without `--test-threads=1`. Of 18 such runs on three branches based on
main, 6 passed, 10 failed and 2 hung until a 900 s timeout. The failures were timing asserts
in many tests, among them `a_write_that_failed_on_a_short_outage_goes_out_soon_after_the_link_returns`,
`three_clients_one_writer_each` and `one_client_with_stale_hashes_and_reordered_echoes`.
Each passes when run alone.

In a hung run, one test thread stayed in state D in `request_wait_answer`, waiting on a FUSE
request to a mount its own process serves. Killing the process left it a zombie and left its
mounts in place until their connections were aborted through
`/sys/fs/fuse/connections/<n>/abort`.

Run serially, the same branches pass in CI (#133 to #137).

**Cause.** The simulations share process-wide state: `isolate_from_the_developer` sets the XDG
variables once, which is sound only while no other test reads the environment, and every
daemon runs drain workers, a sync engine and a runtime on the same few cores. In parallel the
timing asserts miss their deadlines, and the harness has no way out of a mount that stops
answering.

**Fix.** `Daemon::start` takes a turn: a daemon started on one test thread waits while
another test thread still has one, so plain `cargo test` runs the simulations one after the
other. A daemon on the same thread, as in a restart or the multi-client runs, does not wait.
`--test-threads=1` stays the documented way, because it also keeps the parts of a test
before its first daemon apart.

A mount that does not stop within 60 s has its FUSE connection aborted through
`/sys/fs/fuse/connections/<n>/abort`, which the mounting user may write, and the stop fails
with that message. A daemon alive after 20 minutes gets the same, so a test blocked on a
request the mount never answers fails with `ENOTCONN` instead of hanging the run.

**Verified:** `a_simulation_on_another_thread_waits_for_this_ones_daemons`, which fails
without the turn.

Separately, CI on main (`0b9e849`) failed `a_move_blocked_by_trash_can_be_retried_after_restore`
once, serially ([run](https://github.com/narrrl/proton-drive-linux/actions/runs/45694939718)):
the assert at `daemon.rs:2209` found an empty list. It has not failed since.

---
### B296 — A busy database stalls reads, and piles up diagnostics threads

**Status:** Fixed (unverified)

**Found:** 2026-11-25, while hunting a hang in the remote-dirty simulation (B294). The stuck
process held one `pdfs-diagnostics` thread per supervisor tick, every one of them waiting on the
database.

**Where:** `crates/pdfs-core/src/db/mod.rs` `Db::read`; `crates/pdfs-fuse/src/diagnostics.rs`
`Core::pending_ops_quickly`

**Repro:** Hold the write connection, for example with a long transaction, and make opening a
read-only connection fail (too many open files, or the file gone). Every `SELECT`-only method
waits for the writer. Ask for diagnostics while the database does not answer: each report
starts a new thread, and none of them ends.

**Cause:** `Db::read` used the write connection whenever it could not open a read-only one, so
a read waited behind whatever transaction the writer was in. The diagnostics report counted the
queued operations on a new thread each time and stopped waiting after half a second, but left
the thread behind. The supervisor asks for a report every tick, so a database that never
answered gained a thread per tick. The report also showed `0` queued operations when the count
did not come back, which reads as "nothing to upload".

**Fix:** `Db::read` returns an error when it cannot open a read-only connection. Only an
in-memory database, which has no read-only connections, still reads through the writer. The
diagnostics report starts a probe only when the previous one has returned, and reports the count
as unknown (`null` in JSON, `unknown (database busy)` in `pdfs diagnostics`) when it has none.

**Verified:** `a_read_without_a_reader_connection_fails_instead_of_waiting_on_the_writer` and
`a_stuck_probe_is_not_started_again`.

---

### B295 — A resize the scratch file refused still succeeded

**Status:** Fixed

**Found:** 2026-11-25, in a review of the mount's write path.

**Where:** `crates/pdfs-fuse/src/filesystem.rs` `setattr`; `crates/pdfs-fuse/src/state.rs`
`WriteHandle::resize`

**Repro:** Open a file for writing in the mount, then `ftruncate` it larger while the disk that
holds the cache is full.

**Cause:** A resize through an open handle recorded the new length and claimed the grown tail as
written, then called `set_len` on the scratch file and ignored the result. When the scratch file
refused, the call still succeeded. The handle's length and written ranges then described bytes the
scratch file did not hold, and the version sent to Drive was built from that.

**Fix:** `WriteHandle::resize` resizes the scratch file first and records the new length and
ranges only when that succeeds. `setattr` answers the scratch file's error.

**Verified:** `state::tests::a_resize_the_scratch_file_refuses_changes_nothing`, which resizes a
handle whose scratch file refuses `ftruncate`, 2026-11-25.

### B294 — A mirror folder too large to finish in one run never syncs, and holds back the others

**Status:** Fixed (unverified)

**Found:** 2026-11-25, issue #53. A user with four mirror folders, one of them close to half a
million files, saw two folders stay at `error, synced: 10-29` for a month while the other two
synced. Nothing they added reached Drive. The journal showed only `sync: pass cut short by the
stop` for those two folders, once per restart. Restarting the daemon seemed to get sync going
now and then.

**Where:** `crates/pdfs-fuse/src/sync.rs` `Core::reconcile_pass` and `Core::walk_remote`;
`crates/pdfs-fuse/src/sync/engine.rs` `run_burst`; `crates/pdfs-fuse/src/devices.rs`
`Core::remove_sync_folder` and `Core::list_sync_folders`

**Repro:** A mirror folder with a few hundred thousand files whose baseline rows have no
revision id (written before schema 44, or by an upload Drive did not list at once), next to a
smaller folder with a higher id. Restart the daemon before the large folder's pass ends. The
smaller folder's pass never starts, and the large folder's next pass reads every file's size
again.

**Cause:** Every way a pass ends records the time, except a stop: that puts back the state and
time the folder had before, so a month-old `error` read as current. A pass walks both trees
before it applies anything, and only the classification after the walk stored the revision ids
it had confirmed. A pass cut short kept none of them, so each walk unlocked the key of every
such file again, which on half a million files takes hours. A burst over every folder ran in id
order, so after each start the large folder took the first turn, and a folder with a higher id
waited for a pass that never ended. A removal took the folder's lock with no limit and held a
control handler for as long as the pass ran. Listing the folders held the progress lock that
the scan takes for every entry while it queried the database. A daemon killed mid-pass left its
folder in `syncing` until the next pass ended.

**Fix:** The remote walk stores the revision ids it confirms after each listing, so a later walk
trusts the recorded sizes even when the pass before it was cut short. A burst runs the folders
named in it first, as before (B260), and then the others with the fewest baseline rows first.
A removal asks the running pass to stop at its next checkpoint, after a remote listing or a
batch of transfers, and waits up to a minute for it. Listing the folders copies the progress
first. The engine sets a folder left in `syncing` to `error` when it starts. A pass logs how far
it got every five minutes, when it is cut short, and the first failed step when it ends in
`error`.

Not changed: a pass still walks both trees before it applies anything, so a folder that cannot
be walked in one run still never syncs. Applying changes per subtree as the walk goes is the
fix for that, and is not done. The two-minute poll still walks every folder in turn. The walk
of Drive, the slow half, now resumes across restarts (below); the local walk still starts over.

Later: the walk of Drive is saved folder by folder (schema 48, tables `sync_walk`,
`sync_walk_dir` and `sync_walk_item`), and a pass cut short resumes it, listing only the
folders it had not reached. Planning and the wipe guards still see the whole tree. SQLite
triggers drop a folder's saved walk on any change to its baseline other than a filled-in
revision id, and on a change to the folder's path, root or mode. The pass drops the walk once
it is complete, before applying anything. Without that, a listing taken before a move to
another synced folder would read the moved file as deleted on Drive and delete its local copy.
A listing that failed is not saved, so a resumed walk asks for it again. A saved walk older
than 24 hours starts over. Verified by `a_saved_walk_resumes_where_it_stopped`,
`a_baseline_change_drops_the_saved_walk` and the sim test
`a_walk_of_drive_cut_short_resumes_where_it_stopped`.

Later: a complete walk is kept (schema 49) as the next pass's picture of Drive, and a pass lists
again only the folders marked in `sync_remote_dirty`. The event stream marks the folder a
changed node is in now, and the folder the walk last saw it in, since a move names only its new
parent. Triggers on `sync_entry` mark the folder of every baseline row a pass writes, so a pass
never relies on the echo of its own change arriving in time. A folder new on Drive is listed
whole, which covers changes deep inside it that no walk could map yet. A pass trusts the marks
only while the event stream for the account's own volume has been read in the last 30 seconds,
and walks all of Drive once a day, on `ContinuityLost` and after a new cursor. A folder row
written again unchanged on every pass marked its parent every time, so the row is now written
only when it changes. The triggers delete a folder's mark and insert it again rather than use
`INSERT OR REPLACE`, because the conflict clause of an upsert on `sync_entry` overrides the
trigger's: the second mark of a folder failed the baseline write with a UNIQUE error. Verified
by `a_complete_walk_stays_and_marks_where_the_baseline_changed`,
`a_change_on_drive_marks_the_folders_it_touches`,
`a_listing_done_again_drops_what_the_folder_no_longer_holds` and the sim test
`a_pass_lists_only_the_folders_changed_on_drive`.

Later: every pass keeps a trace of where its time went (`crates/pdfs-fuse/src/sync/trace.rs`),
in the journal as `sync: pass trace` and in `pdfs diagnostics`. The sim test
`a_mirror_pass_reports_where_its_time_went` showed that a file uploaded by a pass also gets a
baseline row without a revision id, because Drive does not list it at once and the upload
returns only its uid. The next pass reads it in full once and records the id.

**Verified:** `revision_ids_fill_only_rows_without_one`, `baseline_rows_are_counted_per_folder`,
`folders_left_syncing_are_reset_to_error`, `only_an_unchanged_row_without_an_id_takes_the_revision`
and `the_smallest_folders_run_first_in_a_burst` on 2026-11-25. Not yet checked on the reporter's
folders.

### B293 — A large trash never lists, and Empty Trash never empties it

**Status:** Fixed (verified 2026-11-22)

**Found:** 2026-11-22. The user reported that the Trash page always showed the same 64 items and
that Empty Trash did nothing.

**Where:** `proton-drive-rs` `enumerate_trash_node_uids`; `crates/pdfs-fuse/src/lib.rs`
`Core::refresh_trash` and `Core::empty_trash`

**Repro:** An account with a few thousand items in the trash. The log shows `background trash
refresh failed error=enumerate trash: no answer within 120s` on every refresh, and Empty Trash
shows `a control request has been running for a long time request=EmptyTrash age_secs=417`.

**Cause:** The SDK sent the trash paging parameters in lower case, unlike every other paged
request, and kept asking while pages came back full. On a large trash the listing never
finished. The refresh therefore timed out every time, and the page kept the rows of the last
refresh that had got anywhere. Empty Trash listed the trash first, with no time limit, so the
`DELETE` was never sent. A refresh also decrypted every trashed file again, and rewrote the whole
table after every chunk.

**Fix:** SDK 0.12.5 sends `Page` and `PageSize` and stops on a page that brings nothing new.
The refresh reads only nodes it has not stored yet, without unlocking file keys, and keeps the
time the server says each was trashed. Rows go only once the whole listing is in. Empty Trash
sends the `DELETE` at once, under the trash call time limit, and clears the stored listing.
Restore and Delete Permanently drop their rows right away. Schema v47 indexes `trash.parent_uid`
and drops the stored rows once, so they are read again with real deletion times.
SDK 0.12.6 accepts the `202 Accepted` the server answers to the `DELETE`; it empties the trash
in the background, and Empty Trash had reported that answer as an error.

**Verified:** `cargo test -p pdfs-fuse the_trash_lists_by_folder_and_empties -- --ignored`, the
new `trash_upsert_keeps_other_rows_and_retain_drops_unlisted_ones`, and the SDK paging tests on
2026-11-22. Live on the affected account the same day: the listing read all 3379 items in
2.8 s and stored them in 23 s, and Empty Trash emptied it on the server (the next refresh
removed all 3379 rows).

### B292 — Two programs changing settings at once lose one of the changes

**Status:** Fixed

**Found:** 2026-11-15, reading every writer of `config.json` while adding settings to Preferences.

**Where:** `crates/pdfs-core/src/config.rs`, `AppDirs::save_config` and its callers in the app,
the tray and the daemon

**Repro:** Change the cache size in Preferences (the daemon writes `cache_budget`) while the app
saves the window size or the tray hides itself. Both read the file before either wrote it, and
the one that wrote last puts the other setting back. Not seen in the field; the window is a few
milliseconds, but more settings in the app make it more likely.

**Cause:** Every writer loaded the file, changed one field and wrote the whole file back, with
nothing ordering them. The atomic rename kept the file whole, not the changes.

**Fix:** `AppDirs::update_config` reads, changes and writes under an `flock` on
`config.json.lock`, and every writer goes through it. It refuses an unreadable file before
applying the change (B223). A lock held longer than 5 seconds is reported as an error instead of
waited on.

**Verified:** `cargo test -p pdfs-core config::tests` on 2026-11-15,
`concurrent_changes_to_different_settings_are_all_kept` and
`a_change_is_never_applied_over_an_unreadable_config`.

---

### B291 — On Fedora 45's oo7, every saved sign-in is lost at the next reboot

**Status:** Fixed, not verified live
**Found:** 2026-11-15, from the reporter's package list in
[issue #78](https://github.com/narrrl/proton-drive-linux/issues/78): `oo7-daemon-0.7.0~beta^1.e91b98a`,
the build Fedora 45 and 46 ship as stable, from before oo7's
[7fb11dd](https://github.com/linux-credentials/oo7/commit/7fb11dd111c4be8fec01996e3caa31c44fa962b3)
("server: Write item changes to the keyring file"). See
[the investigation](ISSUE-78.md#setsecret-is-kept-only-in-memory-in-fedoras-oo7).
**Where:** `crates/pdfs-core/src/auth.rs`, `write_stored`; `proton-auth-rs` (`secret_service.rs`, moved from `crates/pdfs-core/src/secretservice.rs`)

**Repro:** With oo7-daemon at e91b98a, save the session blob, save it again with a new refresh
token, and restart oo7-daemon. The read after the restart returns the first blob. The keyring
store writes an existing item with `SetSecret`, and that oo7 build applies `SetSecret` only to the
item in memory; the keyring file keeps what `CreateItem` wrote. Within a boot every read returns
the new tokens, so nothing looks wrong. After a reboot the daemon resumes with the refresh token
of the last `pdfs login`, which Proton spent long ago: `InvalidRefreshToken`, and the user has to
sign in again. Typing the password at login, or the fixes for B284 and B285, change nothing.

**Cause:** A bug in that oo7 build, fixed in oo7 0.7.0 but not packaged by Fedora. Every token
refresh pdfs saved went through the one call it does not persist.

**Fix:** An existing entry is saved by `CreateItem` with `replace`, which that build writes to the
file: a new item in the old one's collection, with its label and all its attributes, so the
provider replaces the old one. A duplicate that a provider leaves behind is removed; if it cannot
be, the new item is taken out again and the save falls back to the usual `SetSecret`. The first
save, a locked item, two matching items, or any failure before the new item exists also fall back
to it. The connection used for this never shows a prompt. The daemon log now has a short
fingerprint of the refresh token at each start and each save, so a log across a reboot shows
whether the keyring returned the last token saved.

**Verified:** 2026-11-15, `real_secret_service_keeps_the_last_save_across_a_provider_restart`
(ignored; needs a throwaway Secret Service) against oo7-daemon built at e91b98a: with the
in-place write it reads `r1` after the restart, with this change `r3` and one item. The same test
and `real_secret_service_survives_a_provider_restart` pass against gnome-keyring. Not yet run on
a Fedora 45 desktop with a real account.

---

### B290 — Reopening the database right after closing it can be refused as another daemon

**Status:** Fixed, 2026-11-15
**Found:** 2026-11-15, CI on `chore/release-3.8.0` (fd6b2d3):
`db::tests::what_a_create_sent_outlives_a_newer_blob_its_trash_and_a_restart` failed once with
"another Proton Drive daemon is already using /tmp/pdfs-create-sent-….db". It passes on its own.
**Where:** `crates/pdfs-core/src/db/mod.rs`, `acquire_single_writer_lock`

**Repro:** In one process, drop a `Db` and open the same file again while another thread spawns a
child process. Rare; seen once in about 500 tests that run in parallel, several of which spawn
processes.

**Cause:** The single-writer lock is a `flock` on `<db>.lock`, and a `flock` belongs to the open
file, not to one descriptor. A child holds a copy of every descriptor from its fork until its exec
closes the `O_CLOEXEC` ones. A lock dropped by the parent in that moment stays held by the child,
and an immediate reopen gets `EWOULDBLOCK`, which reads as a second daemon.

**Fix:** A refused lock is retried every 20 ms for up to 500 ms before it counts as another
daemon. That covers any fork-to-exec window. A real second daemon is still refused, half a
second later.

**Verified:** `cargo test -p pdfs-core` on 2026-11-15, including
`a_second_writer_is_refused_while_the_first_holds_the_database`.

---

### B289 — The Takeout import mixes in other services and drops location and live photos

**Status:** Fixed, not verified live
**Found:** 2026-11-15, auditing the Google Photos import alongside
[issue #94](https://github.com/narrrl/proton-drive-linux/issues/94).
**Where:** `crates/pdfs-core/src/takeout.rs`; `plan` and `upload_takeout_photo` in
`crates/pdfs-fuse/src/takeout.rs`

**Repro:** Import a Takeout export that also holds `Drive/` or `YouTube/`, with Pixel motion
photos, iPhone live photos and photos that have a place in Google Photos.

**Cause.** Five gaps in what the import carried over:
- The service folder was dropped without being checked, so media from other Google services in
  the same export landed in the photo timeline.
- `geoData` was never read, although `docs/PHOTOS.md` said the import takes locations from the
  export, and the SDK had no way to upload a location.
- The two halves of a live or motion photo uploaded as unrelated photos, the `.MOV` half usually
  without a date, and the `.MP` half of a Pixel motion photo was skipped as unknown.
- `creationTime`, the day the photo reached Google, outranked the date in the file name and the
  photo's own EXIF.
- A sidecar with `null` in `favorited`, a numeric `timestamp` or a `0` timestamp lost its other
  fields or filed the photo under 1970.

**Fix:** The Photos service is the folder whose sidecars carry `photoTakenTime`, and only it is
imported (everything, when no folder does). `geoData`, else `geoDataExif`, becomes the photo's
`Location` attribute through SDK 0.12.0's `PhotoUploadMetadata::location`; `0, 0` is no position.
Stills and videos with the same stem in one folder (`IMG_1.HEIC` + `IMG_1.MOV`,
`PXL_1.MP.jpg` + `PXL_1.MP`) are paired unless their dates are minutes apart: the still is
tagged as a live or motion photo, the video is uploaded after it with `main_photo_uid` and takes
its date and place. The capture time is `photoTakenTime`, then the name, then EXIF, then
`creationTime`. Favorites are also set on photos that were already on the account.

**Verified:** `takeout::tests` in `pdfs-core` (services, locations, timestamps, live keys) and
`pdfs-fuse` (pairing, skew, folded copies). Not run against a real export and account.

---

### B288 — An interrupted Takeout import reads as finished, and one error ends it

**Status:** Fixed, not verified live
**Found:** 2026-11-15, auditing the Google Photos import alongside
[issue #94](https://github.com/narrrl/proton-drive-linux/issues/94).
**Where:** `crates/pdfs-fuse/src/takeout.rs`; `refresh_takeout` in
`crates/pdfs-gui/src/app/pages/takeout.rs`; `cmd_import_google_photos` in
`crates/pdfs-cli/src/main.rs`

**Repro:** Start an import of several archives, one of them damaged, and restart the service
while it uploads.

**Cause.**
- The import state lived only in memory. After a restart `ImportStatus` had no summary, and the
  app announced "Import finished". The archives had to be chosen again to continue.
- A daemon shutdown broke the upload loop but still filed albums and logged a success.
- One unreadable archive failed the scan, and a failed request in the middle of the run
  discarded every count and skipped the albums for what had uploaded.
- The progress total counted photos already on the account, so the bar stopped short of the
  end; a dry run reported "Would upload: 0"; the job's phases reached the app in English.

**Fix:** The last run's archives and summary are kept in `takeout-import.json` in the state
directory. A run still marked running at start-up is `interrupted`, and `ImportStatus` lists
its archives as `resumable`; `ResumeImport` (`pdfs import-google-photos --resume`, **Resume** in
the app) starts it again, and the duplicate check skips what is there. An unreadable archive is
listed in `unreadable_archives` and the rest imports. A failure keeps the counts and still files
albums. `ImportStatus` carries the phase and its own progress, the summary says `dry_run`,
`to_upload` and `error_kind`, and the app words them in the user's language. The inline
timeline refresh of an empty gallery waits for a refresh already running instead of starting a
second one (`refresh_timeline_joined`).

**Verified:** `takeout::tests` in `pdfs-fuse` (saved state, resumable runs) and `pdfs-core`
(unreadable archive), and the CLI tests for `--resume` and the exit status. Not run live.

---

### B287 — A photo draft left by an interrupted upload blocks that name

**Status:** Fixed, not verified live
**Found:** 2026-11-15, reading the SDK upload path for
[issue #94](https://github.com/narrrl/proton-drive-linux/issues/94).
**Where:** `upload_photo_from`, `upload_file_from_inner` and `abandon_file_draft` in
`proton-drive-rs` (SDK 0.12.0)

**Repro:** Interrupt a photo upload after its draft is created, sign in again, and upload a
photo with the same name.

**Cause.** Photo uploads replaced a leftover draft only when its `ClientUID` was the current
session's. A new login is a new session, so the next upload of that name failed with 2500. A
failed upload also never deleted its own draft, which the C# and TypeScript SDKs do.

**Fix:** SDK 0.12.0 adds `PhotoUploadMetadata::replace_existing_draft`, which the Takeout import
sets, and deletes the draft of a new file or photo whose upload fails. After a failed seal it
only does so on a definite rejection, because a seal lost in transit may have been applied.

**Verified:** SDK unit test `draft_cleanup_only_after_a_definite_seal_rejection`. Not run live.

---

### B445 — The Takeout import says it is complete when a favorite or album photo is refused

**Status:** Fixed (unverified)
**Found:** 2026-12-27, reading what the import does with Drive's answers
**Where:** `mark_favorites` and `link_albums` in `crates/pdfs-fuse/src/photos/takeout.rs`

**Repro:** Import an export with favorites and albums, and let Drive refuse one of them. The import ends with "Finished.", and the
photo is not a favorite, or not in its album.

**Cause.** Drive answers for each photo on its own. For favorites only the request as a whole was looked at. In an album every refusal
was taken for a photo that was there already, and an album that could not be made or read was only in the log.

**Fix.** Every answer is counted. The import says how many favorites and album photos were not set, in the app, in
`pdfs import-status` and as the exit status of `--wait`, and importing the same archives again tries them again. Photos that are in an
album already are looked up first and not sent, so a refusal is one. The video of a live photo is left to its still only when Drive has the
two linked. Drive refuses such a video on its own, so an album that has only the video gets the live photo. A video that is not linked
is sent and counted like any other photo.

**Test:** `photos::takeout::tests::a_favorite_or_album_photo_drive_refuses_is_counted` and
`a_video_is_left_to_its_still_only_when_drive_has_them_linked`. The albums of live photos were checked on 2026-12-30 on a live account.

---

### B448 — A photo that is a favorite already cannot be marked as one

**Status:** Fixed, checked on 2026-12-30 on a live account
**Found:** 2026-12-30, importing an export with a favorite twice on a live account
**Where:** `Photos::set_photo_favorite` in `crates/pdfs-fuse/src/photos/timeline.rs`, `mark_favorites` in `takeout.rs`

**Repro:** Mark a photo as a favorite on a phone, and before the gallery shows it, press its star here. The answer is "Photo is
already tagged as favorite.", and the star stays empty until the timeline is read again. `pdfs favorite` fails the same way.

**Cause.** Drive has no "done" for a photo that is a favorite already. It answers `AlreadyExists`, which was taken for a refusal. An
import marks the photos of an earlier run again, on the belief that Drive takes that. Taking off a mark that is not there does succeed.

**Fix.** All favorites are marked in one place, `Photos::add_favorites`, which reads `AlreadyExists` as what it says: the photo is a
favorite. Any other error is still one.

**Test:** `photos::thumb_tests::a_photo_that_is_a_favorite_already_counts_as_marked`.

---

### B286 — Resuming a Takeout import fails on a draft with no content hash

**Status:** Fixed, not verified live
**Found:** 2026-11-15, [issue #94](https://github.com/narrrl/proton-drive-linux/issues/94)
(3.7.0, Fedora). An import stopped by a restart failed every re-run at once with
`check for existing photos: serialization error: invalid type: null, expected a string at line
1 column 2063`.
**Where:** `FoundPhotoDuplicateDto` in `proton-drive-rs` (SDK 0.11.0)

**Repro:** Interrupt a photo upload after its draft is created, then run the import again.

**Cause.** The duplicates endpoint sends `ContentHash` (and can send `Hash`) as `null` for a
draft, as its API schema says. The SDK declared both as `String` with `#[serde(default)]`,
which covers a missing field but not `null`, so one draft failed the whole batch of 150 names
and the import ended before uploading anything.

**Fix:** SDK 0.12.0 makes both fields optional and skips drafts, trashed links and candidates
without hashes, like the TypeScript SDK. Every other defaulted DTO field reads `null` as its
default too, and an undecodable response is logged with its path.

**Verified:** SDK unit tests `duplicate_response_tolerates_null_fields_and_skips_drafts` and
`duplicate_response_tolerates_a_null_list`. Not run against the reporter's account.

---

### B285 — A restarted Secret Service leaves the process on a dead session

**Status:** Fixed (unverified)
**Found:** 2026-11-14, following up [issue #78](https://github.com/narrrl/proton-drive-linux/issues/78)
(signed out after every cold boot on Fedora 45, which replaced gnome-keyring with oo7). See
[the investigation](ISSUE-78.md#a-restarted-secret-service).
**Where:** `crates/pdfs-core/src/auth.rs`, `with_keyring_entry`

**Repro:** Write the session blob, restart the Secret Service provider
(`gnome-keyring-daemon --replace`, or `oo7-daemon --replace`), then read or write it again from
the same process. `dbus-secret-service-keyring-store` keeps one D-Bus connection and one Secret
Service session for the life of the process, and pdfs installed it once. The session exists only
in the provider's memory, so the new provider answers every `GetSecret` and `SetSecret` with
`org.freedesktop.Secret.Error.NoSession`, for as long as the process runs. A fresh store in the
same process reads the same entry fine. oo7's systemd unit restarts the daemon on failure, and
both providers can be replaced, so the daemon could meet this mid-session. A token refresh after
that point reached only memory and the kernel keyring: B61's retry kept asking on the dead
session, and the next cold boot read the spent refresh token (`InvalidRefreshToken`).

**Fix:** Every keyring call goes through `with_keyring_entry`. A platform failure (which is what
`NoSession` and other D-Bus errors become) logs "the Secret Service failed this process's
connection; reconnecting", drops the store unless another thread already replaced it, and makes
the call once more on a new connection and session. A locked keyring, a dismissed prompt and a
missing entry come back unchanged. Affects the daemon, the app and the tray alike.

**Verified:** `auth::tests::a_dropped_secret_service_session_is_reconnected_and_retried`,
`a_rotation_lands_at_once_after_the_keyring_restarts` and `a_locked_keyring_is_not_reconnected`
on the in-memory store. The ignored `auth::tests::real_secret_service_survives_a_provider_restart`
passes against gnome-keyring 51.1 and oo7 0.7.1 (built from its tag), each in a throwaway session
bus and restarted with `--replace`; it checks that a reconnect actually happened. A standalone
program holding one store, as before the fix, gets `NoSession` on read and write after the same
restart under both providers. Whether the reporter's oo7 restarts during a session is not known.

---

### B451 — A folder with an ampersand in its path is not shown in the settings

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading which rows of the app take Pango markup
**Where:** `mountpoint_row` in `crates/pdfs-gui/src/app/pages/status.rs`, `photo_viewer.rs`, `widgets/player.rs`

**Repro:** Choose a Proton Drive folder such as `~/R&D`. The settings show no path for it.

**Cause.** A row, a toast and a status page take Pango markup unless told otherwise, and a bare `&` or `<` is not valid markup, so the
text is left out. The other rows that show a path or a message say that it is plain text. This one did not, nor did the message when
a video cannot be opened as a file, and the reason a file does not play.

**Fix.** All three show plain text.

---

### B284 — A keyring entry reported missing discards refreshed session tokens

**Status:** Fixed (unverified)
**Found:** 2026-11-14, investigating [issue #78](https://github.com/narrrl/proton-drive-linux/issues/78)
after the reporter's oo7 0.7.0 retest ruled out the original persistence fix as a sufficient
explanation. See [the investigation and isolated reproducer](ISSUE-78.md).
**Where:** `crates/pdfs-core/src/auth.rs`, `TokenSink::flush`

**Repro:** Refresh a session while the keyring lookup reports `NoEntry` for its existing blob.
oo7 0.7.0 does this for a locked collection (upstream #614), reproduced with fake tokens on a
private D-Bus connection. pdfs dropped the pending rotation and returned success, leaving the
spent refresh token in the saved blob without triggering B61's retry or kernel recovery paths.
The running session can still work, but restarting it exposes the stale saved credentials.

**Fix:** Propagate the missing-session error so the rotation stays pending and is retried.
Persistence still requires the matching existing blob; a retry never recreates a deleted
session or overwrites a new login. This does not make a locked keyring writable, and pending
tokens still need to reach it before power-off to survive a cold boot.

**Verified:** The two regression tests
`auth::tests::a_temporarily_missing_session_does_not_discard_a_rotation` and
`auth::tests::retrying_a_missing_session_never_recreates_it_or_overwrites_a_new_login`
failed before the fix and pass afterward. The oo7 fixture confirms its locked lookup behavior
and repeated binary `SetSecret` persistence. The reporter's complete Fedora cold-boot sequence
has not been reproduced; issue #78's precise trigger remains unconfirmed.

---

### B449 — pdfs sync flush shows nothing while it waits

**Status:** Fixed, checked on 2026-12-30 in a terminal on a live account
**Found:** 2026-12-30, reading the CLI
**Where:** `cmd_sync_flush` in `crates/pdfs-cli/src/sync.rs`

**Repro:** Run `pdfs sync pause`, save a file and run `pdfs sync flush`. It waits and says nothing, also not that sync is paused.

**Cause.** The line with the number of changes left is written over in place, so it does not end. Standard output holds a line back until
it ends, and nothing sent it on. All of it came out when the wait was over.

**Fix.** Each change of the line is sent on at once. A file or a pipe gets each one on a line of its own, without the terminal codes
that clear a line.

**Tests:** `sync::tests::a_wait_shows_how_far_it_is_at_once`, `sync::tests::a_wait_writes_no_terminal_codes_to_a_file`.

---

### B283 — Videos have no thumbnail outside Photos, and a `.ts` recording looks like source code

**Status:** Fixed, not verified live
**Found:** 2026-11-14, from a user report: large `.ts` video recordings in My files showed a text
icon, and no video in My files had a thumbnail although the same videos had one in Photos.
**Where:** `is_video_file_name` in `crates/pdfs-core/src/control.rs`; `generate_thumbs` and
`sample_video` in `crates/pdfs-fuse/src/photos.rs`; `bind_file_thumbnail` in
`crates/pdfs-gui/src/app/widgets/thumbnails.rs`

**Repro:** Put an `.mp4` and a recorded `.ts` of a few GB in My files and open the folder in the
app's grid view. Both show a generic icon, and the `.ts` shows a text one.

**Cause.** Four things:
- File views asked the daemon for thumbnails of images only (`is_thumbnail_image_name`), so a
  video was never asked for.
- `.ts` is TypeScript as often as it is an MPEG transport stream. Drive stores both as
  `application/octet-stream`, and every place that names a file's type went by the extension:
  the browser's icon list had no `.ts`, GIO guesses text, and the opener's `@text` class listed
  `.ts`.
- The daemon downloaded a video whole into memory for one frame, so it refused anything over
  256 MiB, and the size check behind that refusal asked the Photos client, which knows nothing
  of a My files node.
- `file_thumbs` never asked for the thumbnail an uploader attached, on the belief that only
  Photos nodes have one. This client attaches one to every upload it can make one for.

**Fix.** `is_video_file_name(name, size)` is the one rule: a video extension, and for `.ts` a
size of at least 1 MiB. The browser icon, the thumbnail gate, the launcher's icon and type, and
the opener's classes use it. For a file view, the daemon first asks Drive for the file's own
thumbnail. Without one, a video of up to 24 MiB is downloaded whole. A larger one brings its first
16 MiB, and for an MP4 or MOV whose `moov` box lies further in, the box headers on the way and
that box. The parts are laid out at their offsets in a sparse staging file, which ffmpeg reads.
A `.ts` whose head lacks the 0x47 sync byte is recorded as having no thumbnail.

**Test:** `a_ts_file_is_a_video_only_at_the_size_of_one` and
`listings_thumbnail_images_and_videos` in `crates/pdfs-core/src/control.rs`;
`a_ts_file_opens_as_media_or_text_by_its_size` in `crates/pdfs-core/src/opener.rs`;
`a_large_mp4_downloads_its_head_and_its_index` and the other `sample_video` tests in
`crates/pdfs-fuse/src/photos.rs`; the simulation
`a_video_thumbnail_downloads_a_small_part_of_the_video`, which reads under 34 MiB for two
videos of over 70 MiB and takes nothing from a video with an uploader's thumbnail.
`real_video_fixture_yields_a_frame` passed on 2026-11-14 with ffmpeg 9.0 for a 46 MB MP4 with its
index at the end, an MPEG-TS and an MKV.

### B282 — A file kept offline is downloaded again after a change made elsewhere

**Status:** Fixed, not verified live
**Found:** 2026-11-13, while looking into B281. Nothing downloaded a pinned file again after the
pin had downloaded it once.
**Where:** `apply_event` in `crates/pdfs-fuse/src/background.rs`; the new pin keeper in
`crates/pdfs-fuse/src/keeper.rs`

**Repro:** Pin a file, then change it from another device. The event deletes the cached copy.
The file stays listed as kept offline, `cached` is false, and the next read downloads it, or
fails without a network. Rename or move it elsewhere and the same happens, though its content
did not change. Add a file to a pinned folder from another device and it is never downloaded.
A folder pin whose downloads failed while the link was down never retries them.

**Cause:** A remote change to a known node called `ContentCache::evict`, which does not check
pins, and only the pin request itself downloaded anything. The copy was also stored under the
size the listing held at pin time. That is the ciphertext size until the size upgrade lands
(B12), and a copy stored under it never matches the plaintext it holds.

**Fix:** A remote change no longer evicts a pinned file's copy. The copy is checked against the
revision's `(mtime, size)`, so a read of a newer revision does not take it. A rename keeps the
revision's mtime (B123), so the copy stays valid. A pin keeper thread checks pins again and
downloads files that are missing or stale:

- the pins a batch of remote events changed, after the batch's listings are dropped;
- a pinned folder that gets a new file;
- every pin at startup, when the link comes back, and after the event feed loses continuity;
- a file whose version is restored.

Failed downloads are tried again with a backoff from 30 s to 30 min. Pinning settles a
provisional size before it stores the copy.

**Test:** `a_file_kept_offline_stays_on_disk_through_changes_made_elsewhere` in
`crates/pdfs-fuse/src/sim/daemon.rs`. Another device edits a pinned file and a file in a pinned
folder, and adds a file to that folder. The test waits until all three are cached, then reads
them with the link down. With the keeper disabled, it fails with all three uncached.

---

### B281 — A file in a synced folder cannot be kept offline

**Status:** Fixed, not verified live
**Found:** 2026-11-13. An image was made available offline in the app, and it opened from the app
with no download. `feh` opened it from a terminal and downloaded it each time. The two were not
the same file. The app had kept `~/ProtonDrive/Pictures/photo.png`, in My files. The
terminal opened `~/Pictures/photo.png`, in the on-demand synced folder `~/Pictures`. That
copy is a separate node under Computers, uploaded on its own, with the same name and size but a
different mtime. The daemon treats every program the same way: it does not look at the process
that reads.
**Where:** the `Pin` and `Unpin` handlers in `crates/pdfs-fuse/src/control.rs`

**Repro:** Add a synced folder in on-demand mode and put a file in it. `pdfs pin` on its absolute
path fails with "is not under the mountpoint". A relative path is resolved against My files, so
it keeps a file of the same name there, if one exists, or fails. Reading the file in the synced
folder then downloads it.

**Cause:** Both handlers turned the path into a mount-relative one with `rel_to_mount`, which only
knows the primary mount. B86 moved `ls`, `refresh`, `rm` and `mv` to `route_to_mount`, which finds
the mount that serves an absolute path. Pin and unpin were left out.

**Fix:** Pin and unpin route through `route_to_mount` and run on the mount that owns the path. A
path in a mirror folder gets an error that says its files are already on this computer. The pin
registry records the absolute local path for a pin made through an on-demand folder, so
`pdfs pins`, the prompt and the HUD open the file through the folder it was kept from. Pins
under the primary mount still record the path relative to it.

**Test:** `pinning_a_file_in_an_on_demand_folder_keeps_that_folders_copy` in
`crates/pdfs-fuse/src/sim/daemon.rs`. It pins a file through an on-demand folder's absolute path,
takes the link down, and reads the file through that folder.

---

### B450 — One failed connection ends a video that is playing

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the video server after B442
**Where:** `Server::open` in `crates/pdfs-fuse/src/gallery/video.rs`

**Repro:** Let the daemon run out of file descriptors for a moment while a gallery video plays, and seek. The player gets no connection
any more until the video is opened again.

**Cause.** The player makes a new connection for every seek. An accept that failed ended the whole stream, also for a passing reason: no
file descriptor to spare, or a player that gave the connection up.

**Fix.** The stream waits a second and takes the next connection, as the control socket does since B442.

**Test:** `gallery::video::tests::a_failed_accept_does_not_end_the_stream`.

---

### B280 — Uploading a batch of large photos swaps the machine until the daemon is killed

**Status:** Fixed, not verified live
**Found:** 2026-11-12, after B279. 868 new pictures (15.6 GiB) were copied into
`~/ProtonDrive/Pictures`. Each restart reached 1.7 GiB resident and 9.8 GiB of swap within 40 s.
The 16 `pdfs-drain-*` threads were all busy, cgroup memory pressure (`full avg10`) was 77 %, and
the system's 15 GiB of swap was full. The watchdog killed the daemon, and the next start did the
same. The largest picture was a 97 MB JPEG of 11656×8742 pixels.
**Where:** `upload_thumbnails_with` and `scale_thumbnail` in `crates/pdfs-fuse/src/photos.rs`

**Repro:** Queue more large photos than there are drain workers, for example by copying a folder
of 100-megapixel JPEGs into the mount, and start the daemon.

**Cause.** Every upload of an image builds its thumbnail by decoding the whole file. Nothing
limited how many of these decodes ran at once, so all 16 drain workers did it together. One
102-megapixel JPEG holds about 300 MB of pixels, and twice that when it has to be turned upright.
Sixteen of them do not fit in memory, and `MemoryHigh=2G` throttled the daemon into swap until it
stopped answering.

**Fix.** Each thumbnail decode first takes a share of a process-wide 512 MiB budget. The share is
the encoded size plus 8 bytes per pixel, read from the image header. A 12-megapixel phone photo
still decodes beside four others. A 100-megapixel photo waits until no other decode runs, and
then runs alone. The upload path takes its share before it reads the file.

**Test:** `decode_budget_tests` in `crates/pdfs-fuse/src/photos.rs`. On 2026-11-12 the same queue
on the fixed build peaked at 1.3 GiB resident and 90 MB of swap, with memory pressure near 0 %.

---

### B279 — After a watchdog kill the mount never comes back

**Status:** Fixed, not verified live
**Found:** 2026-11-12, copying a folder of pictures into `~/ProtonDrive/Pictures`. The daemon
stopped answering, the watchdog aborted it after 4 h 39 min (2.5 GiB memory peak, 11.8 GiB swap
peak), and every restart then logged
`create mountpoint /home/narl/ProtonDrive: File exists (os error 17)`. After the dead mounts were
cleared by hand, the next start mounted all six folders and was aborted again, 120 s after it
began, leaving six dead mounts behind once more.
**Where:** `mount_once` in `crates/pdfs-cli/src/main.rs`; `prepare_mountpoint` in
`crates/pdfs-fuse/src/mount.rs`; `crates/pdfs-fuse/src/supervisor.rs`;
`crates/pdfs-fuse/src/systemd.rs`

**Repro:** Kill the daemon with `SIGABRT` while it is mounted. Each restart fails with `EEXIST`
until `fusermount3 -uz` clears every mount. Then restart on an account where hydrating the
metadata cache takes about a minute: the watchdog aborts the new daemon before it pings.

**Cause.** Two faults, one after the other.

1. A dead FUSE mount answers `ENOTCONN`. `create_dir_all` in `mount_once` read that as "absent",
   tried `mkdir`, and failed with `EEXIST`. The daemon retried that error forever and never
   reached `check_mountpoint`, which clears a dead mount.
2. systemd arms the watchdog when the process starts, but the supervisor sent its first ping one
   full period (60 s) after it started. The supervisor starts only once the mount is live: 74 s
   in on this account (70 s of that is hydrating 47 958 nodes). 74 s + 60 s is past the 120 s
   `WatchdogSec`, so the run was aborted just before its first ping.

**Fix.** `mount_once` calls `prepare_mountpoint`, which clears a dead mount before it creates the
directory. Before startup, the daemon sends `WATCHDOG_USEC=` to allow 10 minutes. When the
supervisor first gets an answer from the control socket, it sends the unit's own timeout back.
The supervisor also probes and pings on its first tick, not one period later. A startup that
hangs for good is still aborted, only later.

The daemon stopped answering during the copy because of
[B280](#b280--uploading-a-batch-of-large-photos-swaps-the-machine-until-the-daemon-is-killed).

**Test:** `first_watchdog_ping_is_due_at_once` in `crates/pdfs-fuse/src/supervisor.rs`. The
stale-mount path and the watchdog handshake need a live systemd unit to check.

---

### B454 — With grouping off, a folder opened in the trash shows the whole trash

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the Trash page
**Where:** `render_trash` in `crates/pdfs-gui/src/app/pages/trash.rs`

**Repro:** On the Trash page, turn off "Group by original folder" and open a trashed folder. The path at the top names the folder, and
the list under it is the whole trash.

**Cause.** The grouping was looked at before the place, so with it off every place showed the one long list.

**Fix.** An opened folder shows what it holds, whatever the grouping.

**Test:** `trash::tests::an_opened_trashed_folder_shows_what_it_holds_with_and_without_grouping`.

---

### B278 — `sync list` and `devices list` show the last sync as epoch seconds

**Status:** Fixed, not verified live
**Found:** 2026-11-02, issue #46. The reporter's `pdfs sync list` on 3.6.0 read
`synced: 1793570850`, a pass that finished at 2026-11-01 22:07 UTC.
**Where:** `cmd_sync` and `cmd_devices` in `crates/pdfs-cli/src/main.rs`

**Repro:** Let a synced folder finish one pass and run `pdfs sync list`, or `pdfs devices list`
on an account with a device that synced.

**Cause.** Both commands printed `last_sync` with `to_string()`. The activity feed already
formats the same epoch seconds with `format_epoch`.

**Fix.** Both columns go through `last_synced`, which prints `MM-DD HH:MM` in UTC like
`pdfs activity`, and `never` for 0 or no value. `--json` output is unchanged.

**Test:** `last_synced_shows_a_time_not_epoch_seconds` in `crates/pdfs-cli/src/main.rs`.

---

### B277 — My files mounted over a folder with files in it, and hid them

**Status:** Fixed, not verified live
**Found:** 2026-10-31, issue #67. The reporter chose an existing working folder as the My files
location. Its folders disappeared and looked deleted; they came back when the service stopped.
**Where:** `mount_with` and `check_mountpoint` in `crates/pdfs-fuse/src/mount.rs`;
`crates/pdfs-core/src/mountpoint.rs`; `prompt_mountpoint` in
`crates/pdfs-gui/src/app/pages/status.rs`

**Repro:** Stop the service. Put a file and a folder in `~/ProtonDrive`, or choose a folder with
files in it under Preferences → General → Location. Start the service. The files are hidden
under the mount: not uploaded, not in the queue, and back only once the service stops.

**Cause.** FUSE mounts over a folder that is not empty without a word, and nothing checked the
folder first. `mount_once` only created it. On-demand synced folders were already checked when
they were mounted again after a restart (`restore_ondemand_mounts`); My files was not. The
folder picker took any folder.

**Fix.**

- The daemon refuses to mount My files over a folder with anything in it, hidden files
  included, before it fetches the root or starts a worker. A dead mount is cleared first, so it
  can be listed. One of this client's own live mounts is left to the mount, which clears it as
  before.
- The refusal is a mount failure like any other: it backs off and tries again, so emptying the
  folder is enough. The failure record now carries the folder and its first entries
  (`MountFailure::not_empty`), which an older reader ignores.
- The app explains it in the user's language, and offers to open the folder or choose another
  one. The folder picker refuses a folder with files in it.

Merging an existing folder into My files is not done here. #67 proposes `pdfs sync attach` for
that, as a separate change.

**Test:** `a_folder_with_files_is_refused_and_named`, `a_hidden_file_alone_is_enough_to_refuse`,
`an_empty_or_missing_folder_takes_the_mount` in `crates/pdfs-core/src/mountpoint.rs`;
`a_failure_an_older_daemon_wrote_still_reads` in `mountfail.rs`;
`a_mount_refused_over_files_is_recorded_as_such` in `crates/pdfs-cli/src/main.rs`; the
simulation `a_mount_over_local_files_is_refused_and_leaves_them_alone`.

---

### B276 — A stop can end with a panic in a thread the stop never waited for

**Status:** Fixed, checked on 2026-11-01 by an account run of `scripts/fuse-acceptance.sh
--journal-check --durability`: eight daemon restarts, and no panic in the journal
**Found:** 2026-10-31, by an account run of `scripts/fuse-acceptance.sh --journal-check
--durability` against the audit branches. Every case passed, and the run still failed. During
the restart in the durability case on My files, the journal had three
`ERROR fuser::reply: Failed to send FUSE reply: No such file or directory (os error 2)` lines,
and after them a panic that the check did not report:

```
thread '<unnamed>' (1536340) panicked at .../tokio-1.53.1/src/runtime/time/entry.rs:539:9:
A Tokio 1.x context was found, but it is being shutdown.
```

The same panic is in the journal of a 3.6.0 stop on 2026-10-28, twice. B91 first saw it in a
meta worker.

**Where:** `mount_once` and `release_runtime` in `crates/pdfs-cli/src/main.rs`;
`JournalWatch` and `journal_problems` in `scripts/fuse-acceptance.py`.

**Cause.** A stop joins the drain workers, the sync engine and the FUSE worker pool, and then
`mount_once` shut the tokio runtime down. Other threads also use the runtime and are never
joined: a size lookup for a listing, a profile backup, a control request, a database vacuum.
A request still in progress when the stop began can start one of them. The thread id here is
nine below the next daemon's pid, so this thread started during the stop. Once the runtime is
shut down, that thread's next timer panics. Every call to Drive has a timer, because each one is
bounded.

The three `fuser::reply` lines are part of a correct stop. The stop aborts each mount's FUSE
connection so the unmount cannot hang. A request that was still running replies after that,
and the kernel answers a reply on an aborted connection with `ENOENT`.

The journal check matched only the `ERROR` token. A panic goes to stderr with no tracing level,
so the check did not see it.

**Fix.**

- On a stop, `release_runtime` leaves the runtime running for the process to end with, instead
  of shutting it down. The process exits right after, so a thread the stop did not wait for
  can finish its call or be ended by the exit, but it cannot panic. A mount that is about to
  be tried again still shuts its runtime down with the 2 s limit from B165, because a new
  runtime replaces it.
- The journal check counts `panicked at` lines.
- The journal check ignores the `ENOENT` reply error between the connection abort and the end
  of that stop ("daemon stopping", or "control socket listening" for a mount that comes back).
  At any other time the error still counts.

Making the bounded call helpers refuse new calls once the stop flag is set was rejected. The
stop sets that flag before it waits up to 10 s for the drain workers, so the refusal would cut
off the second half of an upload the stop is waiting for.

**Test:** `a_thread_left_running_at_a_stop_can_still_use_the_runtime` and
`a_mount_tried_again_shuts_its_runtime_down` in `crates/pdfs-cli/src/main.rs`. With the old
shutdown, the first one fails with the same panic at `entry.rs:539`. The new journal
filter was run on the journal of the run that found this: the three reply errors are no longer
counted, and the panic is.

---

### B275 — On a slow link, a file's last write can land only in a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-10-31, CI on #60: `one_client_on_a_slow_link`, profile `one-client-wifi` seed 2,
failed with `Drive does not hold what the clients wrote, 120s after the links came up`. The
same seed passed 4 times locally, and #60 changes no daemon logic, so the failure depends on
timing.
**Where:** `Drain::drain_revision` in `crates/pdfs-vfs/src/drain/revision.rs`

**Repro:** The first CI failure created `x/z/y/a.txt` (37 bytes), wrote 42
bytes into it at offset 20, and brought every link up. Drive then held the file at its first
37 bytes, and the full content was in `x/z/y/a (sync-conflict …).txt`. No other client wrote
to it.

On 2026-11-19, seed 1 of `one-client-echoes` showed the same symptom with delayed,
duplicated, and reordered events. A two-byte overwrite of `x/d` appeared only in a
conflict copy. Local replays passed. The simulation now retains its operation trace
and daemon logs on failure. [CI run](https://github.com/narrrl/proton-drive-linux/actions/runs/44427290348)

On 2026-12-17, `one-client-wifi` seed 7 in a loop, eight at a time, failed this way 6 times in
about 3,400 runs. Each daemon log has `upload abandoned; a newer write superseded it` for the
file, and then `queued write conflicts … based on revision rev1, remote now at rev10` for the
write after it. Drive held the abandoned upload's bytes.

`sim::daemon::tests::a_write_over_a_superseded_upload_whose_answer_was_lost_is_not_a_conflict`
failed 2 of 2 before the fix: Drive held `second` and the conflict copy `third`.

**Cause.** A newer write cancels the upload of the write before it. The cancel stops the upload
only when the upload next reads its bytes, so an upload that has sent its last byte goes on, and
Drive makes the revision. When the answer to it is then lost, the upload fails, and the drain
read the failure as the cancel: it dropped the upload as abandoned. It did not note the bytes as
possibly ours, which it does for any other upload that fails this way (B320). The newer write,
based on the revision before, found Drive at a revision it did not know and was kept as a
conflict copy of the user's own file.

**Fix.** A failed upload notes its bytes as possibly ours before it asks whether it was
cancelled. A cancelled upload that Drive made chains the newer write onto it, as B320 does. One
that Drive did not make is never matched, as B320 already allows.

**Verified:** Seed-7 loop, six at a time for two hours: with #314 alone, 6 of 2,299 runs ended in
this conflict copy; with this fix, B134 and #314, none of 1,706. The same seed-7 loop with all six
fixes (#314, B134, B275, B331, B332, B333), six at a time for two hours, failed 1 of 1,820 runs, in
a way none of them covers (a new `b.txt` landed as a conflict copy after `rename d -> b.txt`
replaced the old one).

---

### B274 — Opening a file for writing fails with EIO while its queued revision lands

**Status:** Fixed, not verified live
**Found:** 2026-10-31, CI: the simulation
`a_file_whose_upload_was_not_read_back_takes_two_writes_at_once` failed once with
`Input/output error` on a write, after `copy queued revision into write scratch failed … No
such file or directory`. It did not fail in 54 local runs.
**Where:** the write open in `crates/pdfs-fuse/src/filesystem.rs`

**Repro:** Write a file, and open it for writing again at the moment its queued revision
finishes uploading. The open fails with EIO, and the program sees its save fail.

**Cause.** The open samples the queued revision, then copies its blob into the new handle's
scratch file. The drain lets go of the pending entry and then deletes the blob when the upload
lands. A blob deleted between the sample and the copy failed the open, although the re-check
just after the copy already retries a revision that changed during it.

**Fix.** A failed copy checks whether the pending entry still names that blob. When it does
not, the revision landed or was replaced, and the open goes around again with the base the
file has now, as the re-check does. Since the drain drops the entry before the blob, a blob
that is gone and still named is a real failure and still returns EIO.

**Test:** none deterministic; the simulation above covers the window.

---

### B273 — A restore proposes another computer's paths when the two share a hostname

**Status:** Fixed (unverified)
**Found:** 2026-10-31, code audit after issue #46.
**Where:** `saved_folder` in `crates/pdfs-core/src/profile.rs`

**Repro:** Two computers with the same hostname, for example both left at a distribution's
default `archlinux`, sync the same device. Restore a folder on one of them. The proposed local
path and mode come from whichever of the two profiles is found first, not from this computer's.

**Cause.** `saved_folder` prefers the profile whose `hostname` matches. The machine id that
B252 added tells computers apart, but this lookup does not use it.

**Fix.** `saved_folder` takes this computer's machine id and prefers the profile written
under it. Without one, it takes the newest profile from a machine with this hostname, which is
still right for a profile from before machine ids, and for this computer after its local state
was lost (the id is local and random, so a reinstall gets a new one). Then, as before, the newest
profile that has the folder.

**Verified:** `profile::tests::computers_that_share_a_hostname_are_told_apart_by_machine_id`
fails without the fix and passes with it, 2026-12-15.

---

### B272 — After a folder is removed and added again, its file events go to the old id

**Status:** Fixed, not verified live
**Found:** 2026-10-31, code audit after issue #53.
**Where:** `rewatch` in `crates/pdfs-fuse/src/sync/engine.rs`

**Repro:** Remove a synced folder and add the same path again before the engine handles the
first `Rewatch`, so both land in one burst. Edits in the folder are not synced until the
two-minute poll, and the same goes for every later edit until the daemon restarts.

**Cause.** `rewatch` matches the watches it has against the ones it wants by path alone. The
path is still wanted, so the old entry stays with the removed folder's id. Its events become
`Reconcile(old id)`, `sync_folder_get` finds no row, and the request is dropped.

**Fix.** `keep_wanted` keeps a watch whose path is still wanted and gives it the id the
folder list has now.

**Test:** `a_re_added_folder_keeps_its_watch_under_the_new_id` in `pdfs-fuse`.

---

### B455 — A list Drive refused reads as an empty one

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the pages of the app
**Where:** `load_shared` in `crates/pdfs-gui/src/app/pages/shared.rs`, `load_devices` in `devices.rs`

**Repro:** Open "Shared with me" or "Computers" while Drive refuses the listing or cannot be reached. The pages say "Nothing
Shared with You", "No Saved Links" and "No other computers".

**Cause.** Only a daemon that did not answer counted as a failure. An error in its answer was taken as an empty list.

**Fix.** Each list says that it could not be read, and why. This computer's own row stays, since its folders are known here.
Invitations that could not be read leave the ones last read.

**Test:** Looked at in the running app, against `demo_daemon` answering those three requests with an error.

---

### B271 — One failed listing makes a large first sync start over from nothing

**Status:** Fixed, not verified live
**Found:** 2026-10-31, code audit after issue #46: a folder of about 19,900 items restored on a
second computer sat at `scanning…` with nothing downloaded, and the journal showed
`RequestTimeout (http 408)`. On 2026-11-01 the reporter's 3.6.0 journal showed the same pass
failing four times in four minutes with `reconcile failed id=1 error=enumerate …: HTTP transport
error`, after the laptop woke from sleep; a later pass finished.
**Where:** `walk_remote` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** Restore or add a mirror folder with tens of thousands of items on Drive, on a link
that drops a request now and then. The pass walks the whole remote tree before it downloads
anything. When one folder's listing fails after the SDK's retries, the pass fails, and the
next one walks the whole tree again. On a slow enough link it never gets past the walk.

**Cause.** Each `enumerate_folder_children_node_uids`, `enumerate_nodes_light` and
`enumerate_nodes` call in the walk ends the whole walk through `?`. Nothing is applied until
the walk is done. Files that did download keep their baseline rows, so only the walk is lost,
but on a first sync that is all of it. Progress is also counted only after a folder's full
listing, so a large folder shows `scanning…` with 0 checked for a long time.

**Fix.** A listing that fails below the sync root records that folder as a gap in
`RemoteGaps`, next to the folders whose listing came back short. The planner deletes nothing
under a gap, the rest of the pass still applies, and the pass report names the folder as
tried again next pass. A failed listing of the root itself still fails the pass, since there is
nothing left to apply. The progress count inside one large folder is unchanged.

**Test:** `a_folder_that_failed_to_list_hides_everything_under_it` in `sync::planner`.

---

### B270 — One file left in a mirror folder clears the wipe guard for all the others

**Status:** Fixed (unverified)
**Found:** 2026-10-31, code audit after issue #46, whose reporter emptied a synced folder
several times.
**Where:** `guard_local_wipe` and `guard_remote_wipe` in `crates/pdfs-fuse/src/sync/planner.rs`

**Repro:** Sync a mirror folder with many files. Make all of them but one unavailable here: a
half-mounted disk, a restored backup that brought back one file, or a script that emptied the
folder and wrote one file back. The next pass trashes every other file on Drive. On a device
that two computers sync, the other computer then deletes its copies too.

**Cause.** The guard refuses a pass only when every baseline path is missing. One surviving
path is enough to clear it, so it guards against an empty folder and nothing short of that.
The remote guard has the same shape.

**Fix.** Both guards also refuse a pass when nine in ten or more of the tracked paths of a
folder with at least 20 are missing at once (`looks_like_a_wipe`). The folder goes into error with
the count in its reason, `pdfs diagnose` reports it, and **Sync From Scratch…** brings the files
back. A smaller folder still stops only on a total loss, since an ordinary cleanup can delete most
of it.

The user can also say that the deletion was meant: **Confirm Deletion…** in the folder's menu, or
`pdfs sync confirm-deletions ID` (`pdfs-sync/src/held.rs`). The word holds for the paths that were missing
when it was given. If others are missing at the next pass, the pass stops and asks again.

With a way past the guard, half of a folder with at least 20 files is enough to stop a pass now, on either side.
Paths that were moved do not count: on disk they are known by name, size and time, on Drive by id. At nine in ten
every missing path still counts, moved or not. Losses over several passes in a day also stop at nine in ten as before,
since that count has the old paths of moved files in it.

**Test:** `half_a_large_folder_gone_is_refused`, `a_moved_folder_is_not_a_loss` and
`a_new_file_answers_for_no_more_than_one_lost_path` in `planner.rs`, and the sim
`half_a_folder_gone_waits_for_the_user_and_a_renamed_one_does_not`;
`one_survivor_of_a_large_folder_does_not_clear_the_wipe_guards`,
`a_small_folder_trips_the_wipe_guards_only_when_everything_is_gone` in
`crates/pdfs-sync/src/planner.rs`; `a_confirmation_holds_for_the_paths_it_was_given_for` and
`a_confirmation_for_another_count_or_side_is_refused` in `held.rs`; the sim
`a_large_deletion_waits_for_the_user_and_then_goes_through`.


---

### B269 — A restore that skipped every folder reports success

**Status:** Fixed (unverified)
**Found:** 2026-10-31, code audit after issue #46: the journal showed `restore complete
restored=0 skipped=1` several times, and the user saw nothing.
**Where:** the `RestoreSyncFolders` and `RestoreDeviceFolders` handler in
`crates/pdfs-fuse/src/control.rs`; `restore_sync_folders` in `crates/pdfs-fuse/src/profile.rs`

**Repro:** Restore a folder from another computer to a path that is already a sync root here,
for example a folder left over from an earlier attempt. `pdfs devices join` prints `restoring
folders`, and the app shows the same. Nothing downloads, and no error appears anywhere.

**Cause.** The daemon acks before it works, because a restore outlasts the socket timeout. The
result, `restored 0 folder(s); skipped: …`, is then logged as a successful activity, so the
reason is only in the activity text and the journal. When the database insert fails partway,
the `?` also skips the `Rewatch` for the folders already restored.

**Fix.** `restore_sync_folders` returns what it restored and what it skipped, with the reason
for each skip. The daemon logs a restore that skipped any folder as a failed activity, with the
reasons as its detail, and warns in the journal. A database error partway now sends the
`Rewatch` for the folders already restored before it returns. `pdfs devices join` points to
`pdfs activity` for the result.

The restore now answers when the folders are attached, which takes a few calls to Drive; the downloads
come after, from the sync engine. A folder left out makes the answer an error that names it and says why
(`RestoreOutcome::into_reply`), so the app and `pdfs devices join` show it at once.

Not done: an offer to replace the folder in the way. The answer names it, and it can be removed from sync.

**Test:** `sim::daemon::tests::a_restore_that_left_a_folder_out_says_so`. Before, the same request was
answered with "restoring folders".

---

### B268 — `pdfs diagnose` says "No problems found" while sync is stuck

**Status:** Fixed (unverified).
**Found:** 2026-10-31, issue #53: a folder that never synced, and `diagnose` found nothing.
**Where:** `diagnose` in `crates/pdfs-cli/src/main.rs`

**Repro:** Leave a synced folder in `error`, or have queued writes that keep failing, or pause
sync. `pdfs diagnose` reports every check `[ok]` and exits 0.

**Cause.** The `Status` reply is matched with `..`, which drops `failing_ops`, `failing_error`,
`parked_uploads`, `staged_oldest_secs` and `paused`. `diagnose` never asks for the synced
folders or for `Diagnostics`, so a folder in error and a stalled worker are not seen. A
control socket file with no daemon behind it is also reported `[ok]`; only the next line says
the daemon does not answer.

**Fix.** `diagnose` warns about writes that keep failing (with the last error), a write that
has waited a day or more to upload, a pause, and each synced folder in `error` or `conflict`
(`sync_health` and `folder_health` in `crates/pdfs-cli/src/main.rs`). A control socket file
that nothing listens on is a warning, not `[ok]`. Parked uploads are left out: a file still
wearing a download's temporary name is normal.

It also asks for `Diagnostics` and reports the sync engine (`engine_health`): a stopped engine
is a failure, and a pass with no progress for `SYNC_STALL_AFTER_SECS` (15 minutes, the
supervisor's limit, now shared from `pdfs-core`) or passes that panicked are warnings.

**Test:** `a_stopped_or_stuck_sync_engine_is_reported`, `a_stuck_queue_or_a_pause_is_reported` and `a_synced_folder_in_error_is_reported` in
`pdfs-cli`. On 2026-10-31 the new `diagnose` against a healthy 3.6.0 daemon still reported
"No problems found".

---

### B267 — A key failure at a start from a warm cache shows as offline for good

**Status:** Fixed (unverified)
**Found:** 2026-10-31, code audit after issue #40. B202 fixed the same path for a refused
session only.
**Where:** `fetch_or_recall_root` in `crates/pdfs-fuse/src/mount.rs`; `run_online_probe` in
`crates/pdfs-fuse/src/link.rs`

**Repro:** Sign in once so the cache holds the My Files root. Then start the daemon in a state
where the root cannot be decrypted, for example the address-key failure of B265. The mount
comes up "offline", the app says you are offline, and it stays so while the network is fine.

**Cause.** Any error from `get_my_files_folder` other than a revoked session becomes
`Start::Offline` when a cached root exists. The online probe then retries the same call and
logs its failures at debug level, so the journal at the default level says nothing.

**Fix.** `Start::after` makes a cache start "offline" only for an error `is_network_error`
accepts. Any other error the root lookup gets, at the start or from the online probe, is
kept on the link as `root_error` and sent in `Response::Status`. The probe logs each new one
at warn level, keeps trying, and clears it when the root opens. `pdfs status`, `pdfs diagnose`,
the tray and the Sync page show it instead of "offline".

**Verified:** `mount::tests::only_the_network_starts_a_mount_offline` fails without the fix and
passes with it. `link::tests::a_refused_root_is_reported_until_it_opens` and the tray's
`a_root_that_cannot_be_opened_needs_attention` cover the rest, 2026-12-15. Not driven against a
real key failure.

---

### B266 — Pin, unpin, search and node loads report a database error as "offline"

**Status:** Fixed, not verified live
**Found:** 2026-10-31, code audit after issue #38. B205 fixed the photo upload path only.
**Where:** `CoreError::from_api` in `crates/pdfs-core/src/error.rs`; its callers in
`crates/pdfs-fuse/src/lib.rs` (`pin`, `unpin`, the searches, `load node`)

**Repro:** Pin a folder while the cache database is locked or full. The app says "You're
offline" and drops the reason.

**Cause.** `from_api` classifies any error that is not a `ProtonError` as `Offline`, because
it was written for SDK calls, where that means a transport error. These callers pass it
`pdfs_core::Error` values from the cache and the database. A `ProtonError` wrapped in
`pdfs_core::Error::Proton` also misses the downcast, since the source chain is not walked.

**Fix.** `from_api` walks the source chain. The first `ProtonError` or `pdfs_core::Error` in it
decides the kind, the same way `From<Error>` does, and only an error with neither, a transport
error, reads as offline. That covers every caller at once, the database ones included.

**Test:** `a_database_error_handed_to_from_api_is_not_offline` in `pdfs-core`.

---

### B265 — Address keys whose token is for an inactive account key never open

**Status:** Fixed, not verified live
**Found:** 2026-10-31, code audit after issue #40: a Duo account whose mount failed on every
start with `fetch My Files root: cryptography error: failed to decrypt: missing key`, after three
`failed to decrypt address key token` warnings. The web app worked. B210's fix does not apply,
because the account has an active volume.
**Where:** `user_keys` and `decrypt_address` in `proton-sdk` (`crates/proton-sdk/src/account.rs`
in `proton-sdk-rs`)

**Repro:** Not reproduced. An account whose address-key tokens are encrypted to an account key
that is no longer active cannot open those address keys, and so cannot open the My Files share.

**Cause.** `user_keys` skips every inactive account key, even one the password opens, and the
address-key tokens are decrypted only with what it returns. `keycheck.rs` in this repository
already reports "token is for inactive account key", so the case is known. Separately,
`addresses()` fails as a whole through `?` when one address has no usable primary key, which
takes the working addresses down with it.

**Fix.** In `proton-sdk` 0.10.1 (narrrl/proton-sdk-rs#3). Tokens are tried with every account
key that opens, active ones first, and signing uses active keys only. An address that cannot be
opened is left out with a warning, and the others work; `addresses()` fails only when none
opens. When the left-out address is the default, `default_address` fails with the reason
rather than signing with another address. `key_report` walks the same chain, so `pdfs diagnose`
reports such a key as opening. Not verified against an account with an inactive key, since
none is at hand; issue #40's reporter can confirm.

**Test:** `an_address_key_whose_token_is_for_an_inactive_account_key_opens`,
`an_address_whose_keys_do_not_open_leaves_the_others_working` and
`an_account_whose_addresses_all_fail_to_open_is_an_error` in `proton-sdk`.

---

### B441 — The shutdown block of a killed daemon stays

**Status:** Fixed (unverified)
**Found:** 2026-12-27, 165 of them were left on a machine after acceptance runs that kill the daemon
**Where:** `take` in `crates/pdfs-fuse/src/inhibit.rs`

**Repro:** Copy large files into the mount, and `kill -9` the daemon while they upload. `systemd-inhibit --list` still shows
"Proton Drive … Sending 3 changes to Proton Drive", also once a new daemon has sent them all. It holds up every shutdown until
the user logs out.

**Cause.** While changes wait, the daemon runs `systemd-inhibit … sleep infinity` (B66), and ends it when the queue is empty. A
daemon that is killed, or crashes, does not end it.

**Fix.** The command is a `cat` that reads from a pipe of the daemon. The pipe closes when the daemon ends, in whatever way.

**Test:** `inhibit::tests::the_lock_ends_with_the_daemon`, which fails without the fix.

---

### B440 — A new file under a name an unanswered rename gave away lands as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-12-27, CI, `a_daemon_killed_as_drive_makes_a_change_loses_nothing` seed 6
**Where:** `Drain::drain_rename_in_place` in `crates/pdfs-vfs/src/drain/rename.rs`, `Db::has_pending_move_from` and
`Db::wake_ops_waiting_for` in `crates/pdfs-store/src/db/ops.rs`

**Repro:** Rename `d` to `b.txt` and lose Drive's answer. Move `b.txt` to `x/d`, and make a new `b.txt`. The new file lands as
`b (sync-conflict …).txt`.

**Cause.** On Drive the first file is named `b.txt` until its move lands, and the new one has to wait for that. The queue knew only
that the first file was moved away from `d`, the name it had before both renames. So it took the file that has the name for
another device's. A move to another folder is recorded before it is sent, and a rename within a folder was not.

**Fix.** A rename is recorded before it is sent as well. A name counts as held while the queued rename of a node was sent with it
and takes the node on from there, and what waits for it is woken when that lands.

**Test:** `sim::daemon::tests::a_new_file_waits_for_the_name_an_unanswered_rename_gave_away`, which fails without the fix, and
`db::tests::a_name_an_unanswered_rename_was_sent_with_is_held_until_the_next_one_lands`.

---

### B438 — systemd kills the client after its folder was unmounted from outside

**Status:** Fixed (verified 2026-12-27: as a systemd service on a test account, see below)
**Found:** 2026-12-27, reading `mount.rs`
**Where:** the end of `mount` in `crates/pdfs-fuse/src/mount.rs`

**Repro:** Run the client as its systemd service, and `fusermount3 -u ~/ProtonDrive`. The folder comes back after two seconds.
Fifteen seconds later systemd kills the client with SIGKILL and starts it again.

**Cause.** Every end of a mount told systemd `STOPPING=1`, also one that the client goes on from by mounting again: an unmount
from outside, or a newer sign-in found in the keyring. systemd holds a service to that. It refuses the next `READY=1`, and
kills the process when `TimeoutStopSec` is over. B264 fixed the same for a mount that fails to start.

**Fix.** Only a real stop says so.

**Test:** `sim::kill::tests::a_mount_ended_from_outside_is_no_stop_to_the_service_manager`, which fails without the fix.

**Verified:** 2026-12-27, as a service with the settings of `packaging/proton-drive.service` on a test account. Before, systemd
logged `State 'stop-sigterm' timed out. Killing.` 15 s after the unmount. Now the same process still runs 23 s after it.

---

### B264 — A mount that fails after starting its workers leaves them running

**Status:** Fixed, not verified live
**Found:** 2026-10-31, code audit after issue #40.
**Where:** `run_mount` in `crates/pdfs-fuse/src/mount.rs`

**Repro:** Make the mount fail after the workers start: a busy mountpoint, or a control socket
whose permissions cannot be set. The daemon retries every 5 s, and the drain, sync, sweep,
probe and index threads of the failed attempt keep running beside the next one.

**Cause.** The early returns after the workers are spawned (the `?` on the socket bind, the
permission check, a `spawn_session` error, and a `?` on a later thread spawn) skip
`stop_workers`. The threads hold a `Core`, and the `Core` holds the database. If that keeps
the `flock` held, every later attempt fails with "another daemon is using cache.db" instead
of the real error. That part is inferred from the code and not observed.

**Fix.** Every early return in `mount` after the first worker starts stops the workers
(`abandon_workers`, `keep_or_abandon` in `crates/pdfs-fuse/src/mount.rs`). Unlike a normal stop
it does not send `STOPPING=1`, because the daemon is about to retry and systemd would
otherwise wait for it to exit and then kill it. The control-thread failure path, which already
stopped its workers, no longer sends it either.

**Test:** none of its own; the simulations (`sim::daemon`, 55 passed) cover the normal start
and stop.

---

### B263 — A mount that can never succeed retries every 5 s and tells only the journal

**Status:** Fixed (unverified)
**Found:** 2026-10-31, issue #40: the app showed "Connecting… waiting for the Proton Drive
service" for days, `pdfs diagnose` only reported the control socket missing, and the reporter
uninstalled.
**Where:** the mount loop in `crates/pdfs-cli/src/main.rs`; `run_mount` in
`crates/pdfs-fuse/src/mount.rs`

**Repro:** Start the daemon with a session whose keys cannot open My Files (B265). The journal
shows `mount failed; retrying in 5s` forever. The app and the tray wait for the service, and
nothing says why.

**Cause.** Every mount error gets the same 5 s retry, whether it is a network error or one that
no retry fixes, such as a key or a 4xx answer. Each attempt builds a new client and sends about
four requests, so a broken account sends tens of thousands a day, which may also feed
Proton's sign-in blocks (#39). The control socket is bound only after the mount succeeds, and
the error is written nowhere a front end can read it.

**Fix.**
- The retry doubles from 5 s to a 2-minute ceiling (`mount_retry_delay` in
  `crates/pdfs-cli/src/main.rs`), about 720 attempts a day instead of 17,000. The ceiling stays
  at minutes because a cold start without a network fails the same way and has to mount soon
  after the network returns.
- Each failure is written to `mount-failure.json` in the state directory
  (`crates/pdfs-core/src/mountfail.rs`), with the error, since when it fails and the attempt
  count. A mount that comes up removes it, and so does a new daemon.
- The app shows "Can't open your Drive" with the error and a Retry button instead of
  "Connecting…". The tray says "Signed in as … — can't open your Drive". `pdfs diagnose` reports
  `[FAIL] mount: failing for …`. `systemctl --user status` shows the error as the unit's status.
- With no cached root, a locked keychain or a missing decryption key parks the daemon until Retry or a fresh login restarts the service (#40).
- Any other error the next attempt gets as well doubles to half an hour instead of two minutes
  (`lasting_retry_delay` in `crates/pdfs-daemon/src/lib.rs`): Proton refused with a code of its own
  that is not worth a retry, refused the session, or sent something that cannot be decrypted
  (`mountfail::is_lasting`). That is 48 attempts a day instead of 720. An answer without one of
  Proton's codes keeps the two minutes, since a proxy or the sign-in page of a public network gives
  those. A login or Retry starts the service again at once.

**Test:** `a_failing_mount_backs_off_to_a_ceiling` and
`a_mount_proton_refuses_is_tried_less_and_less_often` in `pdfs-daemon`;
`a_recorded_failure_reads_back_until_cleared` in `pdfs-core`. On 2026-10-31 a second
`pdfs daemon` beside the running one failed on the database lock three times in 18 s (at 0, 5
and 15 s) and recorded `attempts: 3` with the lock error.

---

### B262 — Watching a large synced folder holds up the sync engine, and a failed watch is never retried

**Status:** Fixed (unverified). A watch is still set up before the first pass, on purpose.
**Found:** 2026-10-31, code audit after issue #53.
**Where:** `rewatch` and `engine_loop` in `crates/pdfs-fuse/src/sync/engine.rs`

**Repro:** Add a synced folder with many subfolders, or one that holds a symlink to a large
tree, on a system near `fs.inotify.max_user_watches`. The new folder's first pass waits until
the recursive watch is set up. When the watch fails, the journal has one `sync: watch failed`
line, the folder is never watched, and later changes are found only by the two-minute poll.

**Cause.**
- `rewatch` runs on the engine thread before the reconcile, and notify's recursive watch walks
  the whole tree, at startup for every folder.
- notify follows symlinks by default, and the local walk does not.
- When `watch` fails partway, the watches added before the failure stay registered, but the
  folder is not recorded as watched. Their events match no folder and become `ReconcileAll`,
  and they use up watches the next folder needs.
- Errors the watcher reports later are dropped in its callback.

**Fix.**
- A failed watch is unwatched, which removes the watches it had added under the folder, and
  is tried again every 10 minutes. The warning names `fs.inotify.max_user_watches`.
- The watcher no longer follows symlinks.
- Errors the watcher reports are logged.
- A folder that cannot be watched gets an entry in the activity feed, once until its watch works
  again, and a warning in `pdfs diagnose` (`EngineHealth::note_unwatched`). So does every folder when
  the watcher itself cannot start, as at `fs.inotify.max_user_instances`. A folder that is gone, such as
  one on a disk that is not plugged in, is left out: its pass says that it is missing.
- The watch still runs before the folder's first pass. Watching first is what keeps a change made
  during the pass from being missed, so the order stays; the cost is one walk of a new folder's tree.

**Test:** `a_folder_that_cannot_be_watched_is_reported_once` and
`a_folder_that_is_gone_is_not_reported_as_unwatched` in `pdfs-sync` for the report. None for the watch
failure itself; it needs an inotify limit reached.

---

### B456 — Photos that stay in an album show up in the one opened next

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the albums page
**Where:** `remove_from_album` in `crates/pdfs-gui/src/app/pages/albums.rs`, `restore_photos` in `photos.rs`

**Repro:** Remove photos from an album, and open another one before Drive has answered. The other album counts one photo less
for each that was removed. If Drive refused some, they show up in it.

**Cause.** Photos leave the grid before Drive has answered, and those it refuses are put back. The answer was applied to
whatever the grid showed by then. Moving photos to the trash puts them back the same way.

**Fix.** Photos go back only into the listing they were taken out of. A grid that was listed again has them already if they
belong there. The count changes only for the album they were removed from.

**Test:** Looked at in the running app, against `demo_daemon` answering `RemoveFromAlbum` after eight seconds.

---

### B261 — A folder that has never synced reads "up to date"

**Status:** Fixed, not verified live
**Found:** 2026-10-31, issue #53: "In Computers I add the folder. It appears as synced."
**Where:** `sync_folder` in `crates/pdfs-core/src/db/migrations.rs`; `sync_state_label` in
`crates/pdfs-gui/src/app/pages/devices.rs`; the location rows in
`crates/pdfs-gui/src/app/pages/locations.rs`

**Repro:** Add a synced folder. Until its first pass starts, the app shows it as up to date.
The same happens after a switch from on-demand to mirror, after **Sync From Scratch…**, and for
every folder while sync is paused for the whole account.

**Cause.** The `state` column defaults to `idle`, and every state the label does not know reads
"up to date". `last_sync` is 0 for a folder that has never synced, but the rows do not look at
it, and a test pins the label for that case. The rows only show a folder's own pause, not the
account-wide one.

**Fix.** A mirror folder whose `last_sync` is 0 and whose state is `idle` reads "waiting for
first sync" on its row. The This computer row on the Computers page counts such folders, as in
"2 folders backed up · 1 waiting for its first sync". An on-demand folder has no first sync,
so it is left out. The account-wide pause stays where it already is, the pause card at the top
of the page; repeating it on every row would only add noise.

**Test:** `a_folder_reads_up_to_date_only_after_its_first_sync` and
`a_folder_before_its_first_sync_is_not_counted_as_backed_up` in `pdfs-gui`; the pinned test now
expects the new label.

---

### B260 — The poll pushes a new folder's first sync behind every other folder

**Status:** Fixed, not verified live
**Found:** 2026-10-31, code audit after issue #53.
**Where:** `engine_loop` in `crates/pdfs-fuse/src/sync/engine.rs`

**Repro:** Sync a few large mirror folders whose passes take longer than two minutes, then add
another folder. Its first pass waits until every other folder has been walked again, each
time.

**Cause.** The poll sends `ReconcileAll` every two minutes whether or not a pass is still
running. When a burst holds both a `ReconcileAll` and a folder's `Reconcile(id)`, the loop runs
only `reconcile_all`, which goes in id order. A new folder has the highest id, so it always
goes last.

**Fix.** `run_burst` runs the folders a burst names by id first, lowest id first, and then
every other folder when the burst also holds a `ReconcileAll`. A named folder is read again
before its pass. A pause that lands between passes now stops the rest of the burst.

**Test:** `named_folders_run_before_the_rest_of_a_burst` in `pdfs-fuse`.

---

### B259 — The sync engine can die or hang, and nothing shows it until a restart

**Status:** Fixed. The reporter of #53 wrote on 2026-11-29 that syncing works with 4.0.0. A hung pass is reported, not ended, on purpose.
**Found:** 2026-10-31, issue #53: a newly added folder did not sync until the reporter restarted
the app. All FUSE workers were idle, nothing was queued, and the warning-level journal was
empty (B258).
**Where:** `spawn` and `engine_loop` in `crates/pdfs-fuse/src/sync/engine.rs`;
`reconcile_pass` in `crates/pdfs-fuse/src/sync.rs`; `crates/pdfs-fuse/src/diagnostics.rs`

**Repro:** Not reproduced. Make one pass panic, or block in a call that does not return. Every
later add, `pdfs sync now`, file event and poll is dropped without a word. The folder that was
syncing stays `syncing` with its last progress. A restart runs a pass over every folder, which
is why it helps.

**Cause.**
- The engine is one thread, and nothing catches a panic in a pass. When it unwinds, the
  receiver is gone and every `let _ = sync_tx.send(..)` fails silently. The poll thread stops
  at its first failed send.
- The thread's `JoinHandle` is checked only at shutdown.
- A pass has no overall deadline. Each request is bounded, but a pass is not; B165 dealt with
  the stop only.
- Nothing logs a pass starting, or ending without changes. `Diagnostics` covers the FUSE
  workers and the request queue, not this thread, so "workers idle, nothing queued" says
  nothing about sync.
- A database error when the engine reads a folder drops that folder's request without a log.

**Fix.**
- Each pass runs under `catch_unwind` (`EngineHealth::contain` in
  `crates/pdfs-fuse/src/sync/engine.rs`). A panic ends that pass only: its progress is cleared,
  the folder is set to `error`, the activity feed says so, and the next poll tries again.
- `Diagnostics` carries the engine's state: running or not, the folder of the running pass, how
  long it has run and how long since it last reported progress, and how many passes panicked.
  `pdfs diagnostics` prints it as `sync engine: …`.
- The supervisor warns when the engine thread has ended, and when a pass has reported no
  progress for 15 minutes.
- A first pass logs its start and end at info, as does any pass that changed something or
  took 30 s or more. A request for a folder the database cannot read is logged.
- A panic outside a pass starts the engine again on the same channel (`keep_running`), after 5 s
  and then twice as long each time, up to 10 minutes. Nothing sent to it meanwhile is lost, and the
  folders are watched and walked in full again.
- The trigger in #53 was most likely size. A pass over a very large mirror folder took so long that the others
  waited behind it, and a restart threw its work away (B294). Since 4.0.0 the listing of
  Drive picks up where it stopped, and most passes list only what changed.
- Not done, on purpose: a deadline for a pass. Each request in a pass is bounded, and a pass over a large folder
  can rightly take hours.

**Test:** `a_panicking_pass_is_contained_and_counted`, `the_running_pass_is_reported`,
`the_engine_reads_as_stopped_once_its_thread_ends`, `an_engine_that_panics_outside_a_pass_runs_again` and
`a_message_sent_as_the_engine_panics_reaches_the_next_run` in `pdfs-sync`;
`a_stopped_sync_engine_is_a_stall` and `only_a_quiet_sync_pass_is_a_stall` in the supervisor.

---

### B258 — `journalctl -p warning` shows nothing, whatever the daemon logged

**Status:** Fixed, checked on 2026-11-01 on a live account: after an acceptance run,
`journalctl --user -u proton-drive.service -p warning` listed all 76 `WARN` lines the run logged
**Found:** 2026-10-31, issue #53: the reporter ran `journalctl --user -u proton-drive.service -b
-p warning`, as `docs/TROUBLESHOOTING.md` tells them to, and got `-- No entries --`.
**Where:** `main` in `crates/pdfs-cli/src/main.rs`; `packaging/proton-drive.service`

**Repro:** Make the daemon log a warning, then run the command above. It prints no entries.
Without `-p` the warning is there.

**Cause.** The daemon logs with plain `tracing_subscriber::fmt()` to standard output. journald
stores every line of a service's output at the unit's default priority, info, unless the line
starts with a `<N>` prefix. So every `WARN` and `ERROR` line is stored as info, and the
troubleshooting guide's filter hides all of them.

**Fix.** When standard output is the journal stream (`JOURNAL_STREAM` names the same
device and inode as fd 1), each line starts with the `<N>` prefix for its level, and ANSI colours
are off. A terminal that merely inherited `JOURNAL_STREAM` keeps the plain format
(`crates/pdfs-cli/src/journal.rs`).

**Test:** `each_line_opens_with_the_priority_of_its_level` and
`journal_stream_must_name_the_same_file` in `pdfs-cli`. On 2026-10-31, `pdfs diagnose` run with
`RUST_LOG=debug` under `systemd-run --user -p StandardOutput=journal` stored its debug lines at
`PRIORITY=7` and its report at 6.

---

### B257 — Deleting a new file while it is open can drop the bytes its handle reads

**Status:** Fixed, not verified live
**Found:** 2026-10-27, the simulation
`a_file_deleted_offline_while_open_still_reads_and_takes_writes` failing once on CI with a cache
tag left behind, then on every run with a 50 ms pause added to `ContentCache::store_file`.
**Where:** `retire_create` in `crates/pdfs-fuse/src/drain.rs`; `queue_trash` and
`remove_replaced` in `crates/pdfs-fuse/src/lib.rs`; `trash_child` in
`crates/pdfs-fuse/src/filesystem.rs`; `ContentCache::reconcile` in `crates/pdfs-core/src/cache.rs`

**Repro:** Create a file in the mount, wait until `pdfs status` shows nothing queued, open it,
and delete it while the link is down. If the create was still landing, a partial write or a read
through the open handle fails with "Input/output error", and the cache can keep a tag with no
bytes until the next start.

**Cause.** A create that carries the file's bytes retires its op, then reads the node back,
caches the bytes and only then gives the tree the real uid. Nothing counted that window, so the
queue read empty while it ran, which B119 promises means the file reads without the network. A
delete in that window found the placeholder uid in the tree, and trashed the node by its real
uid. `queue_trash` asked the tree whether that uid was open, found no entry for it, and dropped
the cached bytes the open handle reads, which B186 had kept. When the cache store was running at
the same moment, its tag was written after the eviction, and nothing removed it.

**Fix.** The create's landing is counted like an upload's, from the op's retirement until the
tree has the real uid. The delete and the replace pass whether they found the file open, so
`queue_trash` no longer depends on the tree having the new uid. Opening the cache removes a tag
whose bytes are gone, which also covers a crash between an eviction's two removals.

**Test:** The simulation `a_new_file_deleted_while_open_as_its_create_lands_still_reads` holds a
create's landing and fails without the count. The simulation above passes again with the 50 ms
pause, since it now waits for `Daemon::drained`, which counts the landing. Unit test
`a_tag_without_its_blob_is_swept_at_open` in `crates/pdfs-core/src/cache.rs`. No test hits the
delete inside the cache store itself: the window is too short to hold from the simulation.

---

### B256 — `pdfs copy` right after a save copies the old version

**Status:** Fixed, checked on 2026-10-27 by the acceptance case "regression B256" on a live
account
**Found:** 2026-10-26, the simulation `a_pdfs_copy_copies_on_drive_and_waits_for_unsynced_changes`
failing on most runs. The feature was not released yet.
**Where:** `release` in `crates/pdfs-fuse/src/filesystem.rs`; `copy_to` in
`crates/pdfs-fuse/src/lib.rs`; `has_pending_work_under` in `crates/pdfs-fuse/src/relocate.rs`

**Repro:** Save a file in the mount and copy it, or its folder, with `pdfs copy` straight away.
The copy goes ahead and Drive copies the version before the save.

**Cause.** `close(2)` returns before the kernel sends `release`. `release` takes the write handle
out of the open writes and then queues the revision, which takes a few milliseconds. A copy
checked in between found the edit in neither place. A folder copy looked only at the queue, so
it also missed a file still open with unsaved writes.

**Fix.** `release` keeps the inode in `State::releasing` until the revision is queued. A copy
refuses a file or folder with unsaved writes, or a release still queueing, at it or below it.
A move checks the same set.

**Test:** The simulation above passed 6 of 6 runs after the fix.

---

### B255 — A synced folder whose files are all gone here is stuck for good

**Status:** Fixed, checked on 2026-10-27 by the acceptance case "regression B255" on a live
account
**Found:** 2026-10-26, issue #46: a folder restored from another computer never downloaded.
**Where:** `push_pass` in `crates/pdfs-fuse/src/sync.rs`; `reset_sync_folder` in
`crates/pdfs-fuse/src/devices.rs`

**Repro:** Sync a folder in mirror mode, then delete all of its files on this computer while
the folder is paused. Resume it. Every pass stops with `every one of the N synced paths is
missing locally`, the folder stays in error, and a switch to online only waits for good.

**Cause.** The wipe guard is right to stop a pass that would trash the whole folder on Drive.
But nothing got the folder out of that state. A switch to on-demand waits for a pass that ends
`idle`, and its push pass hit the same guard. The baseline that made the empty folder read as
"delete everything" could only be cleared by removing the folder from sync. How the reporter's
folder lost its files is not known yet.

**Fix.** The push pass for a switch to on-demand forgets the baseline rows of a local copy that
is gone in full, instead of trashing them on Drive, so the switch goes ahead and the mount shows
what Drive has. A switch asked for before any pass saw the folder empty found it still `idle`,
and the check for what only this computer has refused it at once: every path read as "deleted
here but not on Proton Drive yet". The account run found that. Such a switch now waits for the
same push pass (`mirror_tree_gone` in `crates/pdfs-fuse/src/sync.rs`, checked in
`apply_sync_folder_mode`). **Sync From Scratch…** in the app and `pdfs sync reset ID` clear a mirror
folder's baseline, so the next pass compares both sides as on the first sync: one-sided files
are copied across, files that differ keep both versions, and nothing is deleted. Restore now
logs why it skipped a folder.

**Test:** The simulations `a_folder_whose_local_copy_is_gone_still_goes_on_demand` (which
failed in exactly the reported state before the fix),
`a_folder_emptied_before_any_pass_still_goes_on_demand` (which failed with the account run's
error) and `a_folder_whose_local_copy_is_gone_downloads_again_after_a_reset`; the acceptance case
"an emptied mirror folder switches to on-demand".

---

### B254 — An edit in the same second as a new upload never arrives

**Status:** Fixed, not verified live
**Found:** 2026-10-16, the B250 simulation failing about one run in five on CI.
**Where:** `unchanged_remote_size` in `crates/pdfs-fuse/src/sync/planner.rs`; the
`FilePlan::Unchanged` arm of `do_reconcile` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** A mirror pass uploads a new file, and Drive does not list it yet when the pass
reads it back. Another computer saves a new revision with the same modification time, to the
second. The mirror keeps the old content, and no pass ever downloads the new one.

**Cause.** The read-back found no node, so the baseline row got the local modification time
and size but no revision id. The next walk reused the recorded size whenever the modification
time matched and the revision id had not moved. A row without an id never counts as moved, so
the walk never read the new size, and the file looked unchanged.

**Fix.** A row without a revision id reuses its size only while Drive gives no id either.
Otherwise the walk reads the size for real. If the file is still unchanged, the pass writes
Drive's revision id into the row, so the cost is one extra read per row. Rows from before
schema 44 have no id either, so the first pass after upgrading reads every file's size once.

**Test:** `a_row_without_a_revision_makes_the_walk_read_the_size_again` in `pdfs-fuse`. The
simulation `a_revision_made_during_a_mirror_download_still_arrives` failed 3 of about 15 runs
before the fix and passed 25 of 25 after it.

---

### B457 — Show Older works once on a busy day, and no filter shows copies

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the Sync page
**Where:** `more_row`, `fetch_activity` and `ActivityFilter` in `crates/pdfs-gui/src/app/pages/activity.rs`

**Repro:** With more than 400 entries in the history of one day, press **Show Older** twice. The button stays grey after the
first time. A copied file is in the history, but not under Changes.

**Cause.** The button was turned off by hand and came back only when its row was built again. The list rebuilds rows that
differ, and this one was the same while the oldest day shown was the same. It also stayed off when the daemon did not answer.
Copies were left out of the filter.

**Fix.** The row knows whether older entries were asked for, so it changes when they are, when they come and when they do
not. Copies are under Changes.

**Test:** `activity::tests::show_older_can_be_pressed_again_once_answered`, `show_older_pressed_during_a_refresh_is_not_lost`
and `every_action_is_in_a_filter_of_its_own`. In the running app, against `demo_daemon` with 700 entries, the button reached
the last one.

---

### B253 — The app shows the sign-in page when the keyring is locked

**Status:** Fixed, not verified live
**Found:** 2026-10-16, user report: "the login each time you reboot or logout and back in".
**Where:** `build_window` in `crates/pdfs-gui/src/app/main.rs`; `wire_login` in
`crates/pdfs-gui/src/app/pages/login.rs`

**Repro:** Sign in, then start `pdfs-app` while the Secret Service is locked, not yet running,
or unreachable. The app shows the sign-in form as if nobody were signed in. The saved session
is still in the keyring, and the daemon waits for it.

**Cause.** The app read the session with `auth::load().ok()`, which turns every keyring error
into "signed out". Only `NotLoggedIn` means that. The tray already told the two apart.

**Fix.** `read_session` keeps `NotLoggedIn` apart from keyring errors. On an error the login
page shows a banner saying the keyring could not be read, with a Retry button. The app reads
the keyring again after 2, 5, 10 and 30 seconds and on Retry, and opens on Files once it
answers, without asking for a sign-in. A sign-in whose session cannot be read back gets the
same banner.

**Test:** None automated; the GTK window has no test harness. Checked by hand with
`DBUS_SESSION_BUS_ADDRESS` pointing nowhere: the banner shows over the form.

---

### B252 — Computers sharing a device overwrite each other's profile

**Status:** Fixed, not verified live
**Found:** 2026-10-16, design review for syncing several computers into one device.
**Where:** `save_profile` and `load_profiles` in `crates/pdfs-fuse/src/profile.rs`

**Repro:** Adopt one device on two computers and sync a different folder on each. The
device's `profile.json` lists only the folders of whichever computer saved last.

**Cause.** The profile was one file per device, written as a new revision by every computer
that synced into it, each with only its own folders.

**Fix.** Each machine writes `profile-<machine id>.json`. The id is random, made on first use
and kept in `machine-id` next to `config.json`, so nothing that identifies the host goes to
Drive. Restore reads every profile in the folder, including the shared `profile.json` of older
clients. A folder's proposal comes from this computer's own profile, otherwise from the newest
one that has the folder. The legacy file is left alone.

**Test:** `the_saved_folder_comes_from_this_computer_then_the_newest_profile` and
`a_profile_name_is_the_legacy_one_or_one_per_machine` in `pdfs-core`;
`each_machine_saves_its_own_profile` in `pdfs-fuse`.

---

### B251 — Two computers can make the same conflict copy name

**Status:** Fixed, not verified live
**Found:** 2026-10-16, design review for syncing several computers into one device.
**Where:** `conflict_path_with_suffix` in `crates/pdfs-fuse/src/sync/planner.rs`, `conflict_name`
in `crates/pdfs-fuse/src/lib.rs`

**Repro:** Two computers sync one folder and each keeps a conflict copy of the same file in the
same second. Both name it `notes (sync-conflict 1700000000).txt`, so the second upload meets
the first on Drive, and neither copy says which computer it came from.

**Cause.** The name held only the time. The `-<n>` suffix is made unique on the local disk, not
on Drive.

**Fix.** Conflict copies carry the hostname, cut down to one token of letters, digits, `-`, `_`
and `.`: `notes (sync-conflict laptop 1700000000).txt`. `conflict_base_name` reads both forms,
so the sweep and **Resolve** still find copies made before.

**Test:** `a_hostname_becomes_one_safe_token`, `conflict_name_keeps_the_extension`,
`conflict_path_keeps_extension_and_directory` and `parses_conflict_names_and_leaves_others_alone`.

---

### B458 — The Sync page does not show the queued changes when it opens

**Status:** Fixed (unverified)
**Found:** 2026-12-30, looking at the Sync page in the running app
**Where:** `load_sync_view` and `paint_sync_card` in `crates/pdfs-gui/src/app/pages/locations.rs`, `run_event_sampler` in `crates/pdfs-fuse/src/events.rs`

**Repro:** Let a change get stuck in the queue, start the app and open Sync. "Waiting to Upload" is not there, so the change
can be neither retried nor discarded.

**Cause.** The list was read only when the daemon said that the queue had changed, never when the page opened or on F5. The
daemon compared only the counts, so it said nothing when one change took the place of another or was tried again. Pausing did
not read the list either, and the rows still said "up next".

**Fix.** The page reads the list when it opens, on F5 and when sync is paused or resumed. The daemon also compares which
changes are queued and how often they were tried.

**Test:** `db::tests::the_queue_reads_different_when_only_its_changes_are`. Looked at in the running app, against
`demo_daemon` with one queued change.

---

### B250 — A revision made during a mirror download never arrives

**Status:** Fixed, not verified live
**Found:** 2026-10-16, design review for syncing several computers into one device.
**Where:** `download_file` and `record_file_baseline` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** Another computer saves a file in a mirrored folder while this computer downloads the
previous version. This computer keeps the previous version, and later passes do not fetch the
newer one.

**Cause.** After a download the baseline read the node again and recorded what Drive held then.
A revision committed while the download ran was recorded as synced, although the disk held the
older one.

**Fix.** The baseline records the revision the pass planned to download. If the download already
fetched the newer one, the next pass fetches it once more, which costs a transfer and loses
nothing. After an upload the read-back is still used, but only when Drive's digest is the one
just sent; otherwise the baseline is left as it was and the next pass keeps a conflict copy.

**Test:** `a_revision_made_during_a_mirror_download_still_arrives` (simulation, FUSE). It fails
with the old read-back.

---

### B249 — A mirror edit replaces a revision another computer made since

**Status:** Fixed, not verified live
**Found:** 2026-10-16, design review for syncing several computers into one device.
**Where:** `upload_revision` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** Edit a file in a mirrored folder while another computer saves its own edit of the
same file, after this computer's pass looked at Drive and before it uploads. This computer's
revision becomes the current one. The other edit survives only in the version history, and no
conflict copy is made.

**Cause.** The upload made a new revision of whatever Drive held at that moment, from a plan
that could be minutes old. Nothing compared Drive with the baseline before uploading. Change
detection used only the link's modification time and the size.

**Fix.** The baseline records the revision id it was synced at (schema 44). The upload reads
the node first and leaves a file whose revision moved for the next pass, which keeps the local
edit as a conflict copy. A new revision id counts as a remote change even at the same
modification time and size. A revision committed between the check and the upload's own draft
is not caught, because the SDK reads the current revision itself; the read-back after the upload
catches one committed after it.

**Test:** `a_mirror_edit_does_not_replace_a_revision_another_computer_made_since` (simulation,
FUSE), `a_new_remote_revision_is_a_change_even_at_the_same_mtime_and_size` and
`migration_v44_adds_the_synced_revision_without_disturbing_a_v43_baseline`.

---

### B248 — A joining mirror takes a same-size file for the same file

**Status:** Fixed, not verified live
**Found:** 2026-10-16, design review for syncing several computers into one device.
**Where:** `plan_file` in `crates/pdfs-fuse/src/sync/planner.rs`

**Repro:** Sync a local folder into a folder on Drive that already holds a file of the same name
and size but different content, for example on a second computer joining a folder. The first
pass records both as in step, and the two computers go on holding different files.

**Cause.** The first sync of a path present on both sides adopted the baseline whenever the sizes
matched, to avoid a conflict copy of every pre-existing file.

**Fix.** The adoption needs Drive's content digest, and the local file is hashed first. A match
is adopted; a different file, or one without a digest on Drive, is kept as a conflict copy.

**Test:** `a_joining_mirror_keeps_a_same_size_different_file_as_a_conflict` (simulation, FUSE)
and `first_sync_without_a_remote_digest_is_a_conflict`.

---

### B247 — Tray status lines are not translated

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, tray strings).
**Where:** `sync_line` in `crates/pdfs-gui/src/main.rs`

**Repro:** Run the tray in German or French while one file uploads. The tray's status line reads
`↑ report.pdf (45%)`, with the percent sign as English writes it.

**Cause.** Three status lines of the tray were built with `format!`, outside gettext, so no
language could adapt them.

**Fix.** They go through `gettext_f` and are translated in every catalog. German and French put
a space before the percent sign, as they already do for the storage quota.

**Test:** `msgfmt --check --statistics` on every catalog reports only translated messages.

---

### B246 — Signing in with a locked keyring freezes the app window

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.5.4).
**Where:** `sign_in` in `crates/pdfs-gui/src/app/pages/login.rs`

**Repro:** Sign in from the app while the system keyring is locked. The keyring asks for its
password, and the app window stops redrawing until that prompt is answered.

**Cause.** After a successful sign-in the app read the stored session back from the keyring on
the GTK main thread. A locked keyring answers that read only once it is unlocked.

**Fix.** The read runs in `gio::spawn_blocking`. The read at startup was left as it is: it runs
before any window exists, and the launch actions (`--page`, `--confirm-stop`) need the window
built in the same turn.

**Test:** none automated; the GUI tests run without a display.

---

### B245 — Any child of the daemon can answer the watchdog for it

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, systemd unit).
**Where:** `packaging/proton-drive.service`

**Repro:** A child of the daemon, such as `ffmpeg` making a video thumbnail, inherits
`NOTIFY_SOCKET` and can send `WATCHDOG=1` while the daemon itself is wedged.

**Cause.** The unit set `NotifyAccess=all`, which accepts notifications from every process of the
unit. The watchdog exists to restart a daemon that stopped answering, and any child could keep it
from doing that.

**Fix.** `NotifyAccess=main`: only the daemon's own process is heard. The rest of the hardening
the audit listed was left out on purpose. In a user unit every seccomp-based option implies
`NoNewPrivileges`, which stops the setuid `fusermount3` from mounting.

**Test:** none automated; `systemd-analyze verify --user` accepts the unit.

---

### B459 — Start on login shows as on when the system refused it

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the settings
**Where:** `wire_settings` in `crates/pdfs-gui/src/app/pages/status.rs`

**Repro:** Turn on **Start on login** where systemd refuses it, for example with the unit masked. The switch stays on, and
Proton Drive does not start at the next login.

**Cause.** The answer from the service manager was thrown away.

**Fix.** The switch waits for the answer. If it is a no, the switch goes back and the app says that it could not be changed.

**Test:** Looked at in the running app, with a `systemctl` that fails and one that does not.

---

### B244 — Photos without a sidecar or a dated name are filed under the upload day

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.4.3).
**Where:** `crates/pdfs-core/src/exiftime.rs`; the `UploadPhoto` request in
`crates/pdfs-fuse/src/control.rs`; `Core::import_takeout` in `crates/pdfs-fuse/src/takeout.rs`;
the upload in `crates/pdfs-gui/src/app/pages/photos.rs`

**Repro:**
- Import a Takeout export in which a photo has no sidecar and no date in its name, such as
  `DSC01234.JPG`. It lands in the timeline under the day of the import.
- Copy a photo from a camera card with a tool that does not keep modification times, and upload
  it from the app's gallery. It lands under the day of the copy.

**Cause.** Nothing read a photo's own EXIF for its capture time. A Takeout photo fell back to its
sidecar, then to a date in its name, then to nothing, which Drive files as "now". The app sent
the file's modification time.

**Fix.** `exiftime::capture_time` reads `DateTimeOriginal`, then `DateTimeDigitized`, each moved
by its `OffsetTime…` tag when present and read as UTC otherwise, like a date in a file name. A
Takeout photo with no other date uses it when the photo was copied out of the archive for its
thumbnail (B236). The app no longer sends a time; the daemon dates the upload by EXIF, then by
the modification time.

**Test:** `exiftime::tests` (four cases, among them
`a_photo_is_dated_by_its_original_time_and_offset`).

---

### B243 — A hung mount freezes the app when a file is opened

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.5.3, and the unreaped child processes
in section 3).
**Where:** `present_within` in `crates/pdfs-gui/src/activation.rs`; `download_and_open` and
`open_entry_with` in `crates/pdfs-gui/src/app/pages/browser.rs`; `open_path` in
`crates/pdfs-gui/src/app/main.rs`; `reap` in `crates/pdfs-core/src/opener.rs`

**Repro:** Let the mount hang (a stalled link with a request stuck in the kernel), then
double-click a file in the app's browser, or open the Proton Drive location. Separately, open a
few files from the app and look for `<defunct>` children of `pdfs-app` in `ps`.

**Cause.** Opening a file asked the mount whether it had the file with a `stat` on the GTK main
thread, and opening a location asked whether it was a folder the same way. A hung mount never
answers, so the whole app hung with it. The search launcher already asked on a worker with a
2 s limit. Separately, nothing waited for the applications the app, the tray and the player
button started, so each one stayed a zombie until the app quit.

**Fix.** The browser's Open and Open With ask through `present_within`, which the launcher now
shares: a thread of its own, given up on after 2 s, with the daemon as the fallback. Opening a
location runs on a thread. Every child the GUI starts is waited for on a thread of its own.

**Test:** `opener::tests::a_reaped_child_does_not_stay_a_zombie`; the mount checks have no
automated test, as the GUI tests run without a display.

---

### B242 — Opening a large photo freezes the app

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.5.1).
**Where:** `load_photo` and `show_info` in `crates/pdfs-gui/src/app/pages/photo_viewer.rs`

**Repro:** Open a 50-megapixel photo in the viewer and press → repeatedly while each one loads.

**Cause.** When the full-size file arrived, the viewer decoded it with
`Texture::from_filename`, read its EXIF and stat'ed it on the GTK main thread. For a large photo
that took a good part of a second each time, and the whole app froze for it: no redraw, no
input, no other page.

**Fix.** The decode, the EXIF read and the stat run on a worker (`gio::spawn_blocking`). The
result is used only if the viewer still shows that photo; a reply for one the user has left is
dropped.

**Test:** none automated; the GUI tests run without a display.

---

### B241 — Every closed photo viewer stays in memory with its photo

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.5.2).
**Where:** `open_photo_viewer` in `crates/pdfs-gui/src/app/pages/photo_viewer.rs`;
`repaint_share_people` and `repaint_share_link` in
`crates/pdfs-gui/src/app/widgets/share_dialog.rs`

**Repro:** Open and close the photo viewer twenty times on large photos, and watch the app's
memory. Or open and close the Share dialog of a shared folder many times.

**Cause.** Every handler of the viewer held a strong `Rc<Viewer>`, and the viewer holds the
widgets those handlers belong to. Several handlers also held the window, which owns them. Each
pair was a reference cycle, so a closed viewer was never freed: not its window, and not the
full-size photo its picture showed. The Share dialog had the same cycle between its state and
the handlers of the rows inside the groups that state holds.

**Fix.** The handlers hold weak handles to the viewer and its window. The one strong handle sits
in the window's close handler, which drops it on close and clears the picture. The Share
dialog's row handlers hold the state weakly too.

**Test:** none automated; the GUI tests run without a display. Checked by reading every handler
`open_photo_viewer` and the share rows connect.

---

### B240 — pdfs mount can be core-dumped with the keys in memory

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, core dumps and the
file-manager script).
**Where:** `main` in `crates/pdfs-cli/src/main.rs`; `script_body` in
`crates/pdfs-core/src/shell.rs`

**Repro:**
- Run `pdfs mount` and send it `SIGSEGV`, with core dumps enabled. The dump holds the key
  passphrases.
- In the mount, name a file `--json` and choose **Scripts → Keep offline** on it in Nautilus.

**Cause.** Only `pdfs daemon` marked itself non-dumpable. `pdfs mount`, `login`, `unlock` and
`logout` hold the password, the key passphrases or the session tokens too, and could be
core-dumped or ptraced by another process of the same user. Separately, the file-manager script
ran `pdfs pin "$path"`, so a file named like an option was read as one.

**Fix.** Those five commands mark themselves non-dumpable at start. The script passes each path
after `--`. A name with a newline still arrives split from Nautilus, whose list is
newline-separated; `pdfs` then fails on both halves and changes nothing.

The app's own login was left as it is: a non-dumpable GUI process hides its `/proc` entries from
the desktop portal, which identifies the caller through them. B433 covers it in another way.

**Test:** `tests::a_path_after_a_double_dash_is_a_path_even_when_it_looks_like_a_flag` in
`crates/pdfs-cli/src/main.rs`; `shell::tests::the_script_ends_options_before_each_path`.

---

### B239 — --wait reports success for imports and re-dates that failed

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, CLI).
**Where:** `finished_run`, `cmd_import_google_photos` and `cmd_redate_photos` in
`crates/pdfs-cli/src/main.rs`; the run threads in `crates/pdfs-fuse/src/takeout.rs` and
`redate.rs`; `ImportSummary::error` and `RedateSummary::error` in `crates/pdfs-core/src/control.rs`;
`refresh_takeout` in `crates/pdfs-gui/src/app/pages/takeout.rs`

**Repro:** `pdfs import-google-photos --wait notes.txt; echo $?`, or an import where some photos
fail to upload, or one cancelled from the app.

**Cause.** `--wait` exited 0 however the run ended. A run that failed as a whole (an archive that
is not a zip) left no summary at all, so the CLI printed "No import has run yet" and the app
announced "Import finished". A run with failed photos, or a cancelled one, also exited 0. A
script could not tell any of these from a clean run.

**Fix.** A run that fails as a whole now leaves a summary with the reason. `--wait` exits 1 when
the run failed, was cancelled, left photos failed, or ended without a result, and says which.
The app shows the reason instead of "Import finished".

**Test:** `tests::a_waited_for_run_that_did_not_fully_succeed_exits_with_an_error` in
`crates/pdfs-cli/src/main.rs`.

---

### B460 — "Shared by me" says nothing is shared when it could not be read

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the page
**Where:** `wire_shared_by_me` in `crates/pdfs-gui/src/app/pages/shared_by_me.rs`

**Repro:** Open "Shared by me" while Drive cannot be reached, or while it still loads, and choose another filter. The page
says "Nothing shared yet".

**Cause.** Choosing a filter paints the last list again. Before the first answer, and after a refusal, there is none, or one
that is no longer shown.

**Fix.** A filter paints the list only when the list is what the page shows. The filter counts for the next answer.

**Test:** Looked at in the running app, against `demo_daemon` answering the request with an error.

---

### B238 — Draining a large offline batch is quadratic in its size

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.2.5).
**Where:** `MIGRATION_V43` in `crates/pdfs-core/src/db/migrations.rs`; the queries in
`has_pending_trash_named`, `has_withdrawn_create`, `has_pending_move_from` and
`wake_ops_waiting_for_tx` in `crates/pdfs-core/src/db/ops.rs`

**Repro:** Offline, copy a folder of 20,000 small files into the mount, then go online and watch
the queue drain.

**Cause.** Before each create, rename and trash, the drain asks whether a queued trash or rename
holds the name it wants, and a name that is let go wakes the ops waiting for it. Nothing indexed
the queue by name, so each of those questions read the whole queue. Draining a large offline
batch therefore took time quadratic in its size, under the database's write lock for the wake.

**Fix.** Schema 43 adds an index on `pending_op(kind, name)`. The kind leads, so the lookup of
every queued rename uses it too. The `json_extract` on a rename's original name still reads the
renames, which are few.

**Test:** `db::tests::queue_name_checks_use_an_index`, which checks the query plans.

---

### B237 — Every reconnect resends refused uploads, all in the same second

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.3.3).
**Where:** `drain_backoff` in `crates/pdfs-fuse/src/drain.rs`; the reconnect in
`crates/pdfs-fuse/src/link.rs`; `Db::retry_unrefused_ops_now` in
`crates/pdfs-core/src/db/ops.rs`

**Repro:** Fill the Drive quota and queue a few hundred files, then let the link drop and come
back a few times.

**Cause.** Three things together:
- Every reconnect made every failed op due at once, the ones Drive refused for quota or access
  included. Each reconnect then sent the whole refused queue again.
- All ops that failed together were retried together: the backoff had no spread.
- The doubling stopped at 2^6, so the wait never grew past 128 s, and the 300 s maximum was never
  reached.

**Fix.** A reconnect makes due only the ops without a recorded refusal. "Retry all" still moves
every op. The backoff doubles up to the 300 s maximum, plus up to a fifth more, which differs
from op to op.

**Test:** `db::tests::a_reconnect_leaves_refused_ops_to_their_backoff`;
`drain::tests::a_failing_op_backs_off_to_the_maximum_with_a_spread`.

---

### B236 — Imported, re-dated and app-uploaded photos have no thumbnail

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.4.2).
**Where:** `Core::import_takeout` and `stage_takeout_entry` in `crates/pdfs-fuse/src/takeout.rs`;
`Core::redate_one` in `redate.rs`; the `UploadPhoto` request in `control.rs`;
`can_make_thumbnail` in `photos.rs`

**Repro:** Import a Google Takeout export, re-date a photo, or upload a photo from the app's
gallery. Look at the new photos in Proton's web or phone app.

**Cause.** All three paths uploaded with an empty thumbnail list. The drain and the mirror sync
make thumbnails for what they upload, but these three did not, so the photos showed as blank
tiles in Proton's apps. The 3.0 changelog says imports carry thumbnails.

**Fix.** The re-date and the app's upload make thumbnails from the file they upload. A Takeout
photo that can have a thumbnail (an image small enough to decode, or a video while ffmpeg is
installed) is copied out of the archive into the private staging folder first. The thumbnail is
made from the copy, the upload reads the copy, and the copy is removed. When the copy fails, the
photo is uploaded from the archive without a thumbnail, as before.

**Test:** `photos::thumb_tests::only_a_photo_that_can_have_a_thumbnail_is_worth_copying_out`; the
thumbnail itself is covered by the existing `thumb_tests`.

---

### B461 — Removing duplicates can trash the favorite and keep the plain copy

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the duplicates review
**Where:** `photo_duplicates` in `crates/pdfs-store/src/db/photos.rs`

**Repro:** Have the same photo twice, with the second one marked as a favorite and neither in an album. **Find Duplicates**
keeps the first and offers to trash the favorite.

**Cause.** The copy to keep was chosen by albums, by the size of its group and then by the order on Drive. The favorite mark
was not looked at.

**Fix.** Of copies that are in as many albums, a favorite is kept.

**Test:** `db::tests::of_two_copies_the_favorite_is_kept`.

---

### B235 — Scanning a large Takeout folder takes half a minute

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.4.1).
**Where:** `SidecarIndex` and `find_sidecar` in `crates/pdfs-core/src/takeout.rs`

**Repro:** Scan a Google Takeout export with 10,000 photos in one folder, as "Photos from 2019"
folders often are.

**Cause.** Each photo was ranked against every sidecar of its folder, so the scan grew with the
square of the folder size: 2,000 photos took 0.8 s, 10,000 took 27–32 s before the import
showed anything.

**Fix.** The sidecars of a folder are kept in a sorted map by stem. Every matching rule needs the
stem to start with a prefix that the photo name determines, so each photo is ranked only against
the stems found by a few range lookups. On the same 10,000 photos the scan takes 0.1 s, with the
same matches: ties still go to the first sidecar by name.

**Test:** `takeout::tests::the_sidecar_index_finds_what_ranking_every_sidecar_finds`, which
compares the index with ranking every sidecar, across every rule.

---

### B234 — Any folder can become a sync root, the home folder included

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.12).
**Where:** `crates/pdfs-core/src/syncroot.rs`; `Core::add_sync_folder` and `sync_root_reserved` in
`crates/pdfs-fuse/src/devices.rs`; `Core::restore_sync_folders` and the restore proposals in
`crates/pdfs-fuse/src/profile.rs`

**Repro:** `pdfs sync add ~`, or `pdfs sync add /`. Or restore a profile whose recorded path is
`/home/u/../..`, or whose folder on Drive has a name with a `/`.

**Cause.** A new sync root was only checked for being a directory and not already synced. A
restore checked only that the path was absolute. Nothing refused `/`, the home folder, a parent
of either, the Proton Drive mount, the app's own state, cache and config folders, or a root
inside or around another root. Adding the home folder uploads the decrypted content cache,
`cache.db` and `~/.ssh`, and walks into the mount, which downloads the Drive only to upload it
again. A restore proposal joined a folder name from Drive onto the home folder as it was.

**Fix.** One check, `syncroot::problem`, runs wherever a root is added or restored. It refuses
the cases above. Paths are compared after `syncroot::resolve`, which follows symlinks as far as
the path exists and refuses `..`. Restore proposals leave out folders whose name could not be a
local file name.

The audit also suggested not crossing into other file systems during the local walk. That was
left out on purpose: a btrfs subvolume inside a sync root has a device id of its own, and would
silently stop syncing.

**Test:** `syncroot::tests` (six cases, among them
`the_file_system_root_home_and_its_parents_are_refused` and
`a_root_inside_or_around_another_root_is_refused`).

---

### B463 — The slideshow cuts every video after five seconds

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the photo viewer
**Where:** `arm_slide` in `crates/pdfs-gui/src/app/pages/photo_viewer.rs`

**Repro:** Start a slideshow before a video that is longer than five seconds. The next photo comes after five.

**Cause.** The slideshow waits for the end of a video, and five seconds on a still. It decided that before the video had been
fetched, while the viewer still showed the page for stills.

**Fix.** It decides again once the video is on screen. A video that cannot be played no longer holds the slideshow either: it
goes on at the next check.

**Test:** Looked at in the running app, against `demo_daemon` with a video of nine seconds: the next photo came after five
seconds before, and at the end of the video after. One without a decoder was passed.

---

### B233 — Signing out leaves the session valid on Proton

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, logout).
**Where:** `logout` and `end_server_session` in `crates/pdfs-core/src/auth.rs`; `cmd_logout` in
`crates/pdfs-cli/src/main.rs`

**Repro:** Copy the keyring entry, run `pdfs logout` (or **Sign Out** in the app), and resume a
session from the copy.

**Cause.** Signing out only deleted the keyring entry and the local caches. The session was never
ended on Proton's side, so its tokens stayed valid until they expired. The SDK has the call for
it (`ProtonApiSession::end`, `DELETE auth/v4`); nothing used it.

**Fix.** Logout resumes the stored session and ends it on Proton before it clears anything
locally. The call is bounded to 10 s and runs on a thread of its own. When Proton cannot be
reached, the local sign-out still happens, and `pdfs logout` says that the session stays valid
until it expires or is signed out in the account's security settings.

**Test:** none automated; ending a session needs a live account.

---

### B232 — Names with & or < show as empty rows or are drawn as markup

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, Pango markup injection).
**Where:** the toast helpers in `crates/pdfs-gui/src/app/main.rs`; rows in
`app/pages/shared.rs`, `devices.rs`, `status.rs`, `takeout.rs`, `photo_viewer.rs`,
`app/widgets/share_dialog.rs`, `details.rs`, `versions_dialog.rs`; every status page helper

**Repro:** Accept an invitation to a folder named `R&D`, or name a computer `Tom & Jerry`.
Its row in the app is empty. A name such as `<span size="80000">x</span>` is drawn as markup.

**Cause.** Libadwaita rows, toasts and status page descriptions read their text as Pango markup
unless told otherwise. Names that other people control (shared items, inviter addresses, device
names, link URLs), file paths, EXIF values and daemon error messages went in unescaped. Text that
did not parse showed as an empty row; text that did was drawn as markup.

**Fix.** Rows and toasts that show such text are built with `use_markup(false)`. Status page
descriptions, which have no such switch, are escaped with `markup_escape_text`.

**Test:** none automated; the change only sets a widget property. Checked by reading every row,
toast and status page that takes text from outside the program.

---

### B231 — A large upload under a low upload limit never finishes

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.9).
**Where:** `upload_deadline` in `crates/pdfs-fuse/src/link.rs`; `TransferRegistry::upload_cap` in
`crates/pdfs-fuse/src/transfers.rs`; the three uploads in `crates/pdfs-fuse/src/drain.rs`

**Repro:** Set the upload limit to 512 KiB/s or less, and queue several large files.

**Cause.** An upload's deadline allowed for at least 32 KiB/s. The upload cap is one budget
shared by every running upload: up to 16 drain workers and 8 mirror sync tasks. Under a low cap
each upload got less than 32 KiB/s, so a large file ran out of time on every attempt. The
timeout took the mount offline, and on reconnect the upload started again from its first byte.

**Fix.** The deadline counts an upload's share of the cap as the slowest rate when that share is
below 32 KiB/s. Without a cap, or with a generous one, the deadline is unchanged.

**Test:** `link::tests::an_upload_under_a_low_cap_gets_the_time_its_share_of_the_cap_needs`.

---

### B230 — A create queued offline adopts another device's file of the same name

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.14).
**Where:** `adoptable` and `Core::first_sent` in `crates/pdfs-fuse/src/drain.rs`;
`note_send_target`, `create_first_sent` and `parse_sent_to` in
`crates/pdfs-core/src/db/ops.rs`

**Repro:** Offline, create an empty file `notes.txt` in the mount. Before this machine goes
online again, create an empty `notes.txt` in the same folder on another device. Go online.

**Cause.** A queued create that finds its name taken may adopt the node there, when that node is
the one an earlier attempt made and lost the answer to (B127, B184). One condition is that the
node was made around the time of the op. That time was when the op was queued, so an op queued
offline for days accepted any empty node of the same name made since, including another
device's file or folder. A folder adopted that way merged both devices' contents.

Separately, a `sent_to` record that did not parse was read as empty, and the next target
replaced it. That erased the earlier targets the B184 and B191 checks look for.

**Fix.** Each target in `sent_to` now records when it was first sent, and the adoption window
starts at the op's first send. Records written before this change fall back to the queue time.
A record that does not parse is kept as it is and a warning is logged. Without it a lost answer
forks a conflict copy, which loses nothing.

**Test:** `db::tests::a_create_remembers_when_it_was_first_sent`;
`drain::tests::only_a_fresh_empty_twin_of_the_same_kind_is_adopted`.

---

### B464 — A photo without a position is shown at NaN, NaN

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the photo viewer
**Where:** `gps_degrees` in `crates/pdfs-gui/src/app/pages/photo_viewer.rs`

**Repro:** Open the details of a photo from a camera that had GPS on but no fix. The location reads "NaN, NaN", with a button
to show it on a map.

**Cause.** Such a camera writes each part of the position as 0/0.

**Fix.** A position that is not a number is none.

**Test:** `photo_viewer::tests::an_empty_position_is_none`.

---

### B229 — A queued write can be lost to a power cut after close returned

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.13).
**Where:** `Durable` and `Db::durable` in `crates/pdfs-core/src/db/mod.rs`; `enqueue_op`,
`replace_ops_with_trash`, `attach_blob_to_create`, `finish_create` and `rewrite_op_target` in
`crates/pdfs-core/src/db/ops.rs`

**Repro:** Write a file into the mount, let `close()` return, and cut the power before the next
WAL checkpoint.

**Cause.** The write connection runs with `synchronous=NORMAL`. In WAL mode a commit then
survives a crash of the process but not a power loss, because the WAL is synced only at
checkpoints. The staged blob is synced to disk before its op is queued, but the `pending_op` row
that makes it reachable could roll back. The write `close()` reported as done was then gone, and
the blob was deleted as an orphan later.

**Fix.** The commits that accept a change into the queue raise the writer to
`synchronous=FULL` for themselves and set it back to NORMAL after. A FULL commit syncs the WAL,
which covers the NORMAL commits before it too. The other writes keep NORMAL's cost.

**Test:** `db::tests::queueing_a_write_commits_at_full_sync_and_restores_normal`.

---

### B228 — A gap-filled write whose upload answer was lost becomes a conflict copy of itself

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.8).
**Where:** `Core::drain_revision` in `crates/pdfs-fuse/src/drain.rs`; `Db::update_op_meta_for_blob`
in `crates/pdfs-core/src/db/ops.rs`

**Repro:** Offline, write a few bytes into the middle of a large file that is only on Drive, and
close it. Go online, and lose the answer to the upload that follows (a timeout, or a daemon
stopped before the op is retired).

**Cause.** The staged blob of such a write holds only the written ranges. The drain fills the
gaps from the base before the upload, in place, but the op's sidecar still said
`complete = false`. The retry then saw a new remote revision, and both checks that recognise
the daemon's own lost upload (`is_own_self_supersede` and the B155 SHA-1 match) require a
complete blob. The write was treated as a conflict and uploaded again as a
`(sync-conflict)` copy of itself.

**Fix.** After a successful gap-fill the drain records the sidecar as complete. The update is
made only while the op still holds that blob, so a newer write that closed in the meantime keeps
its own sidecar.

**Test:** `db::tests::marking_a_blob_whole_leaves_a_newer_blob_alone`.

---

### B227 — Reading a file open for writing downloads on the dispatch loop

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.1.2).
**Where:** `read` in `crates/pdfs-fuse/src/filesystem.rs`; `Core::serve_open_read_local` and
`assemble_open_read` in `crates/pdfs-fuse/src/reads.rs`

**Repro:** On a slow link, open a large file that is only on Drive with `O_RDWR`, write a few
bytes, and read elsewhere in it, as SQLite and many editors do, while another program uses the
mount.

**Cause.** A read on a file open for writing was always answered on the dispatch loop, so that it
kept its order with the writes on the same handle. When the bytes it asked for were neither
written nor cached, it downloaded them there, for up to the 120 s read deadline plus the wait
for a connection. Every other request of the mount waited behind it.

**Fix.** The dispatch loop answers such a read from the scratch file and the local caches only.
When a range of the base would have to be downloaded, the read goes to a transfer worker, with
the handle as it was when the read came in. The kernel issued the read before any later write,
so that is the content it asked for.

**Test:** `reads::open_read_tests::a_read_needing_the_base_says_so_instead_of_fetching`; the
simulation runs cover the order of writes and reads on one handle.

---

### B465 — Next jumps to the newest photos after looking at a RAW

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the photo viewer
**Where:** `navigate_photo` and `Viewer` in `crates/pdfs-gui/src/app/pages/photo_viewer.rs`

**Repro:** Open a photo that has a RAW beside it, press **RAW**, then **Next**. The viewer opens the second newest photo of
the gallery. Closing it there also loses the place in the gallery.

**Cause.** The step was counted from the file on screen. The gallery lists one photo for a shot, not the RAW, so it was not
found and the step was counted from the start.

**Fix.** The viewer remembers which photo of the gallery the file on screen belongs to, and steps from that one.

**Test:** Looked at in the running app, against `demo_daemon`: from the RAW of the sixth photo, **Next** opened the second
one before and the seventh after.

---

### B226 — Thumbnails of portrait phone photos lie on their side

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.4.4).
**Where:** `decode_upright` and `scale_thumbnail_with_exiftool` in
`crates/pdfs-fuse/src/photos.rs`

**Repro:** Upload a portrait photo taken with a phone that stores landscape pixels plus an EXIF
orientation tag, which most do. Its tile in the app, and in Proton's own apps, lies on its side.

**Cause.** Generated thumbnails were decoded with `ImageReader::decode`, which ignores the EXIF
orientation. Only the RAW preview path applied it. The drain uploads the generated thumbnail with
the photo, so every client showed it sideways.

**Fix.** `decode_upright` reads the orientation from the decoder and applies it before the image
is scaled.

**Test:** `photos::tests::a_thumbnail_is_turned_the_way_its_exif_says`.

---

### B225 — A Takeout photo without a sidecar takes a sibling's name and date

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.11). A scratch import through
`scan_archives` gave `IMG_12.jpg`, which had no sidecar, the name `IMG_1.jpg` and IMG_1's capture
time. It gave `IMG_2-edited.jpg` the title of its original.
**Where:** `sidecar_rank`, `find_sidecar` and `is_edited_copy_of` in
`crates/pdfs-core/src/takeout.rs`

**Repro:** Import a Takeout folder holding `IMG_1.jpg` with its sidecar and `IMG_12.jpg` without
one.

**Cause.** The last matching rule accepted any sidecar whose stem, cut at a `.`, was a prefix of
the photo's name. That rule exists for sidecar names Google cut at its 51-character cap, but it
also matched short names that had not been cut, so `IMG_1`'s sidecar claimed `IMG_12.jpg`. The
photo then went up under another photo's title and date, and two photos ended up with the same
name. Edited copies, which Google exports without a sidecar of their own, matched the same way
and took their original's title.

**Fix.** The prefix rule applies only to a sidecar name that reaches the cap. An edited copy,
`<original>-<word>.<ext>` with the word in any language, is matched to its original's sidecar
by its own rule. It takes the capture time from that sidecar and keeps its own name.

**Test:** `takeout::tests::a_photo_without_a_sidecar_does_not_take_a_shorter_named_siblings`,
`takeout::tests::an_edited_copy_takes_its_originals_date_and_keeps_its_name`,
`takeout::tests::longest_prefix_wins_when_the_photo_name_itself_was_truncated`.

---

### B224 — `fallocate` zero ranges are undone and collapse ranges corrupt the file

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` section 3, FUSE semantics).
**Where:** `fallocate`, `falloc_kind` and `FallocKind::effect` in
`crates/pdfs-fuse/src/filesystem.rs`

**Repro:** `fallocate --zero-range -o 0 -l 4096 FILE` on a file in the mount whose content is on
Drive, then close it: the range comes back with its old bytes. `fallocate --collapse-range` on the
same file corrupts it.

**Cause.** The handler passed any mode to the scratch file and recorded only a punched hole or
growth. A zeroed range stayed "not written", so the commit filled it in again from the remote
base. A collapse or an insert moved bytes in the scratch file that `len` and `written` did not
follow. Every failure came back as `EIO`, so glibc's `posix_fallocate` did not fall back to
writing zeros, and `ENOSPC` was lost. The syscall also ran under the global state lock.

**Fix.** Only plain allocation, `KEEP_SIZE`, `PUNCH_HOLE | KEEP_SIZE` and `ZERO_RANGE` with or
without `KEEP_SIZE` are accepted; anything else gets `EOPNOTSUPP`. A zeroed or punched range
counts as written, and growth updates the length. The syscall's own errno is passed through, and
the lock is not held across it.

**Test:** `filesystem::falloc_tests::only_the_modes_a_handle_can_record_are_accepted`,
`filesystem::falloc_tests::a_zeroed_or_punched_range_counts_as_written`.

---

### B223 — A damaged config file is replaced with defaults on the next settings change

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.10).
**Where:** `AppDirs::save_config`, `AppDirs::load_config` and `refuse_to_replace_unreadable` in
`crates/pdfs-core/src/config.rs`

**Repro:** Truncate `~/.config/proton-drive-linux/config.json`, then change any setting in the
app, or let the daemon record its device.

**Cause.** `load_config` gives defaults for a file it cannot parse, and logs that it leaves the
file alone. But every setter loads, changes one field and saves, in the daemon and in the app.
So the first change after the damage wrote the defaults over the file, losing the mountpoint,
the device the client had adopted, the ignore rules and the `open_with` choices. ARCHITECTURE
§10.5 says the file is never replaced with defaults. The first-run default was also written with a
plain `std::fs::write`, which is not atomic and takes the umask's mode.

**Fix.** `save_config` refuses while the file on disk exists and does not parse, and says which
file to fix. The first-run default goes through `save_config`, so it is written atomically with
mode 0600.

**Test:** `config::tests::an_unreadable_config_is_never_written_over`.

---

### B222 — A full disk at close is reported to nobody, and `fsync` on a read-only file fails

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.1.5 and section 3, FUSE semantics).
**Where:** `flush`, `serve_fsync` and `scratch_sync_errno` in `crates/pdfs-fuse/src/filesystem.rs`

**Repro:** Fill the disk that holds the cache, then save a file in the mount: the program reports
success. Separately, `python3 -c 'import os; os.fsync(os.open("FILE", os.O_RDONLY))'` on a file
in the mount fails with `EBADF`.

**Cause.**
- `flush` answered `ok` at once, and `release` synced the scratch file and queued it. `close(2)`
  returns what `flush` answers; the kernel drops the answer to `release`. Delayed allocation
  usually holds `ENOSPC` back until the sync, so a full disk was reported to nobody.
- The same sync in `release` wrote back the whole file on the dispatch loop, so copying a large
  file stalled every other request on the mount.
- A descriptor opened for reading has no write handle, and `fsync` answered it with `EBADF`,
  which POSIX does not allow.

**Fix.** `flush` syncs the scratch file of a handle with writes on it, on a transfer worker, and
returns `ENOSPC`, `EDQUOT` or `EIO` when that fails. `release` then finds the pages already on
disk. `fsync` on a descriptor without a write handle succeeds.

**Test:** `sim::daemon::tests::close_syncs_a_written_file_and_fsync_accepts_a_read_only_one`.

---

### B221 — A cold listing holds the global lock across a database transaction

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.1.4).
**Where:** `Core::list_children` in `crates/pdfs-fuse/src/lib.rs`; `State::intern_batch_with_inos`,
`inos_for` and `State::record_listed` in `crates/pdfs-fuse/src/state.rs`; `serve_mkdir` in
`crates/pdfs-fuse/src/filesystem.rs`

**Repro:** List a large folder for the first time while another program stats files elsewhere in
the mount, and while the drain is busy.

**Cause.** A new node's inode comes from its row's local id, which `Db::lids_for` allocates in a
write transaction. A cold listing ran that transaction for every new child while it held the
global state lock, and then marked the folder listed, also under the lock. Every inline handler
of every mount waits on that lock, and the transaction itself waits on the single write
connection that the drain and the sync engine also use. That went against the `StateGuard`
outbox, which exists so that the lock is released before the writes are done. Marking the folder
listed before its children's rows were written also meant a crash in between left a folder
recorded as complete with no children.

**Fix.** `inos_for` allocates the listing's ids before the lock is taken, and
`intern_batch_with_inos` uses them. Marking a folder listed goes through the outbox with
`record_listed`, after the children's rows.

**Test:** `state::tests::inodes_allocated_before_the_lock_are_the_ones_the_node_keeps`,
`state::tests::a_listing_is_recorded_complete_after_its_children`.

---

### B220 — Thumbnails on a stalled link hold up every other request

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.1.3 and 2.1.11).
**Where:** `Core::thumbnail`, `Core::run_size_upgrade` and `Core::ensure_shared_children` in
`crates/pdfs-fuse/src/lib.rs`

**Repro:** Open a folder of photos in a file manager while the link stalls.

**Cause.** A file manager asks for a thumbnail per file, through `getxattr` on the metadata
workers. The download had no deadline of its own, so on a stalled link each one held a worker for
the SDK's whole retry budget, about two minutes. Only three workers are kept for metadata, so
every cold `lookup`, `create` and `rename` on the mount queued behind them. Offline, every
uncached thumbnail still went to the network. The size upgrade and the Shared with me listing
had the same unbounded calls.

**Fix.** Offline, a thumbnail that is not cached is answered as absent. Online, its download
gives up after `INTERACTIVE_CALL_TIMEOUT` (20 s). Each chunk of a size upgrade and the two calls
behind the Shared with me listing give up after `BATCH_CALL_TIMEOUT` (60 s).

**Test:** `tests::a_handler_does_not_wait_out_the_sdk_retry_budget`.

---

### B219 — Listing a shared folder freezes the whole mount on a slow link

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.1.1).
**Where:** `Core::children_cached` in `crates/pdfs-fuse/src/lib.rs`; `lookup`, `opendir` and
`readdir` in `crates/pdfs-fuse/src/filesystem.rs`

**Repro:** Open a folder shared with you, wait more than a minute, then `ls` it on a slow link
while another program reads files elsewhere on the mount.

**Cause.** A handler answered inline whenever the folder's listing was resident, and handed off
to a worker only otherwise. But `list_children` fetches a shared folder again once its listing is
a minute old, and the Shared with me root likewise. That fetch ran on the dispatch loop, the
single thread that reads every request of the mount, so all of them waited for Drive.

**Fix.** `children_cached` asks the same question `list_children` does: a shared listing that
would be fetched again counts as not cached, so the request goes to a metadata worker.

**Test:** `tests::a_stale_shared_listing_is_fetched_off_the_dispatch_loop`.

---

### B218 — `pdfs diagnose` freezes the mount while it checks the database

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.2.2). `PRAGMA integrity_check` took
33.9 s on a copy of a live 567 MiB `cache.db`.
**Where:** `Db::integrity_check` and `Db::stats` in `crates/pdfs-core/src/db/maintenance.rs`

**Repro:** Run `pdfs diagnose` or `pdfs cache inspect` on a large database while copying files
into the mount.

**Cause.** Both read the whole file through the single write connection. Every write in the
daemon took that connection's mutex in the meantime: the write-through of the tree, the drain's
claims, every enqueue. So the mount looked hung for as long as the check ran.

**Fix.** Both run on a pooled read connection. WAL lets them read a consistent snapshot while the
writer goes on. `VACUUM` still needs the write connection and remains a deliberate command.

**Test:** `db::maintenance::tests::the_integrity_check_and_stats_do_not_wait_for_the_writer`.

---

### B217 — The search indexes grow to many times their size and slow search down

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 2.2.1 and 2.2.3). On a live 567 MiB
`cache.db`, `local_fts` held 317 MiB for 40,000 indexed paths. Rebuilt, it was 20 MiB, and a
search candidate query went from 27 ms to 7 ms. `nodes_fts` shrank from 21 to 16 MiB.
**Where:** `Db::local_finish_scan`, `Db::compact_search_indexes_if_due` in
`crates/pdfs-core/src/db/local.rs`; `index_local_files` in `crates/pdfs-fuse/src/background.rs`

**Repro:** Run the daemon for weeks with a home directory where files come and go, then compare
the size of `local_fts_data` with what a `rebuild` leaves.

**Cause.** FTS5 keeps a deleted entry's data until the segments holding it are merged, and with
the few large segments these indexes settle into, that is close to never. The client never ran
`optimize` or `rebuild`. The local scan made it worse: a scan that stopped at the entry cap, or
lost a batch, still pruned every path it had not reached, and the next scan put them all back.

**Fix.** The search indexes are compacted at most once a day, at the end of a local scan:
`local_fts` is rebuilt from `local_files`, and `nodes_fts` is merged into one segment. Each takes
about half a second at that size. A scan that did not see everything closes with
`local_finish_partial_scan`, which prunes nothing.

**Test:** `db::tests::compacting_the_search_indexes_keeps_them_whole_and_runs_once_a_day`,
`db::tests::a_partial_local_scan_prunes_nothing`.

---

### B216 — A damaged database is rebuilt without the writes still queued in it

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.7).
**Where:** `Db::open`, `salvage` and `quarantine_corrupt_db` in `crates/pdfs-core/src/db/mod.rs`

**Repro:** Damage `cache.db` so that SQLite reports `SQLITE_CORRUPT` or `SQLITE_NOTADB` at open,
with writes still queued.

**Cause.** Opening a damaged database moved it aside and started an empty one, logging that
"no user data is stored here". The same file holds the upload queue (`pending_op`), the mirror
baselines (`sync_entry`, `sync_folder`), the pins and the record of revisions this machine sealed.
Every queued create, rename and trash was dropped without a word. The staged blobs lost their ops,
and those of files made here could never be queued again.

**Fix.** After the rebuild, `salvage` attaches the damaged file read only and copies those tables
back, each in its own transaction and with only the columns both files have. The queue keeps the
node rows it names by local id, so files made here keep their identity; those rows come back
unlisted, so their folders are fetched again. A table SQLite cannot read to the end is left out
and logged as an error.

**Test:** `db::tests::a_rebuild_keeps_the_queue_baselines_and_pins_of_the_damaged_file`,
`db::tests::a_corrupt_database_is_moved_aside_and_rebuilt`.

---

### B215 — A remote name holding `/` or `..` becomes a path outside the sync folder

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.2).
**Where:** `walk_remote` and `walk_remote_dirs` in `crates/pdfs-fuse/src/sync.rs`; `node_visible`
in `crates/pdfs-fuse/src/lib.rs`

**Repro:** Needs a node whose decrypted name holds `/`, `..` or NUL. Drive checks names only when
a client creates or renames a node, and only for length, so another client or a server that
should not be trusted can make one. Then let a mirror pass or a listing of its folder run.

**Cause.** The mirror engine joined each decrypted name onto its parent's relative path and
turned that into a local path, so `x/../../.config/autostart/a.desktop` named a file outside the
sync root. The pass then created, replaced or removed it there. In the mount, the kernel refuses a
whole `readdir` with EIO when one name in it is not a single path component.

**Fix.** `remote_name_is_safe` accepts a name only if it is one path component: not empty, not
`.` or `..`, no `/` or NUL, at most 255 bytes. Both remote walks of the mirror engine and the
listing filter of the mount leave out any other name, with a warning. A name left out cannot be a
local path at all, so leaving it out cannot read as a deletion of anything local.

**Test:** `tests::a_remote_name_that_is_not_one_path_component_is_left_out`.

---

### B214 — Deleting a mirror folder here trashes another device's new files in it

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.5).
**Where:** `Core::do_reconcile` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** Delete a synced folder locally while another device adds a file to it on Drive, before
the next pass.

**Cause.** The pass planned the new file as a download, which recreated the folder locally. At
the end of the same pass it trashed the remote folder, because the folder was in the baseline and
gone locally, and took the new file with it. The next pass then saw the downloaded copy unchanged
and its remote gone, so it deleted that too. The other device's work survived only in the Drive
trash, and nothing said so.

**Fix.** Before a pass trashes a remote folder, `remote_subtree_changed` looks for anything under
it on Drive that is not in the baseline or whose signature moved. If there is, the folder stays on
Drive with its row, the activity feed says why, and only its unchanged files are trashed, one by
one, as local deletions.

**Test:** `planner::file_plan_tests::a_remote_folder_with_new_or_changed_files_is_not_trashed`.

---

### B466 — A Drive gallery jumps to its top each time more photos load

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the page
**Where:** `load_page` in `crates/pdfs-gui/src/app/pages/drive_galleries.rs`

**Repro:** Open a Drive gallery with more than 150 photos and scroll to the end of the first ones. The next 150 load, and the
gallery is back at the top.

**Cause.** A page is loaded with the scroll offset to go back to, which is for a gallery that is opened again. The next page
passed 0. All rows were also replaced, and a list keeps its place only by the rows it still has.

**Fix.** The next page goes under the rows that are there, which stay as they are.

**Test:** Looked at in the running app, against `demo_daemon` with a gallery of 600 photos: at the end of the first 150 the
offset went from 7,730 to 0 before, and stays after.

---

### B213 — A file edited during a mirror pass is deleted because Drive deleted it earlier

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.6).
**Where:** `Core::do_reconcile`, `FilePlan::DeleteLocal`, in `crates/pdfs-fuse/src/sync.rs`

**Repro:** Delete a synced file on another device. On this one, edit the file while a pass over a
large folder walks Drive.

**Cause.** A pass takes its local signatures before the remote walk, which takes minutes on a
large tree, and deleted a file that Drive had deleted without looking at it again. Downloads got
that second look in B39 (`keep_racing_local_edit`); deletions did not, so the edit was lost with
no conflict copy.

**Fix.** `changed_since_scan` compares the file's signature with the one the scan planned on, right
before the deletion. A changed file stays, and the next pass uploads it as a new file.

**Test:** `tests::a_file_changed_since_the_scan_is_not_deleted`.

---

### B212 — A node on Drive that cannot be decrypted is deleted from the mirror

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.4). The SDK leaves out nodes it cannot
decrypt, which B112 showed on real accounts and B97 during cancellation.
**Where:** `Core::walk_remote` and `Core::do_reconcile` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** Make one synced file or folder fail to decrypt, for example with a key the session
cannot unlock, and let a pass run.

**Cause.** The remote walk kept what the SDK returned and nothing else. A node the SDK left out
was then missing from the remote map, and the planner reads "in the baseline and here, but not on
Drive" as a deletion on Drive. A file was deleted locally; a folder was removed with
`remove_dir_all`. The local side had a guard against a scan that came back empty
(`guard_local_wipe`), the remote side had none.

**Fix.**
- A listing that returns fewer nodes than it named marks its folder as short. A file whose size
  could not be read is marked unread.
- `RemoteGaps::hides` leaves out of the pass every path such a gap could explain, as `Unscanned`
  does for the local scan. The folder is reported with the paths that cannot be synced.
- `guard_remote_wipe` refuses a pass in which none of the synced paths is left on Drive.

**Test:** `planner::file_plan_tests::a_short_remote_listing_hides_what_it_did_not_return`,
`planner::file_plan_tests::a_file_whose_size_could_not_be_read_is_hidden`,
`planner::file_plan_tests::the_remote_wipe_guard_blocks_only_a_total_disappearance`.

---

### B211 — A folder deleted on Drive takes unsynced local files with it

**Status:** Fixed, not verified live
**Found:** 2026-10-16, architecture audit (`FINDINGS.md` 1.1).
**Where:** `Core::do_reconcile` and `remove_local_dirs` in `crates/pdfs-fuse/src/sync.rs`

**Repro:** In a mirror folder, add a file to a synced subfolder. Before the next pass, delete the
subfolder on another device.

**Cause.** The pass put the folder on its list of local deletions. The upload of the new file
failed for want of a remote parent and was counted as an error. At the end of the pass,
`remove_dir_all` removed the folder with everything in it: new files, edits, files open for
writing, and ignored content such as `.git`, none of which had ever been on Drive.

**Fix.** `remove_local_dirs` asks `mirror_subtree_unsynced` about each folder before it removes
it, against the baseline as the pass has left it. A folder that holds anything Drive does not
have stays, and loses its baseline row, so the next pass creates it on Drive again and uploads
what it holds. What was synced in it is still deleted.

**Test:** `tests::a_folder_deleted_on_drive_keeps_what_drive_never_had`,
`tests::a_folder_deleted_on_drive_with_only_synced_content_is_removed`.

---

### B210 — After a password reset, the mount retries "missing key" forever

**Status:** Fixed, not verified live
**See also:** B265. The account in issue #40 has an active volume, so this fix does not run for
it; its "missing key" comes from address keys that do not open.
**Found:** 2026-10-15, issue #40: on a fresh 3.4.0 install the sign-in worked, but the daemon
logged `mount failed: fetch My Files root: cryptography error: failed to decrypt: missing key`
every 5 seconds. The app stayed on "Connecting…" because the daemon never got far enough to
create `control.sock`.
**Where:** `ProtonDriveClient::ensure_my_files` in proton-drive-rs; `fetch_or_recall_root` in
`crates/pdfs-fuse/src/mount.rs`

**Repro:** Reset the account password through Proton's recovery flow, which replaces the account
keys, then sign in on a client without a cache.

**Cause.** A password reset gives the account new keys and locks the Drive volume whose share was
encrypted to the old ones. `v2/shares/my-files` still returns that share, so none of the unlocked
address keys can open its passphrase. The SDK only created a new volume when the share did not
exist, so every mount attempt failed the same way. The web client checks for an active regular
volume and creates a new one when there is none.

**Fix.** proton-drive-rs 0.9.1 handles a share key that fails to decrypt the way the web client
does. When `GET volumes` shows no active regular volume, it creates a new My Files volume and uses
that. The locked volume is left alone and can still be restored from the web with the previous
password.

**Test:** `client::tests::a_locked_main_volume_is_not_an_active_regular_one`,
`client::tests::an_active_regular_volume_is_found_with_or_without_a_type` (proton-drive-rs).

---

### B467 — A copy of a photo that fails leaves half a photo

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the photos page
**Where:** `copy_without_overwrite` in `crates/pdfs-gui/src/app/pages/photos.rs`, `save_photo_to_disk` in `photo_viewer.rs`

**Repro:** Save copies of photos, or a copy from the viewer, to a disk that gets full. The app says that it failed, and a
file with the photo's name and a part of its content is left.

**Cause.** The new file was left as it was when the copy into it failed.

**Fix.** It is removed. A file that was to be replaced is left alone if the photo cannot be opened, or the file not written
to.

**Test:** `photos::tests::a_failed_copy_leaves_no_file`.

---

### B209 — A blocked sign-in says the app version is no longer supported

**Status:** Fixed, not verified live
**Found:** 2026-10-13, issue #39: the first sign-in on a fresh 3.4.0 install showed "This version
of the app is no longer supported. Please update to continue using the app." Issue #28 showed the
same text on 3.0.0 to 3.1.2, and its debug log gave `path="/auth/v4" http_status=422 code=2028`.
Sign-in worked there after a day without attempts, with no change to the client.
**Where:** `login_error_message` in `crates/pdfs-gui/src/app/pages/login.rs`; `cmd_login` and
`cmd_diagnose` in `crates/pdfs-cli/src/main.rs`

**Repro:** Needs Proton to block the account or network, which cannot be triggered on purpose.

**Cause.** Proton answers a sign-in it blocks for abuse or rate limits with code 2028. Its `Error`
text claims the version is no longer supported. The SDK had no name for 2028, so it read as
`Unknown`, and the app passed Proton's text through. Users were told to update a current release.
`pdfs diagnose` also failed the `database` check on a fresh install, before the daemon had ever
started, which looked like part of the fault.

**Fix.** proton-sdk 0.8.3 names 2028 `ResponseCode::Blocked`. `error::sign_in_blocked` detects it,
and the app and `pdfs login` say that Proton is refusing sign-in for now and that waiting helps.
`pdfs diagnose` warns instead of failing when `cache.db` does not exist yet.

**Test:** `error::tests::only_code_2028_is_a_blocked_sign_in`,
`pages::login::tests::a_blocked_sign_in_does_not_ask_for_an_update`.

---

### B208 — A file landing while its folder is pinned is kept but not available offline

**Status:** Fixed, not verified live
**Found:** 2026-10-11, CI simulation run of `3e4886f`.
`sim::daemon::tests::a_pinned_folder_keeps_every_file_under_it_until_it_is_unpinned` waited
30 s for `Docs/sub/b.txt` to read as cached and gave up. It failed about once in 25 runs under load
and never alone.
**Where:** `Core::pin_subtree` in `crates/pdfs-fuse/src/lib.rs`

**Repro:** Pin a folder while a create in it lands, after the drain has repointed the tree at
the real uid and before it has read the node back. The file's cached blob must be gone, as after
`pdfs cache clear`, so the pin downloads it.

**Cause.** The pin walks the folder first and downloads each file under the modification time
and size it read then. The landing's read-back then sets the time Drive gave the file, and keeps
the uploaded bytes under it. The pin's download ended after that and stored the blob again under
the old time. The cache records one time per blob, so the file read as stale: shown as kept
offline, but downloaded again on the next read, and unreadable offline.

**Fix.** After each download the pin compares the file's time and size with the tree's. If they
moved, it fetches the file again under the new ones, at most three times.

**Test:** `sim::daemon::tests::a_folder_pinned_while_a_create_in_it_lands_keeps_that_file` holds
the read-back and the pin's download with `FakeClient::hold_next_download`, new for this, and
lets them go in that order.

---

### B207 — A move between locations goes ahead under a file opened just after its create landed

**Status:** Fixed, not verified live
**Found:** 2026-10-11, account acceptance run of 3.3.0, case "move refuses a file still being
written" on the on-demand → mirror pairing. `pdfs move` moved the folder while `open.txt` in it
was open for writing, and the write landed after the move.
**Where:** `Core::has_pending_work_under` in `crates/pdfs-fuse/src/relocate.rs`; `retire_create`
in `crates/pdfs-fuse/src/drain.rs`

**Repro:** Create a file in a mount, and open it for writing right after its create lands, before
the drain has repointed the tree at the real uid. Then `pdfs move` its folder to another
location. The account run did this by chance: it opened the file about a second after the
create landed.

**Cause.** `retire_create` takes the create out of the queue and re-keys its `nodes` row to the
real uid first, then repoints the in-memory tree and the open write handles. A file opened in
between gets a write handle that holds the placeholder uid. `has_pending_work_under` placed each
open handle by looking its uid up in the `nodes` table, which no longer has the placeholder, so it
found nothing open under the folder. The queue was already empty, and the move went ahead.

**Fix.** Open handles are placed in the in-memory tree by inode, which does not change when a
create lands.

**Test:** `sim::daemon::tests::a_move_out_of_an_on_demand_folder_refuses_a_file_still_open_for_writing`
holds the drain at that point with `FakeClient::hold_next_landing_of_any`. The simulation can now
sync local folders: the fake Drive lists and registers devices, and the simulated daemons no longer
read the developer's own `config.json`.

---

### B206 — An upgrade leaves the old daemon running, and nothing says so

**Status:** Fixed, not verified live
**Found:** 2026-10-11, issue [#33](https://github.com/narrrl/proton-drive-linux/issues/33). On
3.2.0 the reporter still saw `Couldn't sync Documents: Read …/snapshots/37: Permission denied`,
the B196 failure 3.2.0 fixed. Since 3.2.0 the scan leaves an unreadable subfolder out and
`walk_local_dir` can only fail the pass on the sync root, so that message comes from a daemon
older than 3.2.0.
**Where:** `Response::Status` and `daemon_outdated` in `crates/pdfs-core/src/control.rs`;
`status_response` in `crates/pdfs-fuse/src/control.rs`; the tray in `crates/pdfs-gui/src/main.rs`;
the sync card in `crates/pdfs-gui/src/app/pages/status.rs`; `pdfs status` and `pdfs diagnose`

**Repro:** With the service running, install a newer package, then open the app.

**Cause.** A package upgrade replaces the binaries but does not restart the user service, so the
running daemon keeps the old release and its bugs until the next login or a manual restart. The
app, the tray and the CLI start from the new binaries and could not tell, so they described the
new release while the old one did the work.

**Fix.** The daemon reports its release in `Status`. A daemon from before the field omits it,
which reads as older. When the daemon is older than the front-end, the tray says "Update not
finished — restart Proton Drive" with a Restart Proton Drive item, the sync card says "Restart to
finish updating" with a Restart button, and `pdfs status` and `pdfs diagnose` print the
`systemctl --user restart proton-drive` command. A newer daemon is not flagged: then the
front-end is the stale one, and restarting the service would not help.

**Test:** `control::tests::only_an_older_daemon_is_outdated`;
`tests::a_daemon_older_than_the_tray_needs_a_restart` in `pdfs-tray`.

---

### B468 — The photo timeline loses its place when the library changes

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading the photos page
**Where:** `load_gallery_page` in `crates/pdfs-gui/src/app/pages/photos.rs`

**Repro:** Scroll down past more than 1,000 photos, and have a photo uploaded or a favorite changed on another device. The
timeline ends above the photos on screen, and shows others.

**Cause.** A change reads the listing again, with as many photos as the grid has, and one reply holds 1,000 at most. The rest
was dropped from the grid.

**Fix.** The listing is read on until it has as many as the grid had. If a page of it fails, the grid stays as it is.

**Test:** Looked at in the running app, against `demo_daemon` with 1,843 photos and a change while scrolled to photo 1,469:
photo 1,372 was at the top after the change before, with 1,400 photos loaded, and photo 1,469 still is after.

---

### B205 — A photo upload the SDK refuses says "You're offline"

**Status:** Fixed, not verified live
**See also:** B266, the same misclassification on the pin, unpin, search and node-load paths.
**Found:** 2026-10-11, issue #38: uploading an image from the Photos page showed "You're offline"
while other uploads went through. Each `upload_photo` failed about 5 µs after it started, with no
request sent, and the journal gave no reason.
**Where:** `CoreError::from_api` and `From<Error> for CoreError` in `crates/pdfs-core/src/error.rs`;
the `UploadPhoto` handler in `crates/pdfs-fuse/src/control.rs`; the Photos page in
`crates/pdfs-gui/src/app/pages/photos.rs`

**Repro:** On an account without a photo library, open Photos and upload an image.

**Cause.** Every `ProtonError` other than `Api` was classified as `ErrorKind::Offline`, on the
reasoning that it never reached Proton. That holds for `Transport` only. `InvalidOperation`,
`Crypto`, `KeysLocked` and `Serialization` happen on this machine or after Proton answered. A
failure that fast is most likely the SDK's "account has no photos volume", which it returns from
its cache without sending a request. The app turns `Offline` into "You're offline", and the
daemon only sent the error back, so the journal did not say what it was.

**Fix.** `proton_kind` classifies by variant: `Transport` is `Offline`, `InvalidOperation` is
`Invalid`, `Serialization` is `Remote`, and `Crypto` and `KeysLocked` are `Internal`. The app then
shows "Couldn't upload photo" with the daemon's reason. The daemon logs a failed photo upload. The
Photos page greys out Upload when the daemon reports no photo library.

**Test:** `error::tests::a_call_the_sdk_refuses_to_send_is_not_offline`.

---

### B204 — A write over a partial edit whose base was never read fails with `EIO`

**Status:** Fixed, not verified live
**Found:** 2026-10-09, by CI on 2a86830 (`one_client_on_a_good_link`, seed 1, which did not replay
locally). A partial write to `x/f.txt`, a file renamed twice before, was renamed over `z/d`. A
create over `z/d` a moment later failed with `EIO`, and the daemon logged "refusing write over
incomplete queued revision".
**Where:** `ProtonFs::serve_open` in `crates/pdfs-fuse/src/filesystem.rs`

**Repro:** Write at an offset into a file this client never read, then open it for writing again
before the drain uploads the first write.

**Cause.** The release of a partial write fills its gaps from the content cache only. When the
cache does not hold the base, the queued revision stays incomplete until the drain fills it from
Drive, and a write open over an incomplete revision was refused. B123, B157, B169 and B170 each
closed one way the cache could miss the base. Any other miss, such as a file never read here,
still failed the next write open for the length of the drain debounce.

**Fix.** A write open over an incomplete queued revision copies the blob and fills its gaps from
the remote base with `Core::fill_gaps`, as the drain does before an upload. The open fails only
when that fill fails, for example offline.

**Test:** `a_partial_write_over_bytes_never_read_takes_another_write_at_once` in `sim/daemon.rs`.
Without the fix the second write fails with `EIO`.

---

### B203 — `pdfs unlock` leaves a running daemon a spent refresh token

**Status:** Fixed, not verified live
**Found:** 2026-10-09, reading the code for issue #35 after the B201 fix
**Where:** `crates/pdfs-core/src/auth.rs`, `stored_session_is_newer`; `crates/pdfs-fuse/src/link.rs`,
`Core::mark_session_expired`; `crates/pdfs-fuse/src/mount.rs`; `crates/pdfs-cli/src/main.rs`,
`cmd_daemon`

**Repro:** With the daemon running, run `pdfs unlock` while the stored access token has expired.
Unlock resumes the same session, refreshes it and stores the new tokens. The daemon still holds
the old refresh token. If it refreshes before unlock restarts it, Proton refuses the spent token,
and since B202 the mount reports the session expired, although the keyring holds a live one.

**Cause.** Two processes ran the same session, and only one of them could hold its live refresh
token. B201 stopped the daemon from writing its spent token over the live one, but nothing made the
daemon pick up the live one.

**Fix.** Before a refused session counts as expired, `auth::stored_session_is_newer` compares the
keyring with what this process last stored. When the keyring holds a newer rotation of the same
session, or another login, the mount ends with `MountOutcome::ResumeStored`, and the daemon mounts
again at once from the keyring. At startup the same check turns the refusal into a mount error,
which the daemon retries. A rotation that another process already wrote into the blob is now
taken as this session's, so the daemon keeps writing its later rotations.

**Test:** `auth::tests::a_session_rotated_by_another_process_is_newer_in_the_keyring` and
`auth::tests::a_rotation_already_in_the_blob_is_taken`.

---

### B202 — A refused session shows as offline forever, and nothing says to sign in again

**Status:** Fixed, not verified live
**See also:** B267. Other errors at a start from a warm cache still mount as offline.
**Found:** 2026-10-09, issue #35: the tray and `pdfs diagnose` said "offline, 3 queued", and
diagnose also said "keyring session: ok", while every call in the log failed with
`InvalidRefreshToken (http 400)`. `pdfs sync now` and restarting the service changed nothing.
**Where:** `crates/pdfs-fuse/src/link.rs`, `Core::lost_link` and `Core::probe_until_online`;
`crates/pdfs-fuse/src/mount.rs`, `fetch_or_recall_root`; `crates/pdfs-fuse/src/background.rs`;
`crates/pdfs-core/src/control.rs`, `Response::Status`; the tray, the app's status, `pdfs status`
and `pdfs diagnose`

**Repro:** Make the stored refresh token invalid (B201 is one way), then start the daemon. It
mounts from the cache and says offline; the probe retries every 30 s, then every 5 minutes, and
logs the refusal only at debug. A daemon that started online and loses its session later does not
even go offline: its failures show up as EIO and drain backoff.

**Cause.** Every failure to fetch the root at startup counted as offline, and nothing told a
refused session apart from a lost connection. No status field could carry it, so no front end
could say it.

**Fix.** `pdfs_core::error::session_revoked` names the errors only a new login fixes:
`InvalidRefreshToken`, `AccountDeleted`, `AccountDisabled`. When the root fetch, the probe, the
drain, an event poll, the event seed or the photos root sees one, the mount goes offline with
`session_expired` set, logs one warning naming `pdfs login`, and stops probing and retrying.
Cached files stay readable and changes stay queued for the daemon the next login starts.
`Response::Status` carries `session_expired`. The tray shows "Session expired — sign in again"
with **Sign In Again…**, which opens the app's sign-in page; the app's status and Sync card say the
same, with a **Sign In Again** button. `pdfs status` and `pdfs diagnose` report it, the latter as
a FAIL. A refused session is not recorded as a sync issue of the op that ran into it.

**Test:** `error::tests::only_a_refused_refresh_or_a_closed_account_revokes_the_session`, the
tray's `tests::a_refused_session_outranks_everything_else` and
`tests::a_daemon_that_does_not_say_has_a_live_session`.

---

### B469 — The search hits give way to the folder while the query stays

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading My files
**Where:** `reload_listing`, `toggle_pin` and `run_bulk_pin` in `crates/pdfs-gui/src/app/pages/browser.rs`

**Repro:** Search in My files, and open a hit, or make one available offline. When that is done, the page shows the folder it
was in before the search, with the query still in the box. The end of any transfer does the same.

**Cause.** These read the folder again, whatever was on screen. A search that was run again also started over, without the
selection and from its first hit.

**Fix.** They read again what is shown. The same search in the same folder is a refresh, as it is for a folder: the hits, the
selection and the place stay.

**Test:** Looked at in the running app, against `demo_daemon`: the end of a transfer replaced the eight hits with the folder
before, and leaves them and the selected one after.

---

### B201 — After signing in again, the old daemon puts its spent tokens back

**Status:** Fixed, not verified live
**Found:** 2026-10-09, reading the code for issue #35, where every call failed with
`InvalidRefreshToken` and signing in again did not obviously help.
**Where:** `crates/pdfs-core/src/auth.rs`, `persist`, `register_refresh_handler`, `unlock` and
`migrate_legacy`; `crates/pdfs-cli/src/main.rs`, `cmd_daemon`

**Repro:** With the daemon running, run `pdfs login`. It stores the new session and restarts the
unit. The old daemon's stop runs `auth::persist`, which wrote its own access and refresh tokens
into the blob, now the new session's. The new daemon starts with a refresh token of another
session, and the first refresh fails with `InvalidRefreshToken`. `pdfs unlock` had the same
shape: its session could rotate the tokens, and the restarted daemon's stop put the spent refresh
token back. `unlock` and `migrate_legacy` could do it themselves, writing a copy of the blob read
before verifying the mailbox password, which may have rotated the tokens.

**Cause.** Proton refresh tokens are single-use. `store_tokens` loaded whatever blob was stored
and replaced its tokens, without checking that the blob was still this session's.

**Fix.** Each session writes its rotations through a `TokenSink`. It writes only into a blob with
its session id that still holds the refresh token the session last left there; a blob that moved
on, to a new login or to another session's rotation, is left alone. The stop no longer writes the
session's tokens, only a rotation the keyring refused when it happened. `unlock` and
`migrate_legacy` read the blob again after verifying. A failed final write is an error in the log,
not a debug line claiming there was nothing to save.

**Test:** `auth::tests::tokens_of_another_session_are_not_written`,
`auth::tests::tokens_are_not_written_over_a_newer_rotation_of_the_same_session`,
`auth::tests::a_sink_keeps_writing_its_own_rotations_and_stops_at_a_new_login`.

---

### B200 — Offline with changes queued, the daemon keeps several cores busy

**Status:** Fixed, not verified live
**Found:** 2026-10-09, issue #35: "offline, 3 queued", and systemd counted 17 minutes of CPU in
2 m 16 s of wall time, 10 hours over a longer run.
**Where:** `crates/pdfs-fuse/src/drain.rs`, `Core::run_pending_drain` and `idle_wait`;
`crates/pdfs-core/src/db/ops.rs`, `Db::earliest_due_at`

**Repro:** Queue a write, then cut the link (`nmcli networking off`). `pidstat -t -p $(pgrep -x
pdfs) 5` shows the drain threads using most of several cores for as long as the outage lasts.

**Cause.** Offline, a drain worker claims nothing, and then sleeps until the earliest queued op
falls due. Every queued op was due already, and with no attempts nothing moves its
`next_attempt_at`, so the sleep was zero. All 16 workers ran a query on every pass, the primary
one its idle chores as well. The same spin happened online when a due op sat behind a claimed op
on the same node, such as a rename queued behind a long upload: `earliest_due_at` counted it,
`claim_next_due_op` skipped it.

**Fix.** A worker that claims nothing, offline or paused, sleeps the full idle poll; a reconnect
or a resume wakes it. `earliest_due_at` now uses the claim's own exclusions, one SQL fragment for
both.

**Test:** `drain::tests::an_offline_worker_waits_the_idle_poll_for_a_past_due_op`,
`db::tests::earliest_due_at_skips_an_op_held_behind_a_claimed_one`.

---

### B470 — Files that could not be kept offline are not mentioned when others could

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading My files
**Where:** `run_bulk_pin` in `crates/pdfs-gui/src/app/pages/browser.rs`

**Repro:** Select three files and choose Available offline, and have one of them refused. The app says that two files are now
available offline, and nothing about the third.

**Cause.** The error was shown only when no file at all was changed.

**Fix.** It is always shown, and the number of files that were changed after it.

**Test:** Looked at in the running app, against `demo_daemon` refusing one of three files.

---

### B199 — A stopped share stays on the Shared by me page for minutes

**Status:** Fixed (unverified)
**Found:** 2026-10-09, reported from the app: after **Stop Sharing**, the row stayed, and an
older share showed with no people and no link.
**Where:** `crates/pdfs-fuse/src/sharing.rs`, `Core::stop_sharing_for_uid` and
`Core::list_shared_by_me`; `crates/pdfs-gui/src/app/pages/shared_by_me.rs`, `prompt_stop_sharing`

**Repro:** Share a folder with a person, then choose **Stop Sharing…** on the Shared by me page.
The row stays, now with "—" for people and link, until a reload some minutes later.

**Cause.** The Rust SDK had no call that deletes a share. Stop Sharing removes the public link, the
invitations and the members one by one, and leaves an empty share behind. Drive deletes an empty
share on its own, but only after a while, and until then `GET v2/volumes/{vid}/shares` still lists
it. The JS SDK ends `unshareNode` with `DELETE drive/shares/{shareId}?Force=1` for exactly this
reason.

**Fix.** The daemon leaves a share with no member, no invitation and no link out of the Shared by
me listing, unless one of those lookups failed. The app also drops a stopped item from the page as
soon as the request succeeds, before the confirming reload. Since proton-drive-rs 0.15.3,
`stop_sharing` deletes the share with `unshare_node` (`DELETE shares/{sid}?Force=1`), members,
invitations and link included, as the JS SDK does. Only if that fails does it remove the entries
one by one, so the public link still comes down.

**Test:** none automated; the listing needs a live account. On 2026-12-15, against a test
account, through the SDK: a folder whose public link was removed was still listed as shared
right after, and one stopped with `unshare_node` was not. The daemon's own path was not driven
live.

---

### B198 — Switching to online-only deletes local files that never reached Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-08, reading the switch while fixing B196.
**Where:** `crates/pdfs-fuse/src/devices.rs`, `Core::apply_sync_folder_mode`;
`crates/pdfs-fuse/src/sync.rs`, `mirror_tree_unsynced`

**Repro:** Mirror a project folder with a `.git/` in it, then switch it to **Online only**.
`.git/` is gone from the disk and was never on Drive.

**Cause.** The switch evicts the whole local tree once the folder is `idle`. `idle` only says the
last pass applied everything it tried, and a pass never tries an ignored path (`.git/` is ignored
by default), a symlink, or a folder it cannot read (B196). It also defers a file that is open for
writing without leaving `idle`, and a file can change after the pass ends. The eviction deleted
all of those.

**Fix.** Before the mode is written and anything is evicted, the switch walks the folder against
the baseline, as a move out of a mirror folder already does, and refuses when something is only on
this disk. The message names the path; an ignored one is called excluded from sync. A tracked file
deleted here but not yet on Drive also refuses. An ignored one does not, since its baseline row
stays for good and would hold the switch forever.

**Test:** unit tests `a_fully_synced_mirror_folder_may_go_online_only`,
`an_ignored_folder_only_this_disk_has_holds_the_switch_back`,
`a_deleted_ignored_path_does_not_hold_the_switch_back`,
`an_edit_after_the_last_pass_holds_the_switch_back`, `a_new_file_at_the_root_holds_the_switch_back`,
`an_unreadable_folder_holds_the_switch_back` and `a_symlink_holds_the_switch_back`. The switch
itself has not been driven against a live account.

---

### B471 — A new sort order does nothing to search hits

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading My files
**Where:** `set_files_view` in `crates/pdfs-gui/src/app/pages/browser.rs`

**Repro:** Search in My files, and choose another order in the view menu. The hits stay as they were until the next search.

**Cause.** The rows were sorted again only for a folder, whose listing is kept.

**Fix.** The search is run again, and its hits are sorted on the way in.

**Test:** Looked at in the running app, against `demo_daemon`, with the order turned round.

---

### B197 — Switching to online-only trashes synced files that became ignored

**Status:** Fixed (unverified).
**Found:** 2026-10-08, reading the push pass while fixing B196.
**Where:** `crates/pdfs-fuse/src/sync.rs`, `Core::push_pass`; `crates/pdfs-fuse/src/sync/planner.rs`,
`local_deletions`

**Repro:** Mirror a folder until `build/` is on Drive, add `build/` to `.pdfsignore`, then switch
the folder to **Online only**. `build/` goes to the Drive trash, and the switch then deletes the
local copy.

**Cause.** The push pass that runs before the switch read its deletions as "in the baseline, not in
the local walk". The walk skips ignored paths, so every synced path that later became ignored read
as deleted. A full pass does not do this: it drops ignored paths from classification, which is
what the user guide promises ("Ignoring never deletes anything").

**Fix.** The push pass reads its deletions from the same filtered baseline the wipe guard checks:
without ignored paths, and without paths the scan could not read (B196).

**Test:** unit tests `a_push_pass_never_reads_an_ignored_path_as_deleted` and
`local_deletions_come_out_shallowest_first`.

---

### B196 — One unreadable folder stops the whole synced folder from syncing

**Status:** Fixed (unverified). The reporter has not run the fix yet.
**Found:** 2026-10-08, [#33](https://github.com/narrrl/proton-drive-linux/issues/33). A synced
`~/Documents` held a restic cache a Docker container had created, which the user may not read.
Every pass failed with `Couldn't sync Documents: read …/restic/cache/…/snapshots: Permission
denied`, and nothing else in `Documents` synced.
**Where:** `crates/pdfs-fuse/src/sync.rs`, `walk_local_tree`; `crates/pdfs-fuse/src/sync/planner.rs`,
`Unscanned`

**Repro:** In a mirror folder, `sudo mkdir locked && sudo chmod 700 locked`, then sync.

**Cause.** B55 made every scan failure fatal to the pass, because a path left out of the scan read
as a local deletion and was trashed on Drive. That was safe, but a folder the user may not read is
not transient: the pass failed on every poll, for good. The same held for a file deleted between
the listing and its `stat`, which a busy folder hits now and then, and for a name that is not UTF-8.

**Fix.** The scan leaves such a path out and records it, and the pass drops everything under it
from classification, the wipe guard and the push pass's deletions, as it already did for ignored
paths. A left-out path is then neither deleted on Drive nor downloaded into. A folder that lists
but does not allow `stat` is left out whole. An unreadable or absent root, and every other I/O
error, still fails the pass. The activity feed names the unreadable paths once each time the set
changes, and the folder stays `idle`. Adding the folder to `.pdfsignore` was already a workaround
and still silences the report.

**Test:** unit tests `an_unreadable_subdirectory_is_left_out_and_the_rest_scans`,
`a_listable_but_unsearchable_folder_is_left_out_whole`,
`a_path_the_scan_left_out_is_never_a_local_deletion`,
`unscanned_covers_a_path_and_what_is_under_it_but_not_its_siblings` and
`a_non_utf8_name_is_left_out_and_reported`. `an_unreadable_root_fails_the_scan` and
`an_absent_root_fails_the_scan` still hold.

---

### B195 — The app crashes when Proton asks for a CAPTCHA on secureblue

**Status:** Fixed (unverified). On 2026-10-08 the reporter confirmed that the app survives, but
the CAPTCHA still could not be solved; the browser fallback below has not run on secureblue yet.
**Found:** 2026-10-07, [#29](https://github.com/narrrl/proton-drive-linux/issues/29). On
secureblue 44 (a hardened Fedora Atomic), `pdfs-app` aborted a few seconds after the sign-in, with
`bwrap: Can't get type of source /run/systemd/journal/socket: Permission denied` and
`Failed to fully launch dbus-proxy`.
**Where:** `crates/pdfs-gui/src/app/pages/verify.rs`, `crates/pdfs-gui/src/app/pages/login.rs`,
`crates/pdfs-core/src/auth.rs`, `crates/pdfs-cli/src/main.rs`

**Repro:** Sign in on secureblue from a network Proton asks a CAPTCHA for, such as a VPN.

**Cause.** The CAPTCHA page runs in a WebKitGTK view (B8). Before it loads anything, WebKit starts
its sandbox: bubblewrap, with the journal socket bound in, and `xdg-dbus-proxy`. secureblue keeps
bubblewrap from the socket, the proxy does not start, and WebKit ends its process with `g_error`.
WebKit binds the socket with `--ro-bind-try`, but bubblewrap skips only a missing path, not one it
may not read, and WebKit has no switch to leave the socket out.
The view was in the app's own process, so the whole app went down, and nothing in our code can
catch that.

**Fix.** The view runs in a child, `pdfs-app --human-verification`, that reads the URL on stdin
and prints the token on stdout. A child that exits without a token after a crash or a non-zero
status no longer ends the sign-in: the app offers the page in the user's own browser, as Proton
Mail Bridge does. The tab cannot post the token back, so the user says when they are done, and the
retry carries the challenge token, typed with every offered method. `pdfs login` takes the same
path. The sandbox is not switched off by the app: users choose a hardened system for that
isolation. TROUBLESHOOTING.md keeps the one-time workaround as a last resort.

**Test:** unit tests `a_window_that_died_fails`, `a_window_closed_without_a_token_cancels`,
`a_token_counts_even_if_the_window_died_after_it`, `the_token_is_found_among_other_output`,
`the_browser_gets_the_full_verification_page` and
`a_browser_verification_retries_with_the_challenge_token`. The browser retry has not run against a
live challenge: Proton only asks for one from a network it distrusts.
On 2026-10-08 the child ran under real WebKit on Arch against a local page that posts a completion,
and handed back its token.

---

### B194 — On a fresh install the tray exits and the Takeout page cannot remember its archives

**Status:** Fixed.
**Found:** 2026-10-07, in the log of [#29](https://github.com/narrrl/proton-drive-linux/issues/29):
`failed to bind tray single-instance socket: No such file or directory` and
`cannot remember staged Takeout archives: No such file or directory`.
**Where:** `crates/pdfs-gui/src/main.rs`, `build_window` in `crates/pdfs-gui/src/app/main.rs`

**Repro:** Start `pdfs-app` with no `~/.local/state/proton-drive-linux`, as on a fresh install. The
tray is gone, and staging a Takeout archive logs the warning.

**Cause.** Both write to the state directory, and only the daemon and the CLI made it
(`AppDirs::ensure`). The app starts the tray before the first sign-in, so before the daemon has
ever run.

**Fix.** `pdfs-tray` and `pdfs-app` call `AppDirs::ensure` at start, which also makes the
directories owner-only (B6).

**Verified:** 2026-10-08, `pdfs-tray` with `XDG_STATE_HOME`, `XDG_CONFIG_HOME` and
`XDG_CACHE_HOME` pointing at an empty directory. It exited with the error before the fix, and
afterwards ran with `tray.sock` in a `0700` state directory.

---

### B472 — A search hit in a folder kept offline offers to be made online only

**Status:** Fixed (unverified)
**Found:** 2026-12-30, reading My files
**Where:** `Search` in `crates/pdfs-vfs/src/search.rs`, `repaint_search` in `crates/pdfs-gui/src/app/pages/browser.rs`

**Repro:** Make a folder available offline, search in My files for a file in it, and turn Available offline off for the hit.
It is refused: a folder above it is kept offline. In the folder itself the switch is locked, and says why.

**Cause.** A folder listing says of each file whether it is kept through a folder above it. A search hit did not, and the app
took it as no.

**Fix.** The daemon says it of hits too, and the app shows it as it does in a folder. An older app or daemon works as before.

**Test:** `sim::daemon::tests::a_pinned_folder_keeps_every_file_under_it_until_it_is_unpinned` searches for the files as
well.

---

### B193 — Deleting a file whose create failed can trash a file of the user's on Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 1436c5f (`one_client_on_a_flaky_link` seed 6;
no replay reproduced it). A file renamed over `y/y/d`, then emptied, was gone from Drive and
from the local database, with nothing queued. The run kept no log. The path below explains it,
and the test reproduces that path every time.

**Where:** `Core::withdrawn_twin_in` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A delete turns a create that was sent into a trash of what it may have made, under a
name it was sent with (B151, B184). The drain looks there for a node made in the last two
minutes that holds bytes the create sent, or none. It did not leave out a node in the tree, so
an empty file of the user's renamed to that name matched, and was trashed. A create's own search
for its twin (`Core::adoptable_twin`) already left such a node out, and nodes this mount trashed
(B162).

**Fix.** The trash's search leaves out the same nodes. A file a lost answer made that a listing
has since put in the tree stays on Drive, where the user can see and delete it.

**Test:** simulation test `a_withdrawn_create_leaves_the_file_renamed_to_the_name_it_was_sent_under`
(failed before the fix: Drive was empty).

---

### B192 — A new file closed empty reaches Drive only half a minute later

**Status:** Fixed.
**Found:** 2026-10-05, while writing the test for B193. An empty file made on an idle mount was
still queued 30 s later.

**Where:** `Core::queue_revision` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** Queueing a file's create does not wake the drain: its bytes ride on the create, and
the release that attaches them wakes it (B160). A file closed without a write (`touch`, `: > f`)
attaches nothing, so its create waited for the workers' 30 s idle poll.

**Fix.** Closing a clean handle of a file whose create is queued wakes the drain.

**Test:** simulation test `a_file_made_empty_while_the_drain_is_idle_reaches_drive_at_once`
(failed before the fix: the file was still queued after 10 s).

---

### B191 — A file deleted after its create failed and was written again can stay on Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 1436c5f (`one_client_on_a_flaky_link` seed 11,
one replay in six). A create of `a.txt` got no answer, though Drive had made the file. The file
was written again, renamed twice and deleted. Drive kept `a.txt`, and nothing was queued.

**Where:** `drop_doomed_ops` in `crates/pdfs-core/src/db/ops.rs`.

**Cause.** A delete turns a create that was sent into a trash of what it may have made (B151).
Whether it was sent was read from its attempts and its claim. A write after the failure attaches
its bytes to the create and clears the attempts, so that the retry goes out at once
(`Db::attach_blob_to_create`). The delete then took the create for one never sent, and dropped
it whole.

**Fix.** A create with a target recorded (`sent_to`, B184) counts as sent as well. Test
`a_create_rewritten_after_it_failed_still_leaves_a_trash_when_deleted` in
`crates/pdfs-core/src/db/tests.rs`.

---

### B190 — A file saved just before the daemon stops can keep its old content on Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 2baad67 (`one_client_on_a_flaky_link` seed 9,
about one run in three). A client wrote a 32-byte file and closed it, and the daemon was
restarted at once. Drive held the file empty, and nothing was queued.

**Where:** the stop in `crates/pdfs-fuse/src/mount.rs`, and `Core::queue_unreleased_writes` in
`crates/pdfs-fuse/src/lib.rs`.

**Cause.** `close(2)` returns before the kernel sends `release`, and the release is what queues
a handle's bytes. The stop aborts the FUSE connection so that the unmount cannot hang, and the
abort drops the requests the kernel still has queued. A release among them never reached the
daemon. The file's create went out with what it held before the write, and the bytes went with
the handle's scratch file. A handle a program still held open at the stop lost what it had
written in the same way.

**Fix.** Once every session has ended, the stop queues each write handle the kernel never
released, as its release would have. Test `a_stop_keeps_what_a_handle_wrote_before_its_release`
in `crates/pdfs-fuse/src/sim/daemon.rs`.

---

### B474 — A role change that Drive refuses stays on screen as if it was made

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the Share dialog
**Where:** `share_dialog_op` in `crates/pdfs-gui/src/app/widgets/share_dialog.rs`

**Repro:** Change somebody from Editor to Viewer in the Share dialog, and have Drive refuse it. An error is shown for a
moment, and the role stays at Viewer. That person can still edit.

**Cause.** The list was read again only when the daemon did not answer at all, not when it answered with an error.

**Fix.** It is read again after any failure. The rows then show what Drive has, also after invitations of which only some
were sent.

**Test:** Looked at in the running app, against `demo_daemon` refusing the change: the role stayed at Viewer before, and goes
back to Editor after.

---

### B189 — A change that failed on a short outage waits out its retry long after the link is back

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 2baad67 (`three_clients_one_writer_each`
seed 6, every replay). A client's link was down for 0.3 s, during which it made a folder and a
file. Their uploads failed once, and 4 s after the link came back they were still queued.

**Where:** the failure path of `Core::run_pending_drain` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** Every syscall and the event poll take the mount offline when Drive does not answer,
and the probe that brings it back makes every backed-off op due at once. The drain was the one
caller that did not. An outage that only the drain met left the mount online, so nothing probed
for the link's return, and the ops sat out a backoff that doubles with each failure, up to five
minutes.

**Fix.** A drain attempt that cannot reach Drive takes the mount offline like any other call.
Test `a_write_that_failed_on_a_short_outage_goes_out_soon_after_the_link_returns` in
`crates/pdfs-fuse/src/sim/daemon.rs`.

---

### B188 — A restart can leave a queued write retrying forever on a file deleted while open

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 2baad67 (`three_clients_one_writer_each`
seed 12). With its link down, a client overwrote a file, deleted it while open, appended to it
and restarted. After the restart a revision of the deleted file retried on "No such file or
directory" until the run gave up.

**Where:** `Core::reconcile_staging` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** Since B186's fix, the queued trash of an open file keeps the staged bytes the handle
reads, and the trash's landing removes them. A restart in between forgets which handle the bytes
were kept for. The scan at mount found them owned by no op and queued them again as a revision of
the node. The trash, queued first, landed and removed the bytes, and the revision kept retrying on
a blob that was gone. B186's fix brought this in, so no release has it.

**Fix.** The scan at mount discards staged bytes whose node has a queued trash, as the trash would
have. Test `a_restart_does_not_bring_back_the_write_of_a_file_deleted_while_open` in
`crates/pdfs-fuse/src/sim/daemon.rs`.

---

### B475 — Closed Share and Versions dialogs stay in memory

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the dialogs
**Where:** `open_share_dialog_over` and `link_settings_row` in `crates/pdfs-gui/src/app/widgets/share_dialog.rs`, `repaint_versions` in `versions_dialog.rs`

**Repro:** Open and close the Share dialog, or the Versions dialog, many times and watch the app's memory.

**Cause.** What B241 fixed in part. The invite button and the address field held each other, and the first holds the state of
the dialog. So did the button that saves the link settings and the row it is in. The Versions dialog's rows held its state,
which holds them.

**Fix.** One side of each pair holds the other weakly. The Versions dialog also says that it is loading, and that the
versions could not be read. It was empty then.

**Test:** Looked at in the running app, with weak handles to the state: of two dialogs of each kind, opened and closed, all
four were alive before, and none is after.

---

### B187 — An uploaded file can leave a copy of itself in the cache until the next start

**Status:** Fixed (unverified).
**Found:** 2026-10-05, writing the test for B186: after its file was deleted, the cache still
held a `.tmp` file with its bytes.

**Where:** `ContentCache::store_file` in `crates/pdfs-core/src/cache.rs`.

**Cause.** The cache adopts an uploaded file by linking its staged bytes to a temp name and
renaming that over the cached blob. A landed create and the revision after it can adopt the same
staged bytes. The temp name was then a second name of the cached blob, and a rename between two
names of one file does nothing. The temp file stayed, outside the cache's budget, until the next
start swept it, even after the file was evicted or deleted.

**Fix.** The temp name is removed after the rename. Test
`store_file_twice_from_the_same_blob_leaves_no_temp_file` in `crates/pdfs-core/src/cache.rs`.

---

### B186 — A file deleted offline while open fails a partial write with "Input/output error"

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 3073052 (`three_clients_one_writer_each`
seed 4; it fails on da013c2 too). With its link down, a client opened a file it had uploaded,
deleted it, and appended to it. The append took 30 s and failed with `EIO`.

**Where:** `Core::queue_trash` in `crates/pdfs-fuse/src/lib.rs` and `Core::drain_trash` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** A delete sent to Drive at once keeps what an open handle reads, its queued and cached
bytes, until the final close (B106). A delete queued, as local-first and offline do, dropped
them at once. A partial write fills its gaps from those bytes, so it had to download the file,
and offline it could not.

**Fix.** A queued delete of an open file keeps them as well. The final close lets go of them
once the delete has landed, and the delete landing lets go of them once the file is closed.
Sim test `a_file_deleted_offline_while_open_still_reads_and_takes_writes`.

---

### B185 — A new file written again just as it starts uploading waits out a retry

**Status:** Fixed (unverified).
**Found:** 2026-10-05, in the confirmation run on 3073052 (`one_client_on_a_good_link` seed 6,
then `one_client_deleting_files_as_they_upload` seed 4). The queues did not drain in time: a
create had failed with "No such file or directory" and was backing off.

**Where:** `Db::retry_if_retargeted` in `crates/pdfs-core/src/db/ops.rs`, called from the drain
in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A write to a file whose create is queued attaches a new blob to the create and
discards the old one at once. An attempt that had claimed the create but not yet opened the old
blob failed on a file that was gone, and backed off as if Drive had refused it. The new blob was
ready, but the create waited out the backoff.

**Fix.** A failed create whose blob was replaced while it ran is due again at once, the way one
renamed while it ran already was. Test `renaming_a_backing_off_create_makes_it_due` in
`crates/pdfs-core/src/db/tests.rs`.

---

### B184 — A file renamed after its create lost its answer stays on Drive under its old name

**Status:** Fixed (unverified).
**Found:** 2026-10-05, replaying `one_client_on_a_flaky_link` seed 11 with the B183 fix. `a.txt`'s
create reached Drive and lost its answer. The file was then rewritten, renamed to `b.txt` and
then `d`, and deleted. Drive kept `a.txt` with the bytes the create had sent.

**Where:** `Core::withdrawn_twin` and `Core::create_local_node` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** A rename while a create waits rewrites the op's parent and name, but the node a lost
answer left stays where the create was sent. The trash a delete made of the create, and the
create's retry, looked for that node under the op's last name only. The trash found nothing
and left the file on Drive. The retry made a second file under the new name, so Drive had both.

**Fix.** Each attempt records the parent and name it is sent under on the op's row, in a new
`pending_op.sent_to` column (schema 42). The trash looks for its node under each of them. A
retry first adopts a node an earlier attempt made under another name, and the rename to the
current name follows it. Sim tests `a_file_renamed_after_its_create_lost_its_answer_lands_once`
and `a_file_renamed_and_deleted_after_its_create_lost_its_answer_leaves_nothing`, and
`what_a_create_sent_outlives_a_newer_blob_its_trash_and_a_restart` in
`crates/pdfs-core/src/db/tests.rs`.

---

### B183 — A file deleted after a restart stays on Drive when its create lost its answer

**Status:** Fixed (unverified).
**Found:** 2026-10-05, by the known-bug confirmation run (`PDFS_SIM_KNOWN=fail`) on da013c2:
`one_client_on_a_flaky_link` seed 11 failed every replay. `d` was made, written again while
its create was on the wire, and deleted after several restarts. Drive kept a `d` with the bytes
the create had sent, and the next file renamed to `d` landed as `d (sync-conflict …)`.

**Where:** `Core::withdrawn_twin` and `Core::adoptable_twin` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** The trash a delete makes of a create that was sent looks for a node Drive made with
the bytes the create sent (B151). Those were kept in memory only (B156). After a restart the
trash knew only the blob the op held last, which a later write had replaced. It found no node of
its own and left the file on Drive. A create retried after a restart had the same gap and forked
a conflict copy.

**Fix.** Each attempt records the SHA-1 of the blob it sends on the op's row, in a new
`pending_op.sent_sha1` column (schema 42). The row keeps it through a newer blob, through the
turn into a trash and across restarts. The in-memory map is gone. Tests
`what_a_create_sent_outlives_a_newer_blob_its_trash_and_a_restart` in
`crates/pdfs-core/src/db/tests.rs`, and sim test
`a_file_deleted_after_a_restart_leaves_drive_with_what_its_create_sent`.

---

### B182 — A write after a restart over a create never read back lands as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-10-05, by the known-bug confirmation run on da013c2:
`one_client_on_a_flaky_link` seed 6 failed two of three replays. `y/x/c.bin`'s create landed and
the link went down before it was read back. The daemon restarted, and a write to the file landed
as `c (sync-conflict …).bin`, with Drive keeping the old bytes.

**Where:** `Core::finish_adoption` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A create that landed but was not read back is adopted before the next op for the
node is sent (B143). The node is remembered for that in memory, and a restart forgot it. The
tree then still had the file as it was made here, with no revision of Drive's, and a write was
based on that. The drain found Drive's revision in its way and took it for someone else's.

**Fix.** A queued write over a file the tree holds without a revision id is adopted first, as
B143 does, after a restart too. Sim test
`a_write_after_a_restart_over_a_create_never_read_back_is_not_a_conflict`.

---

### B181 — The app shows a queued edit kept as a conflict copy in English

**Status:** Fixed.
**Found:** 2026-10-05, checking that every name collision and conflict the drain resolves is
reported (sync issues, `docs/ARCHITECTURE.md` §5). Each one is in the activity log, and the app words
each in the user's language but one.

**Where:** `detail_label` in `crates/pdfs-gui/src/app/pages/activity_text.rs`; the daemon
writes the entry in `Core::keep_as_conflict_copy` and `Core::abandon_to_staging`
(`crates/pdfs-fuse/src/drain.rs`).

**Cause.** A queued edit whose file was changed, trashed or removed on Drive meanwhile is
uploaded as a conflict copy, or kept in staging when it cannot be. The entry's detail is the
reason followed by "; local changes uploaded as {copy}" or "; local changes kept at {path}".
The app knew neither shape, so it showed the detail as the daemon wrote it, in English: "The
remote revision changed under the queued write (based on revision …); local changes uploaded
as …".

**Fix.** The app reads both shapes and the three reasons the daemon gives, and says each as
one sentence: "It was changed on Proton Drive, so your changes were uploaded as {name}". A
reason it does not know still gets a sentence without the why. Translated in every catalog.

**Test:** `an_edit_kept_as_a_copy_says_why_in_words` in
`crates/pdfs-gui/src/app/pages/activity_text.rs`.

---

### B180 — A stop waits 10 s for a drain worker that slept through it

**Status:** Fixed.
**Found:** 2026-10-04, by the simulation suite on 0f3c06f: `a_stop_ends_a_mirror_pass_after_the_uploads_it_is_sending`
found "background workers did not finish in time" in the log, left there by two earlier tests
whose stops had given up on a drain worker. On its own,
`a_folder_made_again_while_the_old_one_is_trashed_is_a_new_folder` took 11 s instead of 2 s in
about one run in three.

**Where:** `Core::wait_for_drain_work` and `Core::wait_for_drain_work_or_due` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** The drain workers sleep on one flag and one condvar. A stop sets its flag, then
raises the wake-up and wakes them all, and the first worker to wake takes the wake-up. A worker
that was between its stop check and its sleep at that moment found no wake-up and slept its
timeout, up to 30 s. The stop gave up on it after 10 s and shut down around it. With 16 workers
since step 7 this was common.

**Fix.** A worker checks the stop under the wake-up's lock before it sleeps. The stop sets its
flag before it takes that lock, so a worker that finds it unset is asleep when the wake-up comes.

**Test:** `a_drain_worker_that_missed_the_stop_wake_up_does_not_sleep` in
`crates/pdfs-fuse/src/drain.rs`.

---

### B179 — A file read just as its create lands reads empty

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the account run on 378667f, on on-demand sync folders: the unusual
names case read `<angle>|pipe` back as 0 bytes instead of 12, and B70's completed download as 0
bytes instead of 147456. Both files had a write that landed during their create, which the
daemon queued as a revision.

**Where:** `Core::read_range` in `crates/pdfs-fuse/src/reads.rs`.

**Cause.** A read takes the file's uid from the tree and reads on a transfer worker. A file made
on the mount has its stand-in uid there until its create lands. When it lands, the queued write
moves to the uid Drive gave the file. A read that still asked by the stand-in found no write
queued under it, took the file for one created and never written, and returned nothing. The
read waits on the transfer lane, which a run keeps busy, so the window is not small.

**Fix.** A stand-in with no queued write is looked up by its local id. Once its create has
landed, the read goes on under the uid Drive gave it.

**Test:** `a_file_read_as_its_create_lands_has_its_bytes` in `crates/pdfs-fuse/src/sim/daemon.rs`.

---

### B178 — Trashing a folder while sync is paused keeps a create in it as a trash

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the account run on 378667f, on an on-demand sync folder: B116's
`pdfs rm b116` with sync paused left the create of `b116/sub/deeper/b116 held.bin` queued as
trash #16098.

**Where:** `Core::run_pending_drain` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** Trashing a folder drops the creates queued below it, but keeps a create that may
already be on the wire as a trash, for a node Drive may have made (B151). A claimed create
counts as such. A drain worker that woke while sync was paused or offline claimed the next due
op and only then saw it could not send it, and handed it back. The rename that lets a parked
create go wakes the workers, so a trash in that moment kept a create nothing had sent.

**Fix.** A worker checks that it is online and not paused before it claims anything.

**Test:** `a_paused_drain_claims_nothing` in `crates/pdfs-fuse/src/lib.rs`.

---

### B177 — A folder listed just as its create lands answers "Input/output error"

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the account run on 378667f, on an on-demand sync folder: B100's
`lstat` of `b100-copy/dir-0/sub-0/file-00.bin` failed with `EIO`. The daemon logged
`enumerate folder children failed folder_uid=local~163903 ... InvalidEncryptedIdFormat` 85 ms
before `dir-0`'s create landed.

**Where:** `Db::children_if_listed` and `Db::set_listed` in `crates/pdfs-core/src/db/nodes.rs`.

**Cause.** A folder made on the mount is marked as listed, so its listing comes from the
database and never from Drive, which has not heard of it. The flag was looked up by uid. In
B173's gap the row already has the uid Drive gave the folder and the tree still asks by the
stand-in, so the lookup found no row, and the listing went to Drive with the stand-in.

**Fix.** A stand-in finds its row by its local id, before and after its create lands.

**Test:** `a_stand_in_folder_stays_listed_once_its_create_has_landed` in
`crates/pdfs-core/src/db/tests.rs`.

---

### B176 — A write closed just as its file's create lands is dropped

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by `one_client_on_a_good_link` (seed 12) on 378667f, run three at a time
in a loop. A write at offset 6 to a file whose create was landing never reached Drive; Drive
ended with the file's first bytes and the later truncate only.

**Where:** `Core::queue_revision` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** A write handle closed on a file not yet on Drive first checks whether the create has
landed and, if so, follows it to the uid Drive gave it. It then checks that the create is still
queued; a file with neither was unlinked before it was created, and its write is dropped. A
create that landed between the two checks looked like that, and the write was dropped.

**Fix.** The landing removes the create op and gives the row its uid in one transaction. So a
missing create op is checked against the row, and a landed file's write is queued for its uid.

**Test:** `a_write_closed_as_its_create_lands_is_queued` in `crates/pdfs-fuse/src/lib.rs`.

---

### B175 — A file replaced by a rename just as its create lands stays on Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by `one_client_on_a_good_link` (seed 8) on 378667f, run three at a time
in a loop. `rename b.txt -> a.txt` replaced an `a.txt` whose create had landed a few
milliseconds before, and the next `rename a.txt -> d` moved the old `a.txt` on Drive. Drive
ended with the old bytes in `d` and the new ones still in `a.txt`, and the queue did not drain.

**Where:** `Core::remove_replaced` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** The same gap as B173, through `rename`. The replace found the old file under its
stand-in, found no op left to drop, and took it for a file Drive had never seen. So nothing
trashed it on Drive, and the tree took it back under its name once it got its uid.

**Fix.** As in B173: after dropping a stand-in's ops, the replace checks whether the node's row
has a real uid. If it has, the file is trashed on Drive like any other replaced file.

**Test:** `a_file_replaced_as_its_create_lands_is_trashed_on_drive` in
`crates/pdfs-fuse/src/sim/daemon.rs`.

---

### B174 — A file renamed just as its create lands is refused with "Permission denied"

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation suite on 378667f (`one_client_on_a_good_link`, seed 6):
`rename c.bin -> b.txt` answered `EACCES` right after a settle. Not reproduced in three replays.

**Where:** `Db::effective_node_access` in `crates/pdfs-core/src/db/share_access.rs`.

**Cause.** Every change on the mount first asks whether the node may be written, and a node
with no row is refused. When a create lands, its row takes the uid Drive gave it before the
tree does (B173's gap). A rename in between asked by the stand-in the tree still had, found no
row under it, and was refused.

**Fix.** A stand-in is looked up by its local id, so it finds its row before and after the
create lands. The lookup still left a gap while the create landed, closed by B306.

**Test:** `a_stand_in_keeps_its_access_once_its_create_has_landed` in
`crates/pdfs-core/src/db/tests.rs`.

---

### B173 — A file deleted just as its create lands stays on Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by `one_client_on_a_good_link` (seed 12) on d850265, run three at a time
in a loop: one of nine runs failed. A deleted `c.bin` was still on Drive with its old bytes,
and the next `c.bin` made on the mount landed as a conflict copy beside it.

**Where:** `trash_child` in `crates/pdfs-fuse/src/filesystem.rs`.

**Cause.** When a create lands, the drain retires its op and moves the node's row to the uid
Drive gave it, then gives the tree that uid. In between, it caches the uploaded bytes. A delete
in that gap still found the file under its stand-in, found no op left to drop, and took it for
a file Drive had never seen. So nothing trashed it on Drive.

**Fix.** After dropping a stand-in's ops, the delete checks whether the node's row has a real
uid. If it has, the create landed first, and the file is trashed on Drive like any other.

**Test:** `a_file_deleted_as_its_create_lands_is_trashed_on_drive` in
`crates/pdfs-fuse/src/sim/daemon.rs`, which holds the drain between the two steps.

---

### B172 — A file renamed while its upload is read back shows its old name

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by `one_client_on_a_good_link` (seed 8) on 2502af6, run three at a time
in a loop: two of nine runs failed. In one, a write to `f.txt` answered `ENOENT`; in the other,
a rename of `f.txt`. The mount showed the file as `a.txt` again.

**Where:** `refresh_after_upload` and `place_landed` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** `a.txt` was renamed to `f.txt` while its create was on the wire, with a write behind
it. The create landed, and its op became a revision with a rename queued after it. The upload
retires its op before it reads the node back, so the rename went out while Drive answered the
read-back, and that answer still had the old name. The drain asked whether a rename was queued
only after the answer came, found none, and put `a.txt` back into the tree. The create's
read-back already asks first (B161); the upload's did not.

**Fix.** The upload's read-back notes whether a rename is queued, and where the tree has the
file, before it asks Drive. The tree keeps the name and folder the user gave the file if a
rename was queued then or is now, or if the file moved meanwhile.

**Test:** `a_file_renamed_while_its_upload_is_read_back_keeps_its_new_name` in
`crates/pdfs-fuse/src/sim/daemon.rs`.

---

### B171 — A file deleted while its upload fails stays on Drive for the upload's backoff

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation suite (`one_client_on_a_good_link`, seed 9). The queue
did not drain within 4 s of the settle: it still held a trash of `b.txt` with one attempt and
the error "No such file or directory (os error 2)", due seconds later.

**Where:** `drop_doomed_ops` and `Db::record_op_failure` in `crates/pdfs-core/src/db/ops.rs`, and
the drain loop in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A file deleted after its create was sent keeps its op as a trash, in case the create
made the node and only its answer was lost (B151). The op kept the create's attempts, error and
backoff. The drain also recorded the failure of a create attempt still on the wire on the row,
which by then was the trash. Here the attempt failed because a write had replaced the blob it
was reading, and the trash waited out the create's backoff.

**Fix.** The trash starts with no attempts and is due at once, as a create that becomes a
revision already does. The drain records a failed attempt only if the op is still the kind it
ran as (`Db::record_attempt_failure`).

**Test:** `a_create_deleted_after_it_was_sent_leaves_a_trash_that_is_due_at_once` in
`crates/pdfs-core/src/db/tests.rs`.

---

### B170 — A write opened as an upload lands fails the next write with `EIO`

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by CI on 9bbc994 and by three parallel copies of
`one_client_on_a_good_link` (seed 4; seed 5 in the local suite). A write at an offset was
refused with `EIO`, and the daemon logged "refusing write over incomplete queued revision".
Just before, an open had retried with "queued revision changed while opening for write", and
the queued write it then made was incomplete.

**Where:** `serve_open` in `crates/pdfs-fuse/src/filesystem.rs`, and `Core::refresh_after_upload`
in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** When an upload lands, the drain caches its bytes under the node as Drive has it,
rebases the open write handles onto it, lets go of the blob, and then puts the node in the
tree. A write open in between found no blob to copy and took the base it had sampled at its
start: the mtime and size the tree had before the upload. The release of its partial write
filled the gaps from the cache under that key, found nothing, and queued an incomplete
revision, and a write open over one is refused (B123). Under load, the open retried because
of the landing and met that window.

**Fix.** From before the drain lets go of the blob until the tree has the node, the landing
node is kept aside. A write open with no queued revision takes its base from that node, or
else from the tree as it is when the handle goes in, not from its first sample.

**Test:** `a_write_opened_as_an_upload_lands_takes_the_landed_revision_as_its_base` in
`sim/daemon.rs` holds the drain in that window with the fake Drive's new `hold_next_landing`,
writes at an offset, and writes again after it. Without the fix the second write fails with
`EIO`.

---

### B169 — A stop lets a mirror pass go on until the runtime ends under it

**Status:** Fixed.
**Found:** 2026-10-04, in the journal of the account run on the working tree after B165. A
stop that came while a mirror pass was uploading logged "background workers did not finish in
time" for `pdfs-sync`, then "sync: task panicked … was cancelled" and a run of "no remote
parent" warnings: the pass had gone on to deeper folders while the stop waited for it, and the
runtime's end cancelled the uploads under it.

**Where:** `flush_batch`, `walk_remote` and `reconcile_pass` in `crates/pdfs-fuse/src/sync.rs`.

**Cause.** The mirror pass never asked whether the daemon was stopping. It sends its work a
level of folders at a time and went on to the next level after the stop, until the stop gave up
on it at its 10 s limit (B165).

**Fix.** Once the daemon is stopping, a batch starts none of its ops still waiting for their
turn, lets the ones already sending finish, and ends the pass. So do the remote walk and the
start of a pass. The folder keeps the state it had before the pass; the next start's pass picks
up from the baseline.

**Test:** `a_stop_ends_a_mirror_pass_after_the_uploads_it_is_sending` in `sim/daemon.rs` holds a
mirror upload, stops the daemon, then lets the upload through, and checks that the file in the
deeper folder was not sent and the stop did not run into its limit.

---

### B168 — A file removed with its folder while uploading is sent again, to the root

**Status:** Fixed.
**Found:** 2026-10-04, by the journal check of the account run on the working tree after B165:
"re-interned an authority missing from the local tree; retrying uid=local~151607". The wide
directory case removed its folder while three of its files were still on their way to Drive.
The folder's trash landed first, and Drive refused the three creates (422). The drain then
logged "parent folder is gone remotely; creating in the root instead" for each, and failed
only because the deleted files' bytes were gone. The trashes the deletes had queued then
found the folder missing from the tree and read it back from Drive.

**Where:** `create_local_node` and `resolve_unknown_authority` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** A delete of a file whose create is on the wire turns the create's op into a trash,
which later looks in the create's folder for a node the create may have made (B151). The
create's own failure path did not look at that: a create refused because its folder is gone
is re-homed in the root (for a folder trashed on another device), deleted file or not. And the
trash's access check asks about that folder, whose row the folder's own trash had removed, so
it read the trashed folder back into the cache, deferred, and only then found nothing to trash.

**Fix.** A create a delete withdrew is not re-homed. A withdrawn create's trash whose folder
is trashed or gone is done: Drive took the node it was looking for along with the folder. It
used to record a sync issue when the folder was gone for good.

**Test:** `a_file_removed_with_its_folder_while_uploading_stays_removed` in `sim/daemon.rs`
holds the file's create on its way to Drive until the folder's trash has landed, then checks
that nothing was sent to the root and the folder was not read back (each fails without its
half of the fix). `FakeClient::hold_next_create` is new for it.

---

### B167 — The mount takes seconds to come up on a large Drive

**Status:** Fixed.
**Found:** 2026-10-04, looking into the cleanup of the account run on the working tree after
B165, which found no control socket after the last daemon restart. Every start in that run
took 2 to 3 s from "mounting" to "hydrated metadata cache from db" (37,000 nodes), the one
before the cleanup 8.8 s. That was not the cleanup's failure: the socket is bound before the
hydrate, and a request made during it waits. The cleanup ran some 1.5 s after the restart,
before the new daemon got as far as binding it. `pdfs status` reports a daemon that is not
listening yet as not running, and the run's queue wait took that for an empty queue.

**Where:** `hydrate` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** The hydrate rebuilt the listing of every listed folder with a pass over all
entries: 4,600 listed folders times 37,000 entries. That took 1.7 s on an idle machine
(measured on a tree of that shape with entries of the real size), before the mount came up.

**Fix.** The listings are gathered in one pass over the entries (`listed_children`), which
takes 3 ms on the same tree.

**Test:** `hydrated_listings_hold_each_folders_live_children` in `lib.rs`: each listed folder
gets its live children, the root is not listed inside itself, and an unlisted folder gets no
listing.

---

### B166 — A folder drops or empties a file whose create lands while it is listed

**Status:** Fixed.
**Found:** 2026-10-04, by the account run on the working tree after B165 (a wide directory, on
My files and on on-demand pairing 1): "concurrent unlinks left the wrong entries". Every
create and all 64 trashes landed as they should, so the drain was right and the listing was
wrong. The run logs no names. The simulation lost files that were never unlinked. The same
run read `-starts-with-dash`, 17 bytes, back as 0 bytes on on-demand pairing 1, just as its
create landed, so B163's fix does not cover it.

**Where:** `list_children` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** A folder whose listing was dropped is listed from Drive, then overlaid with what
the queue still holds for it (B132). The queue was read after Drive answered. A create that
landed in between was in neither: Drive had taken the listing before the node existed, and
the queue had let go of it by the time it was read. The file was missing until the folder
was listed again. On Wi-Fi, with 16 workers landing creates while the event feed drops the
folder's listing, this happened in almost every run of the wide-directory case. When
Drive's listing already had the node, but from before its create was committed, the node had
no revision, and the file was listed at 0 bytes until its size was read again (the B163 state,
reached through a listing instead of the read-back).

**Fix.** The queued children are read before Drive is asked as well as after. A node queued
before and gone from the queue after has landed meanwhile, and is listed as the DB has it
now, under its name. One unlinked or moved away meanwhile is no longer a child of the folder
in the DB, so it stays out.

**Test:** `half_of_a_wide_folder_unlinked_at_once_leaves_the_other_half` in `sim/daemon.rs`
(failed 4 of 4 runs before the fix, passed 8 of 8 after), and
`a_listing_taken_before_a_create_commits_keeps_the_landed_file`, which holds Drive's answer to
the listing until the create has landed (the daemon listed the file at 0 bytes before the
fix).

---

### B165 — A stop waits on a stuck thread until systemd kills the daemon

**Status:** Fixed (unverified).
**See also:** B259. A pass still has no deadline while the daemon runs, and a stuck or dead
sync engine is not reported.
**Found:** 2026-10-04, by the account run on 2.10.0 (cleanup after on-demand pairing 2). The
daemon was stopped at 15:53:04 and logged "control socket closing", but never "sync engine
stopping" or "daemon stopping". systemd killed it 15 s later (`TimeoutStopSec`). The run's
cleanup then found no control socket, because the new daemon had not opened it yet, and left
its folders behind.

**Where:** `stop_workers` in `crates/pdfs-fuse/src/mount.rs`; `mount_once` in
`crates/pdfs-cli/src/main.rs`.

**Cause.** A stop joined every background thread and waited as long as each one took. Every
clean stop in the run logged the sync engine stopping just before the control socket
closed. This one did not, so the engine was busy. It was most likely in a mirror pass over the
run's mirror folder: that pass calls Drive with no deadline and does not check for a stop.
The thread is inferred from the log, not observed.

**Fix.** The stop waits up to 10 s for the background threads and the FUSE workers together,
then names any thread still running in a warning and exits. A queued op it cut off is sent
again on the next start, as after a kill. The runtime is shut down with a 2 s limit, so a
blocking task cannot hold the exit either. The pass itself still has no deadline (STATUS,
"Any time").

**Test:** `a_stop_names_the_workers_still_running_at_its_deadline` in `mount.rs`.

---

### B164 — A folder lists a new file twice while its create lands

**Status:** Fixed.
**Found:** 2026-10-04, by the account run on 2.10.0 ("a wide directory", on-demand pairing 2).
Eight threads wrote 128 files into a new folder, and the listing that followed held 129
entries. Each name was created on Drive once, and nothing was logged.

**Where:** `overlay_queued` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** A listing from Drive shows what is still queued for the folder over what Drive has
(B132). A create Drive has made but whose answer is still on its way, or which the drain is
still reading back, is in both: Drive lists it under its new uid, the queue under its stand-in.
That listing only happens when the folder's listing was dropped, and the feed's event for a
new file does that when it comes before the drain has noted the create as its own. Both were
listed under the same name.

The run logged nothing for the folder, so the event is inferred, not observed. It is the one
path found that lists a name twice.

**Fix.** A node queued in the folder holds its name there: Drive's node of the same name is
left out of the listing until the queued op lands.

**Test:** simulation test `a_create_drive_lists_before_it_is_read_back_is_listed_once` (failed
before the fix: the folder listed `c.bin` twice).

---

### B163 — A file read right after its create landed is empty

**Status:** Fixed.
**Found:** 2026-10-04, by the account run on 2.10.0 ("unusual but legal names", on-demand
pairing). The case wrote some twenty files into a new folder, listed it and read each back.
`-starts-with-dash` read 0 bytes for 17. Its create had landed with the bytes a moment before.
No revision was queued for it and nothing was logged.

**Where:** `Core::read_back` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** After a create, the drain reads the new node back and adopts that answer into the
tree. Drive can answer a read before it lists a node it has just made, so an empty answer is
asked again (B143). It can also list the node before the create's revision is committed, as a
file with no active revision: no claimed size and nothing on storage, so its size reads as 0.
The adoption took that answer, and the tree showed the new file as empty. The folder was made
here, so its listing came from the tree. The size fetch the listing starts met the same answer
and left the 0. The kernel capped the read at it.

The run logged nothing for the file, so the stale answer is inferred, not observed. It is the
one path found that leaves a landed file empty with no op queued.

**Fix.** `read_back` treats a file without an active revision like a node Drive does not list
yet: it asks again after 250 ms and 1 s. If both answers are still without a revision, it
reports the node as not found, and the drain adopts it later, as it does for a node Drive
never lists in that time.

**Test:** simulation test `a_file_read_back_before_drive_committed_it_keeps_its_bytes` (failed
before the fix: the listing showed the file with 0 bytes). The fake Drive can now answer a
file's next reads as Drive lists a file that is not committed yet
(`FakeClient::answer_reads_unrevised`).

---

### B162 — A folder removed and made again at once loses what goes into it

**Status:** Fixed.
**Found:** 2026-10-04, by the simulation's slow-link profile (`one_client_on_a_slow_link`,
seed 4). The client removed folder `z` and made `z` again, with `z/x` and `z/x/y` inside. All
three stayed in the mount but never reached Drive. The log showed the new `z` "adopting" the old
one.

**Where:** `Core::adoptable_twin` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A create that finds its name taken looks for a node an earlier, unanswered attempt
of its own made (B127), and adopts it. The old folder's trash was still on the wire, so Drive
refused the new folder's name, and the listing showed the old folder, not in the tree any more
and made a moment ago. The new folder took it for its own twin. What went into the new folder
was created in the old one, and the trash then took it all along.

**Fix.** The twin search skips nodes this mount trashed (its `hidden` set), as listings already
do. The create then waits for the trash to free the name (`name_is_held`), or takes the name
at once if the trash has landed (B144).

**Test:** simulation test `a_folder_made_again_while_the_old_one_is_trashed_is_a_new_folder`
(failed before the fix: Drive ended up empty). The fake Drive can now hold a trash
(`FakeClient::hold_next_trash`).

---

### B161 — A file moved while it was being created shows up under its old name

**Status:** Fixed.
**Found:** 2026-10-04, by the simulation's slow-link profile (`one_client_on_a_slow_link`,
seed 3). A file written and then moved at once ended up on Drive as `y/z/d`, but the mount
showed it as `y/z/c.bin`, its name before the move, and `d` was missing.

**Where:** `Core::adopt_real_uid` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A move made while a file's create is on the wire waits in the queue until the create
lands. Once the create is retired, the drain reads the new node back from Drive and adopts it.
The tree keeps the name the user gave only while the move is still queued. The drain asked
about that after the read-back. On a slow link the move could land in between: the answer
still had the old name, and the move was no longer queued, so the old name won.

**Fix.** The drain asks whether a move is queued before it reads the node back. It still asks
again under the tree's lock (B152).

**Test:** simulation test `a_file_moved_while_its_create_was_on_the_wire_keeps_its_new_name`
(failed before the fix: the new folder listed nothing). The fake Drive can now hold a read's
answer, taken when the read arrives, until the test releases it
(`FakeClient::hold_answer_to_next_read`).

---

### B160 — A new folder reaches Drive only half a minute later

**Status:** Fixed.
**Found:** 2026-10-04, by the simulation's slow-link profile (`one_client_on_a_slow_link`,
seed 4). Folders made last before the client waited for its queue reached Drive 30 s late. The
log showed each `mkdir` queued, then claimed exactly 30 s later.

**Where:** `Core::queue_local_node` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** The drain workers sleep until an op is due, or for up to 30 s when none is. Every
other way of queueing an op (a write, a rename, a trash) wakes them. Queueing a folder's create
did not, so with the workers asleep it waited for their next poll. A file's create did not need
the wake: its bytes ride on the create, and the release that attaches them wakes the drain.

**Fix.** Queueing a folder's create wakes the drain.

**Test:** simulation test `a_folder_made_while_the_drain_is_idle_reaches_drive_at_once` (failed
before the fix: the folder was still queued after 10 s).

---

### B159 — A write right after a restart fails with "Resource temporarily unavailable"

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's flaky-link profile (`one_client_on_a_flaky_link`,
seed 4, one of ten runs on c2f9344). Half a second after the client restarted, a write into its
folder answered `EAGAIN`, and nothing was logged. The folder was still a queued create.

**Where:** `Core::ensure_children` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** A lookup in the root also places the "Shared with me" entry. It reads that entry's
plan from the database against a snapshot of the root listing, then publishes it only if the
listing has not changed meanwhile, and answers `EAGAIN` if it has. Right after a restart the
root is listed again while the first lookups come in, so a lookup could lose that race. Listing
a shared folder answers `EAGAIN` the same way when a newer refresh overtook it. No caller
retries, so the error reached the application.

**Fix.** `ensure_children` takes a listing again, up to four times, when an attempt answers
`EAGAIN`, and logs each retry at debug level.

**Test:** unit test `a_listing_changed_while_published_is_taken_again`. A stress test with
lookups and creates in the root at once did not hit the window (about 1,900 plans, none stale),
so the race itself has no regression test.

---

### B158 — A file renamed twice in a row ends up under the first name, again

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's Wi-Fi profile (`one_client_on_a_slow_link`, seed 3,
four of ten runs on 4676a4e). A file was renamed to `b.txt`, whose name a create on the wire
still held, and then to `e.md`. Drive renamed it to `e.md` and then back to `b.txt`. The
liveness check found `b.txt` on Drive and `e.md` in the mount.

**Where:** `Db::record_op_failure` and `Db::release_op_claim` in
`crates/pdfs-core/src/db/ops.rs`.

**Cause.** B141's fix drops a rename that fails while a newer one is queued behind it. The worker
records the failure first and releases its claim after that. The second rename came in between:
the first was still claimed, so the second queued behind it, but the failure had already been
recorded with nothing behind it, so the first was kept with a backoff. Once released, it was not
due and the second was, so the second landed first. More workers made the gap easier to hit.

**Fix.** Releasing the claim of a rename drops it as well when a newer rename of the same node is
queued behind it. Both checks match the node by local id as well as by uid.

**Test:** unit test `a_rename_on_the_wire_lands_before_the_one_that_replaces_it`, extended.
Seeds 2 and 3 of `one_client_on_a_slow_link` pass eight replays each.

---

### B157 — A second write to a file whose upload was not read back fails with `EIO`

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's Wi-Fi profile (`one_client_on_a_slow_link`, seed 4,
every replay on 16fca10, none on dbc4d9a: sixteen drain workers changed the timing). After an
upload of `c.bin` landed, the read-back of the node went unanswered. A write at an offset
followed, and the next write to the file failed with `EIO`. The daemon logged "refusing write
over incomplete queued revision".

**Where:** `Core::refresh_after_upload` and `Core::revision_conflict` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** The uploaded bytes are cached under the revision the read-back returns (B123). With no
read-back, the drain let go of the staged blob and cached nothing. A partial write opened next had
nothing to fill its gaps from, so it queued an incomplete revision, and a write open over one is
refused. Had it been filled, the write would have landed as a conflict copy of itself: the
revision id of the upload was never recorded as ours (`own_sealed_rev`).

**Fix.** When the read-back fails, the uploaded bytes are cached under the size and mtime the
tree still has for the file, which is the base a write opened next takes, unless a newer write
has taken over. The SHA-1 of those bytes is kept in memory, and a queued write that finds the
remote holding them chains onto it instead of forking. After a restart the write still forks a
conflict copy, which loses nothing.

**Test:** sim test `a_file_whose_upload_was_not_read_back_takes_two_writes_at_once`, with the
fake Drive's new `lose_read_back_of_next_revision`. Without the fix the second write fails with
`EIO`; with only the cache fix, it lands as a conflict copy.

---

### B156 — A file written again after its create lost its answer lands as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's Wi-Fi profile (`one_client_on_a_slow_link`, seed 4,
two of six replays on e5f3f61). The create of `a.txt` timed out twice, but Drive had made the file
with the bytes of the first write. A later write replaced the blob the queued create carried. The
third attempt found the name taken and created `a (sync-conflict …).txt`; `a.txt` kept the old
bytes.

**Where:** `Core::adoptable_twin` and `Core::withdrawn_twin` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A twin is adopted when it holds the bytes the create uploads (B127), and only the blob
the op held at the retry was hashed. The twin held the bytes an earlier attempt sent.

**Fix.** Each attempt records the SHA-1 of the blob it uploads, by op id, in memory. A twin holding
any of them is ours. One holding older bytes than the op's is adopted, and the op's blob goes up
as a revision of it. Kept on the op's row since B183, so a restart no longer forgets them. Sim test `a_file_written_again_after_its_create_lost_its_answer_lands_once`; the fake
Drive's held and lost create answers now combine.

---

### B155 — A write whose upload lost its answer lands as a conflict copy of itself

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's Wi-Fi profile (`one_client_on_a_slow_link`, seed 2,
second replay on 7269cb5). `x/z/y/a.txt` was written after its create landed. The revision upload
reached Drive, but the answer was lost and the call timed out. On the retry, Drive held
`a (sync-conflict …).txt` beside the file, with the same bytes.

**Where:** `Core::revision_conflict` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A queued write remembers the revision it was made against. The retry found the file one
revision further, sealed by the lost upload, which this daemon never heard of, so it was not
recorded as our own (`own_sealed_rev`). The write was taken for a change from elsewhere and kept as
a conflict copy.

**Fix.** A complete write whose bytes the remote already holds, by size and SHA-1, is not a
conflict: it is sent again as a revision of the same bytes. Sim test
`a_write_whose_answer_was_lost_lands_once`, with the fake Drive's new
`lose_reply_to_next_revision`.

---

### B154 — A file made under the name of a create on the wire lands as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by CI on 7269cb5 (`one_client_on_a_good_link`, seed 9, every run). `c.bin`
was renamed to `d` while its create was on the wire, and a new `c.bin` was made. The new file landed
as `c (sync-conflict …).bin`, the mount showed that name, and `unlink c.bin` answered `ENOENT`.

**Where:** the failure path of `Core::run_pending_drain` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A regression from the B153 fix. The new file's create found `c.bin` held by the first
create, which was still on the wire, and failed as a wait. The B153 fix then woke the ops waiting
for the name. The database cannot see a create on the wire, only queued trashes and renames, so
it found the name free and the op was due again at once. Four waits went in 70 ms, and the create
took a conflict name.

**Fix.** No wake while another create on the wire holds the name. It frees the name when it
lands, or hands it to the rename queued behind it, which wakes the waiters when it lands. Sim
test `a_file_made_under_the_name_of_a_create_on_the_wire_waits_for_it`, with the fake Drive's
new `hold_reply_to_next_create`.

---

### B153 — An op waiting for a name sat out its backoff after the name was free

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's LAN profile (`one_client_on_a_good_link`, seed 4,
about one run in five, also before the B151 change). `d` was renamed over `c.bin` while the
create of the old `c.bin` was on the wire. The queues did not drain within 4 s: the rename still
owed `c.bin is still held by a node whose trash or rename is queued`.

**Where:** the failure path of `Core::run_pending_drain` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** The rename found the name held by the queued trash of the old `c.bin` and failed. The
trash landed a millisecond later and woke the ops waiting for the name
(`Db::wake_ops_waiting_for`), before the rename had recorded its failure, so there was nothing to
wake. The failure then set the doubled backoff of a network error, 4 s on the first attempt and
more after it.

**Fix.** A held name fails as `NameHeld`, which backs off by the minimum (2 s) without doubling,
and the op wakes the waiters for its name again once its failure is recorded. Unit test
`a_held_name_is_a_wait_and_other_failures_are_not`; the seed is the regression check.

---

### B152 — A rename made as its create landed was undone in the tree

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's LAN profile (`one_client_on_a_good_link`, seed 4,
about one run in ten). `a.txt` was renamed to `b.txt` 3 ms before its create finished landing.
The next rename, `b.txt` to `e.md`, answered `ENOENT`, and the node row kept `a.txt` although
Drive had `b.txt`.

**Where:** `Core::adopt_real_uid` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** Adoption puts the node Drive made into the tree, but keeps the tree's name and folder
while a rename is queued. It asked whether one was queued before it wrote the remote uid into the
queue and took the tree lock. A rename between the two was overwritten with the name the create
was sent with, in the tree and in the node row, which was written after the lock.

**Fix.** Adoption asks again under the tree lock. `Core::queue_rename` queues its op before it
renames the entry under that lock, so a renamed entry always has its op. The node row is written
through the lock's outbox, in order with the rename's own write. No test: the window is inside
one call and no fake hook reaches it; the seed is the regression check.

---

### B151 — A file deleted after its create lost its answer stays on Drive

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation's Wi-Fi profile in CI (`one_client_on_a_slow_link`,
seed 2). `x/a.txt` was made, written and deleted within a third of a second. The queues never
drained, and Drive kept `x/a.txt` with the bytes of its create.

**Where:** `drop_doomed_ops` in `crates/pdfs-core/src/db/ops.rs`, and `Core::drain_trash` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** A create that times out may still have made the file; only its answer was lost (as in
B127). The create stays queued with a backoff. A delete before the retry dropped the queued create
as if nothing had been sent, so the node Drive had made kept the deleted file's name and bytes.
Only a create on the wire at the time of the delete was turned into a trash (B129), and when that
create failed, the trash took it as never made.

**Fix.** A create that was sent, on the wire or before, becomes a trash that keeps the create's
folder and blob. The drain looks in that folder for a node under the create's name that the
create would have adopted (B127): made around when it was queued, and empty or holding the
blob's bytes. It trashes that node, and then discards the blob. A new create of the same name in
that folder waits for the trash. Sim test
`a_file_deleted_after_its_create_lost_its_answer_leaves_drive`.

---

### B476 — A large file is reported as failed while it still downloads

**Status:** Fixed (verified on a test account 2026-12-31)
**Found:** 2026-12-31, reading the control client
**Where:** `send` in `crates/pdfs-core/src/control/client.rs` and `pipe.rs`

**Repro:** Save an old version of a large file, from **Versions** or with `pdfs versions save`, on a line where that takes
more than two minutes. After 120 s it fails: the app says that the Proton Drive service didn't respond, the command `Resource
temporarily unavailable`. The daemon goes on, and the file is there some time later.

**Cause.** The daemon answers once the file has been moved, and a front end waited 120 s for any answer. That is the limit
for a daemon that is stuck, but one that moves a large file is not. Opening a file that is not in the mount, a shared file or
a photo, uploading a photo and exporting a queued change had the same limit.

**Fix.** For those requests the client asks the daemon for its diagnostics each time the limit passes, on a connection of its
own, and goes on waiting while it answers. A daemon that is stuck or gone is still reported. A transfer that stands still
ends in the daemon, since the SDK limits each block. Every other request keeps its limit.

**Test:** `control::tests::a_whole_file_is_waited_for_while_the_daemon_answers` and
`a_whole_file_is_not_waited_for_when_the_daemon_is_stuck`. On a test account, with a 38 MB version and a download limit of
520 KB/s: the old command failed after 122 s and its file was whole later. The new one waited 148 s and had the whole file.

---

### B150 — A conflict copy whose folder is gone retries forever

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the journal check of the account run on a6f36d5: 33 warnings, one
every two minutes for the whole run, all "queued write conflicts; keeping a conflict copy" for a
`write.bin` from an earlier run's B79 case, each followed by `DoesNotExist` from Drive.

**Where:** `Core::keep_as_conflict_copy` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A queued write to a file that was trashed or deleted on Drive is kept as a conflict
copy beside the file. When the file's folder was deleted too, the upload into it failed, the op
backed off and tried again, with no end. The copy only fell back to the root when the tree had
forgotten the file, not when Drive had lost its folder.

**Fix.** The copy checks that the folder is still on Drive and not trashed, and lands in the
location's root otherwise. Sim test `a_queued_write_whose_folder_was_trashed_lands_in_the_root`.

**Left open.** How the B79 case's bytes stayed in `staging/` after the file was deleted, so that
the next start queued them again ("reconciled orphaned staged writes queued=1"), is not known yet.

---

### B149 — `pdfs rename` or `pdfs move` right after a rename through the mount is undone

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the account run on a6f36d5: the B121 case failed on every on-demand
mount. After renaming and moving a file through the mount, it ran `pdfs rename` and `pdfs move`,
and `pdfs ls` then showed the file in the right folder under the name the mount had given it.

**Where:** `Core::rename` and `Core::move_to` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** Since changes made through the mount are queued (local-first), the mount's rename was
still in the queue when the CLI's requests came. Those went straight to Drive, landed first, and
the queued rename landed after them and put its own name back. A file whose create was still
queued could not be renamed by `pdfs` at all, since Drive does not know it yet.

**Fix.** `pdfs rename` and `pdfs move` within a mount are queued whenever the mount would queue
the same change, or the node has anything queued. The tree and the kernel are updated at once,
as for a rename through the mount, and a taken name is refused up front. A node whose create is
still queued has that create's target rewritten instead. A move between two locations still goes
straight to Drive.

---

### B148 — A folder pinned before it has reached Drive loses its pin

**Status:** Fixed (unverified).
**Found:** 2026-10-04, while planning the move of queued ops to local ids: every table keyed by
uid was checked for what happens when a placeholder lands, and `pins` was the one no landing
touched.

**Where:** `adopt_placeholder_row_tx` in `crates/pdfs-core/src/db/nodes.rs`.

**Cause.** A folder made through the mount has a placeholder uid (`local~…`) until its mkdir lands.
Pinning it then stored the placeholder in `pins.uid`. The landing moved the node row, the children
and the queued ops to the real uid, but not the pin, which then named no node: the folder was no
longer kept offline and the pin list showed an entry for nothing.

**Fix.** The landing moves the pin to the real uid in the same transaction. A pin the real uid
already has wins, and the placeholder's is dropped.

---

### B147 — A new file made under a name just renamed away can share the first file's node

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by `sim::run::tests::three_clients_one_writer_each`, seed 2, in about one
run of eight. Client 1 made `a.txt`, renamed it to `b.txt`, and made `a.txt` again. Drive ended
up without `b.txt`, and `e.md`, a later rename of the new `a.txt`, held `b.txt`'s bytes.

**Where:** `Core::adoptable_twin` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** The first file's create went out as `a.txt` and the rename was queued behind it. While
that create was on the wire, the second file's create found `a.txt` taken by a fresh, empty file,
which is how the node of an unanswered create of its own looks, and adopted it. Both local files
landed on the one node, and the first file's rename took it to `b.txt`.

**Fix.** A create no longer adopts a node another create is making under the same name and folder:
it waits for that one to land, as for any name a queued change holds. Nor does it adopt a node
already in the tree, which was answered for. An unanswered twin the tree has already listed
lands as a conflict copy, which loses nothing.

---

### B146 — A file renamed just as its upload lands can go back to its old name

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the CI simulation run (`sim::run`, profile one-client-echoes, seed 4).
Client 0 renamed `a.txt` to `b.txt`, and a millisecond later renaming `b.txt` to `e.md` failed
with `ENOENT`. Not reproduced locally.

**Where:** `Core::refresh_after_upload` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** After an upload lands, the drain reads the node back and puts Drive's metadata in the
tree. It keeps the tree's name only while a rename is queued, and it asked the queue before taking
the tree's lock. A rename queued between the two had already renamed the entry, and Drive's
metadata, which still had the old name, put it back.

**Fix.** The drain notes the entry's name and folder before it asks the queue. If either changed
by the time it holds the lock, a rename came in between, and the tree keeps it.

**Test:** none. The window is between two statements and is not hit on purpose.

---

### B477 — Drive is asked about a file that is not uploaded yet

**Status:** Fixed (unverified)
**Found:** 2026-12-31, on a test account while a 40 MB file uploaded
**Where:** `Core::resolve` in `crates/pdfs-fuse/src/resolve.rs`

**Repro:** Save a large file in the mount and run `pdfs versions list` on it while it uploads. It fails with `proton api
error InvalidEncryptedIdFormat (http 400): Invalid ID`. Its share list, `pdfs rm` and Open in the app fail the same way.

**Cause.** A new file has a uid that only this machine knows until its upload lands. These requests sent it to Drive. Moving
a file to another location checked for it, and so did copying one.

**Fix.** The check is in one place, `resolve_uploaded`, for every request by path that asks Drive about the node. The answer
is "it is not uploaded yet; wait for the upload to finish". `pdfs rm` is refused too: Drive's trash cannot hold the file, and
dropping it would lose it.

**Test:** `sim::daemon::tests::drive_is_not_asked_about_a_file_that_is_not_uploaded_yet`.

---

### B145 — Renaming a just-made download to its final name can fail with "Device or resource busy"

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the account acceptance run (B70 check). The browser-style rename
`b70-download.zip.crdownload` → `b70-download.zip` failed with `EBUSY`. The journal shows
`swept parked creates released=0 dropped=1` 3 ms after the create was queued, then
`queued create vanished under a rename`.

**Where:** `Core::sweep_parked_creates` and `park_verdict` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A transient file's create is parked until the rename that gives it its final name.
`queue_local_node` queues the create before the caller writes the node's row. The park sweep
reads a parked create with no row as a file that was deleted and drops it. A sweep that ran
between the two steps dropped a live file's create, and the rename found nothing to rename.

**Fix.** A parked create with no row is dropped only once it is a minute old and not open.
Before that it is kept, like any other park.

**Test:** the unit test `a_parked_create_is_dropped_only_once_its_file_is_gone_and_closed`. The
window is a few milliseconds wide and is not hit on purpose.

---

### B144 — A rename can land under a conflict name although its target was freed

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation runs (`sim::run`, profile one-client-echoes, seed 4).
Client 0 renamed `d` to `c.bin` while the trash of the old `c.bin` was queued. The rename landed
as `c (sync-conflict …).bin`, and the client's tree and Drive disagreed.

**Where:** `Core::drain_rename_in_place`, `Core::drain_rename` and `Core::create_local_node` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** When Drive answers that the name is taken, the drain asks whether a queued trash or
rename still holds it, and if so waits for that to land. The trash landed between Drive's answer
and the check. Nothing held the name any more, so the drain took the answer as a real clash and
fell back to a conflict name.

**Fix.** When nothing holds the name, the drain sends the request once more under the wanted name
before falling back to a conflict name.

**Test:** seed 4 of one-client-echoes passes repeatedly. The window is too narrow to hit on
purpose.

---

### B143 — A write to a file whose create landed as the link went down lands as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation runs (`sim::run`, profile three-clients, seed 1).
Client 0 made `y/z/b.txt` while the link was down. When the link came back, the create landed and
the link went down again right after it. A write to the file was then kept as
`b (sync-conflict …).txt`: "expected 56 bytes at mtime 1791068288, found 56 at 1791068289". Only
client 0 writes that file.

**Where:** `Core::drain_local_node`, `Core::drain_op` and `Core::finish_adoption` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** The gap B131 closed, for a link that drops instead of a lookup that is late.
`Core::read_back` asks again only while Drive answers that it does not list the node yet. When
the link is down it gives up, and `adopt_real_uid` fails after the create's op has retired. The
tree keeps the placeholder's node under the real uid, and nothing reads it back later. A write
opened after that takes the local clock's mtime as its base. Drive stamped the create with the
second it arrived, so the drain saw a revision it did not know and kept the client's own write as
a conflict copy.

**Fix.** A create whose read-back fails is remembered, under the uid Drive gave it. Before the
drain sends the next op for that uid, it reads the node back and rebases handles and queued writes
onto it, as `adopt_real_uid` would have done. If the read-back fails again, the op is retried
later, as for any other failed request.

**Test:** the daemon test `a_write_over_a_create_whose_read_back_failed_is_not_a_conflict`. The
fake Drive takes the link down as soon as it has answered the create. Without the fix, the test
fails on the conflict copy.

---

### B142 — Renaming a new file as its upload lands can fail with "Device or resource busy"

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation runs (`sim::run`, profile three-clients, seed 3).
Client 1 renamed `c.bin`, a file whose create was still queued, to `f.txt`, and got `EBUSY`.

**Where:** `serve_rename` in `crates/pdfs-fuse/src/filesystem.rs`.

**Cause.** A file whose create is queued is renamed by rewriting the name in the create op. When
the create landed between the lookup and the rewrite, the op was gone, and the rename answered
`EBUSY` as if the create had vanished.

**Fix.** When the op is gone, the rename looks up the node's row. If the create has landed, the
row already holds the uid Drive gave the file, and the rename is queued against that uid, as for
any other file.

**Test:** seed 3 of three-clients passes repeatedly. The window is too narrow to hit on purpose.

---

### B141 — A file renamed twice in a row can end up under the first name

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation runs (`sim::run`, profile one-client-echoes, seed 2).
`e.md` was moved into `x`, and right after that into the client folder. Drive kept it in `x`,
and the liveness check found it in a different place on Drive than in the mount. In about one of
three replays.

**Where:** `Db::enqueue_op` and `Db::claim_next_due_op` in `crates/pdfs-core/src/db/ops.rs`.

**Cause.** A rename replaces the rename queued before it, by deleting that row. When a drain
worker had already taken the older row, deleting it also lifted the rule that one node has one op
in flight. A second worker sent the newer rename at once, while the first was still retrying its
own after Drive called it out of date (B111). The older one landed last.

**Fix.** A rename a worker holds stays queued, and the newer one waits behind it. If the older one
fails, it is dropped instead of being retried after the newer one.

**Test:** the unit test `a_rename_on_the_wire_lands_before_the_one_that_replaces_it`. Seed 2 of
one-client-echoes passes repeatedly.

---

### B140 — Files in a folder that lands as the daemon stops are gone after a restart

**Status:** Fixed (unverified).
**Found:** 2026-10-04, by the simulation runs (`sim::run`, profile one-client-flaky, seed 4),
replaying B132. The client folder `c0` was made with files in it, and its mkdir landed after the
mount had stopped. Right after the restart, a write to `c0/a.txt` failed with `ENOENT`, and the
listing of `c0` was empty. In about half of the replays.

**Where:** `adopt_placeholder_row_tx` in `crates/pdfs-core/src/db/nodes.rs` and `Core::hydrate` in
`crates/pdfs-fuse/src/lib.rs`.

**Cause.** When a folder lands, the rows below it are handed to the real uid by their
`parent_uid` column only. The node each row holds (`node_json`) still named the placeholder. A
running daemon rewrites the rows from its tree on the next change, so this did not show. A restart
builds the tree from `node_json`, found no row for the placeholder and left the children out of the
folder.

**Fix.** The landing rewrites the parent in `node_json` as well, in the same statement.

**Test:** the unit test `a_landed_folder_hands_its_children_over_in_the_stored_node_too`. Seed 4
of one-client-flaky passes ten replays in a row.

---

### B478 — Saving an old version ignores the download limit

**Status:** Fixed (verified on a test account 2026-12-31)
**Found:** 2026-12-31, on a test account
**Where:** `Revisions::save_as` in `crates/pdfs-vfs/src/revisions.rs`

**Repro:** Set a limit with `pdfs sync limit --down 520K` and save two copies of a 38 MB version with `pdfs versions save`.
Both were done after 31 s instead of about two and a half minutes. `pdfs transfers` and the app showed nothing meanwhile.

**Cause.** Every other download is registered as a transfer, which counts its bytes for the progress and holds them to the
limit. This one was not.

**Fix.** It is registered like the others, with the size the version claims.

**Test:** `standalone::tests::versions_are_listed_saved_restored_and_deleted`, which fails without the fix. On a test
account, two copies saved at once under the limit took 148 s, and `pdfs transfers` showed both.

---

### B139 — A file closed while its first upload lands keeps its last write in staging

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile three-clients, seed 1), at the
end check for lost data. A file made through the mount was written and renamed while its create
was queued. Its handle was closed just as the create landed. The daemon logged "cannot queue
write; bytes kept in staging" with "access changed before the write could be queued", and Drive
kept the bytes from before the last write.

**Where:** `Core::queue_revision` in `crates/pdfs-fuse/src/lib.rs` and `release` in
`crates/pdfs-fuse/src/filesystem.rs`.

**Cause.** A write handle keeps the uid the node had when it was opened. When the create lands,
`finish_create` retires the op and the placeholder row becomes the real node's, before the tree
moves the open handle over. A handle closed in that gap still named the placeholder, which no
longer had a row, so the access check refused it and the bytes went to staging instead of the
queue.

**Fix.** On close, a handle that names a placeholder looks up the node by its inode's local id,
which survives the landing, and queues the write against the real uid when the node has one.

**Test:** the unit tests `a_landed_placeholder_keeps_its_lid` and
`an_inode_gives_back_the_lid_it_was_made_from`. Seed 1 of three-clients passes.

**Seen again:** 2026-11-26, once in a full local sim run, in
`a_move_blocked_by_trash_can_be_retried_after_restore`. Its first write, of a new file in a new
folder, logged "access changed before the write could be queued" for `local~14`, and the file
read back empty. The next five runs of that test passed, and so did five on main. The race left
is somewhere other than the lookup by local id that the fix added.

---

### B138 — A file created where another is leaving lands as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-lan, seed 9).
`c.bin` was created and renamed to `d` while its create was on the wire, and a new `c.bin` was
made at once. The new file landed on Drive under a conflict name.

**Where:** `drain_local_node`, `drain_rename` and `drain_rename_in_place` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** When Drive refuses a name, the drain waits only if a queued trash holds it
(`has_pending_trash_named`); otherwise it lands the op under a conflict name. A create on the wire
holds the name it was sent with until the rename queued behind it lands, and a queued rename away
from a name holds it until it lands. Several workers drain at once, so the new create could reach
Drive first.

**Fix.** The drain also waits while another create on the wire was sent with that name in that
folder, or a queued rename moves a node away from it. Those waits end after a few attempts, as two
files swapping names each hold the name the other wants. When a rename or trash frees a name, the
ops that failed on it are made due at once, and so is a create renamed away from a name it failed
on, whether the rename came before the failure was recorded or after.

**Test:** the unit test `a_queued_rename_away_from_a_name_holds_it_until_it_lands`. Seed 9 of
one-client-lan passes.

---

### B137 — A queued change can be deleted by an older one landing

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-lan, seed 9), at the
end check for lost data. A file renamed and then deleted stayed on Drive, and the queue was
empty.

**Where:** the `pending_op` table (`crates/pdfs-core/src/db/migrations.rs`) and `Db::delete_op`
in `crates/pdfs-core/src/db/ops.rs`.

**Cause.** `pending_op.id` was a plain `INTEGER PRIMARY KEY`, so SQLite hands out the largest id
plus one, and an id comes back once the newest row is deleted. Deleting a node drops its queued
ops and queues a trash in one transaction, so the trash could take the id of the rename the drain
was sending. When that rename landed, the drain deleted its row by id, which was now the trash.

**Fix.** Schema 37 rebuilds `pending_op` with `AUTOINCREMENT`, so an id is never given out
again.

**Test:** the unit test `a_dropped_op_id_is_never_given_out_again`.

---

### B136 — A file renamed while its first upload is on the wire goes back to its old name

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-flaky, seed 3), at
the end check for lost data. A file made offline was renamed after the drain had taken its create.
The create landed under the old name and the new name was gone. Every replay of the seed.

**Where:** `Db::finish_create` in `crates/pdfs-core/src/db/ops.rs`, `drain_local_node` and
`adopt_real_uid` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A rename of a node whose create is still queued rewrites the create's parent and name
(`Db::rewrite_op_target`) instead of queuing a rename. The drain copies the op when it takes it,
so a rewrite while the create was on the wire changed only the row. When the create landed,
`finish_create` deleted the row without looking at it again, and `adopt_real_uid` put the node
back where Drive had it. The move was lost on Drive and in the tree.

The same seed showed a second fault. When a folder made offline landed, the nodes in it still
named the folder's placeholder uid as their parent in memory. The next write of one of them put
the placeholder back on its row.

**Fix.** The drain passes where it sent the create and where it landed (a conflict name, or the
root when the folder was gone) to `finish_create`. When the row names another parent or name than
it was sent with, the same transaction queues a rename of the real uid to it, with the landed
parent and name as the original ones. `adopt_real_uid` keeps the tree's name and parent while
that rename is queued. When a node lands, its children's parent is changed to its real uid.

**Test:** the unit test `a_rename_made_while_its_create_uploads_is_queued_for_the_landed_node`.
Seed 3 of one-client-flaky passes.

---

### B135 — A file just moved is sometimes not found by its new path

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile three-clients, seed 1), once
B131 was fixed. `rename a.txt -> y/f.txt` succeeded, and the `rename y/f.txt -> y/a.txt` two
milliseconds later failed with `ENOENT`. Once in about four replays of the seed.

**Where:** the online path of `serve_rename` in `crates/pdfs-fuse/src/filesystem.rs`.

**Cause.** After the move lands on Drive, `serve_rename` settles the tree with `State::relocate`.
It took the inode lock directly (`state.lock()`) instead of through `Core::state`, whose guard
writes what a mutation owes the database once the lock is released (DB1). So the writes stayed in
the state's outbox: both folders no longer listed, and the node's new parent. Whichever thread
next released a guard applied them, after it had let go of the lock. The lookup of `y/f.txt`
found `y` unlisted in memory and asked the database, which still marked `y` as listed and placed
the file in the root, so it rebuilt `y` without the file. It took another thread taking the lock
in between, so it happened only now and then.

**Fix.** `serve_rename` relocates through `Core::state`, so the database has the move before the
reply.

**Test:** the unit test `an_online_rename_writes_the_move_through_before_it_answers`. With the
fix, seed 1 of three-clients passes repeatedly with `PDFS_SIM_KNOWN=fail`.

---

### B134 — A file deleted online while the drain checks its write is kept as a conflict copy

**Status:** Fixed (unverified)
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile three-clients, seed 3).
`c.bin` was written, renamed to `f.txt` and deleted, all online. The drain logged "queued write
conflicts; keeping a conflict copy" for `f.txt`, with "the file was trashed remotely". The copy
was named after the file, not `recovered-…`, so the tree still placed the file when the drain
looked. It did not come up again in five replays with debug logs.

**Where:** `trash_child` in `crates/pdfs-vfs/src/namespace.rs`, and `Drain::drain_revision` in
`crates/pdfs-vfs/src/drain/revision.rs`.

**Cause.** With `local_first` off, an online `unlink` trashes the node on Drive first, and only
then forgets it in the tree and drops its queued write (`drop_queued`). A drain worker that has
claimed the write and reads the node in between finds it trashed. B105's check asks whether the
op is still queued, and it still is, so the drain keeps the write as a conflict copy of a file
the user deleted. The drain had no way to know that the trash was the daemon's own, still on its
way.

**Repro:** `sim::daemon::tests::a_file_deleted_while_the_drain_checks_its_write_leaves_no_copy`
mounts with `local_first` off, holds the write's conflict check, deletes the file, and holds the
answer to the trash. Before the fix it failed 6 of 6 with `a (sync-conflict …).txt` on Drive.

**Fix.** The unlink marks the node as being trashed before it sends the trash, and lets go of
the mark only after the queued write is dropped. A drain that finds the node trashed while the
mark is held waits for the unlink, as a write waits for a read-back (B317), and then finds its
op gone. The mark is asked before the queue, so the two cannot both miss it.

**Test:** `a_file_deleted_while_the_drain_checks_its_write_leaves_no_copy`, 6 of 6 with the fix.

---

### B479 — A hit found in `pdfs-prompt --fzf` opens as if it were a pinned file

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the launcher front ends
**Where:** `interactive` in `crates/pdfs-gui/src/fzf.rs`, `search` and `pins` in `query.rs`, `interpret` in
`crates/pdfs-core/src/menu.rs`

**Repro:** Run `pdfs-prompt --fzf`, type a name and choose a Drive file that the mount does not have, such as one a stale row
names. The path in the mount is opened, where nothing is, instead of the daemon downloading the file. Also, a search that the
daemon answers with an error shows an empty list, and `--dmenu` says "no matches". In `--dmenu`, a file with a line break in
its name, or in a folder whose name ends in a space, cannot be chosen: its label is searched for.

**Cause.** A pinned file is opened at its place in the mount without a look. Whether the row was a pinned one was taken from
the query that fzf was started with, but each keystroke lists anew. An error in the answer was taken as no hits. The line
that the launcher hands back was compared with the label from before it was put on one line.

**Fix.** Each line says which list it came from. An error is shown in the list, or ends `--dmenu` with its message. The
built-in window did the first right already. The label is compared as the launcher got it.

**Test:** `fzf::tests::a_line_says_which_list_it_came_from`, `query::tests::a_search_that_failed_is_not_an_empty_one` and
`menu::tests::a_label_is_matched_as_the_launcher_got_it`.
---

### B133 — A file deleted while its upload is in flight can still come back as a recovered copy

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-deletes, seed 3).
`y/e.md` was written, and the drain picked the write up. The step held the drain's read of the
node, deleted the file, and released the read. The next step wrote `a.txt`. The drain then logged
"queued write conflicts; keeping a conflict copy" for `y/e.md` as `recovered-L4`, with "the file
was trashed remotely". It is B105 again, though B105's fix was in place. Here the copy failed
because the blob was already gone.

**Where:** `Core::drain_revision` in `crates/pdfs-fuse/src/drain.rs`, `Db::op_exists` in
`crates/pdfs-core/src/db/ops.rs`, and the `pending_op` table in
`crates/pdfs-core/src/db/migrations.rs`.

**Cause.** B105's fix asks whether the op the worker holds is still queued, by id. `pending_op.id`
is an `INTEGER PRIMARY KEY` without `AUTOINCREMENT`, so SQLite gives a new row the largest id
in the table plus one, or 1 when the table is empty. The delete dropped the newest row, so the
next op queued took the same id. `op_exists` found that other op and said the write was still
wanted. A SQLite workload queues a write to the database right after deleting its journal, so
this is the usual case there, not a rare one.

**Fix.** With B137's: schema 37 gives `pending_op` ids with `AUTOINCREMENT`, so an op queued
after a delete never takes the dropped op's id.

**Test:** the simulation runs make the file again, or not, while the drain's read is held, and
fail on any conflict copy the drain keeps of it. They counted it instead until the run on
812eb3d passed every profile on twelve seeds without the count.

---

### B132 — A folder whose mkdir is still queued is gone after a restart

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-flaky, seed 4).
The first listing of the Drive root failed with the link down, and the client's folder `c0` was
made offline. The link came back, and the client restarted with 8 ops still queued, `c0`'s
mkdir among them. Right after the restart, a write to `c0/a.txt` failed with `ENOENT`. The kernel's
lookup of `c0` in the root had answered `ENOENT`. A moment later the mkdir landed.

**Where:** `Core::ensure_children` in `crates/pdfs-fuse/src/lib.rs`, with
`Core::relist_offline_listings` and `State::invalidate_listing`.

**Cause.** A listing served offline is invalidated when the link comes back
(`relist_offline_listings`), which also clears its `listed` row. The running daemon does not
notice: the kernel still holds the dentries. After a restart, the first lookup in the folder
lists it on Drive. Drive does not hold a node whose create is still queued, or does not list a
fresh one yet (the lag of B118). `ensure_children` takes Drive's listing as the whole folder and
records it as complete, without the queued node's placeholder. Every path through that node fails
with `ENOENT` until something lists the folder again. The same may happen without a restart
whenever a folder holding a queued create is listed on Drive.

**Fix.** A listing read from Drive is laid over with what the queue holds for the folder
(`Db::queued_children`): a node a queued create, mkdir or rename put there is listed as the DB has
it, and one a queued rename moved away is left out. Replays of the seed after this fix turned up a
second cause, B140.

**Test:** the unit test `queued_children_are_what_drive_does_not_list_yet`. Seed 4 of
one-client-flaky passes ten replays in a row.

---

### B131 — A write to a file whose create could not be read back lands as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile three-clients, seed 1).
`a.txt` was created while the link was down, and the link came back right after. The create
landed, and the drain logged "pending upload failed; will retry" for its placeholder with
"fetch node: no such file or folder". Half a second later a write to `a.txt` queued a revision.
The drain kept it as `a (sync-conflict …).txt`: "expected 19 bytes at mtime 1791005792, found
19 at 1791005793". No other device had touched the file.

**Where:** `Core::drain_local_node` and `Core::adopt_real_uid` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** `drain_local_node` retires the create's op (`retire_create`) before
`adopt_real_uid` reads the new node back. Drive can answer a create before a lookup finds the
node (B118), and then the read-back fails. By then the op is gone, so the "will retry" never
happens. The tree's entry has the real uid but still holds the placeholder's node: the local
clock's mtime and no revision id. `rebase_open_writes` and `rebaseline_pending` never run. A
write opened afterwards takes that node as its base. Drive stamped the file when the create
landed, and if that was in a later second than the placeholder's mtime, the drain sees the
remote revision changed and keeps the client's own write as a conflict copy.

Once the read-back succeeded, the same seed found a second gap. A write handle open on the file
is repointed at the real uid when the op retires, and its release fills its gaps from the content
cache. `adopt_real_uid` cached the create's bytes only after the read-back, which waits for Drive
to list the node. A release in between found nothing to fill from and queued an incomplete
revision, and the next write open was refused with `EIO` (as in B123).

**Fix.** `adopt_real_uid` reads the node back with `Core::read_back`, which asks again for a moment
while Drive does not list it yet, as the online create does (B118). Before the op retires,
`Core::cache_created` caches the uploaded bytes under the real uid, keyed by the size and mtime
the tree has for the file, which is what an open handle has as its base. `adopt_real_uid` caches
them again, keyed as Drive has the node, before it rebases anything onto it.

**Test:** seed 1 of three-clients passes with `PDFS_SIM_KNOWN=fail`. Before the fix it failed on
the conflict copy when the create landed in a later second than it was made, which depends on
timing, and then on the refused write.

---

### B130 — A read of a file that a remote change invalidates can hang the daemon

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-flaky, seed 1).
After the last step, a read of `c0/z/f.txt` never returned. The watchdog's stacks showed the
read's worker in `read_range_remote`, waiting in `block_on` for its fetch, and a runtime worker
running `run_event_sync` blocked in the kernel in `inval_inode`, waiting for a page lock. The
read had started at 05:13:38. Its 120 s timeout, a 20 s `bounded` call and every other timer
of the runtime all fired at 05:17:24, the moment the watchdog aborted the mount.

**Where:** `apply_event` in `crates/pdfs-fuse/src/background.rs`, which runs on the runtime and
flushes its invalidations through `Core::for_each_mount` and `NotifyBatch::flush` in
`crates/pdfs-fuse/src/lib.rs`, and `Core::read_range_remote` in `crates/pdfs-fuse/src/reads.rs`.

**Cause.** The kernel holds the page lock of the pages a FUSE read fills until the daemon
answers. `inval_inode` on the same file waits for that lock, so it waits as long as the read.
The event sync sends it from a runtime worker, which blocks that worker in the kernel. If that
worker was the one parked on the runtime's driver, nothing drives the timers or the I/O any
more: tokio hands the driver on only when a parked worker is woken for new work, and the others
sleep on a condvar. The read's fetch waits on a timer (here the fake's latency, on Drive an
HTTP response), so it never finishes and never lets go of the page lock. The daemon stays stuck
until some other work wakes a worker, and on an idle machine that may never happen.

**Fix.** Every notice to the kernel goes through `off_the_runtime`, which on a runtime worker
sends it from inside `block_in_place`: the worker's tasks, and the driver with them, go to
another thread while it waits. Anywhere else the notice is sent as before.

**Test:** `a_kernel_notice_sent_from_the_runtime_leaves_its_timers_running` in
`crates/pdfs-fuse/src/lib.rs`: the one worker of a runtime sends a notice that returns only once
a timer of that runtime has fired. The simulation runs still recognise it in the watchdog's
stacks (a `tokio-rt-worker` in state `D` inside `NotifyBatch::flush`); with
`PDFS_SIM_KNOWN=fail`, seed 1 of one-client-flaky fails on it, though it no longer reaches it
since phase 3.

---

### B129 — A file deleted or replaced while its create is on the wire stays on Drive

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-lan, seed 4).
`a.txt` was created, renamed to `b.txt` and then to `e.md` while its create was still queued.
A moment later `rename f.txt -> e.md` failed with `EIO`, and the daemon logged "rename failed"
with Drive's `AlreadyExists`.

**Where:** `Core::remove_replaced` and `Core::discard_queued_ops` in `crates/pdfs-fuse/src/lib.rs`,
`trash_child` in `crates/pdfs-fuse/src/filesystem.rs`, and `drain_local_node` and
`upload_created_file` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** A node whose create is still queued has no node on Drive, so deleting it or renaming
another file over it only drops the queued op (`discard_queued_ops`). That cannot stop a drain
worker that has already claimed the op. `cancel_upload` only reaches revisions, and the upload
of a create has no cancel flag. The create lands anyway. `finish_create` finds no op row to
retire, and the tree has already forgotten the local uid, so nothing trashes the new node.
Drive keeps a file that the mount no longer shows. Its name stays taken: an online rename onto
it, as here, fails with `EIO`, and a later create with that name lands as a conflict copy.

**Fix.** A delete or replacing rename no longer drops a create the drain has taken. It turns
the row into a trash of the placeholder, still claimed by the upload, which holds the name as any
queued trash does. When the create lands, `finish_create` points that trash at the landed node in
the same transaction, and the drain sends it at once; if that fails it stays queued with the usual
backoff. A create whose row is gone altogether gets such a trash too. A trash of a placeholder
whose create never landed is done without asking Drive.

**Test:** the simulation runs fail on it. They counted it instead until the run on 812eb3d
passed every profile on twelve seeds without the count.

---

### B128 — A file created offline over one deleted offline can be lost

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile three-clients, seed 3).
While the link was down, `f.txt` was deleted and a new `f.txt` was made. Its first version had
not landed yet, so Drive held it empty. When the link came back, the drain logged "the name is
held by our own unanswered create; adopting it" with the old file's uid, then "pending trash
landed" for that uid. The queue drained empty, and Drive held no `f.txt`, only the trashed old
one.

**Where:** `drain_local_node` and `adoptable_twin` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** Several workers drain at once, so the new file's create can run before the trash of
the old one has landed, and Drive refuses the name. On that refusal the drain first looks for a
node its own unanswered create made: one with that name, made within `ADOPT_WINDOW_MS`, and
empty for a file. The old file matched, because it was made a moment earlier and its bytes were
still queued. The drain adopted it, so the new bytes went to it as a revision, and the queued
trash then trashed it. Only after the adoption check does the drain ask whether a queued trash
holds the name (`has_pending_trash_named`), and the adoption does not exclude a node that has
one.

**Fix.** With B162's: the adoption skips a node this mount trashed (its `hidden` set), which a
queued trash puts it in, and the create waits for the trash to free the name (B144).

**Test:** the simulation runs fail on it. They counted it instead until the run on 812eb3d
passed every profile on twelve seeds without the count.

---

### B480 — Selecting a file asks Drive about it while the details pane is closed

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the details pane
**Where:** `show_details` and `load_details_extras` in `crates/pdfs-gui/src/app/widgets/details.rs`

**Repro:** In My files, with the details pane closed, hold the down arrow in a long folder. Each file on the way costs two
requests to Drive, for its shares and its versions, and each folder two, for its shares and its size.

**Cause.** Selecting an entry fills the pane whether or not it shows, and that included what only Drive knows.

**Fix.** Drive is asked only while the pane shows, and when it is opened. It is asked about an entry that has been selected
for 150 ms, so moving through a folder asks about the last one.

**Test:** Measured in the running app against `demo_daemon`: 40 steps through a folder of 18 entries made 80 requests with
the pane closed, and 80 with it open. They make none and two now. The pane shows the same as before at the end.

---

### B127 — A file created offline lands twice when the answer to its upload is lost

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-flaky, seed 1).
The upload of a queued create timed out after Drive had made the file. On the next attempt the
drain logged "name is taken remotely; creating under a conflict name". Drive ended with the file
and with a conflict copy of the same bytes next to it.

**Where:** `drain_local_node` and `adoptable` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** When a create finds its name taken, the drain adopts the node only if it looks like
one its own unanswered create made (`adoptable_twin`). It must be made within `ADOPT_WINDOW_MS`
and, for a file, be empty. A queued create uploads its bytes in the same call, though
(`upload_created_file`). So the node a lost answer leaves behind holds those bytes, is not
adopted, and the file is uploaded a second time under a conflict name.

**Fix.** A file is also adopted when Drive's SHA-1 of its content is that of the op's blob. The
blob then counts as uploaded. Sim test `a_create_whose_answer_was_lost_lands_once`. A write that
replaced the blob after the lost upload still forks a copy: the node holds the older bytes.

**Test:** the simulation runs fail on it. They counted it instead until the run on 812eb3d
passed every profile on twelve seeds without the count.

---

### B126 — A file created offline under a name an offline rename freed lands as a conflict copy

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile three-clients, seed 3).
While the link was down, `b.txt` was renamed to `c.bin`, and a new `b.txt` was made. When the link
came back, the drain logged "name is taken remotely; creating under a conflict name" for
`b.txt`. The new file ended up only as `b (sync-conflict …).txt`.

**Where:** `drain_local_node` in `crates/pdfs-fuse/src/drain.rs`, and the claim order in
`Db::claim_next_due_op` in `crates/pdfs-core/src/db/ops.rs`.

**Cause.** The drain serialises the ops of one node, but not ops on different nodes that share a
name. Several workers drain at once, so the create of the new `b.txt` can reach Drive before the
rename that frees the name has landed. Drive then refuses it as taken. `drain_local_node` waits
when the name is held by a node whose trash is queued (`has_pending_trash_named`), but not when a
queued rename is about to move it away. It treats the name as someone else's file and lands the
new one under a conflict name.

**Fix.** With B138's: the create also waits while a queued rename moves a node away from its
name (`Core::name_is_held`).

**Test:** the simulation runs fail on it. They counted it instead until the run on 812eb3d
passed every profile on twelve seeds without the count.

---

### B125 — A folder made offline fails with `EIO` once its listing is invalidated

**Status:** Fixed.
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-flaky, seeds 3
and 4). Right after a restart, `rmdir y` (seed 3), and a write to a file in the client's folder
(seed 4), failed with `EIO`. The daemon logged "enumerate folder children failed" with Drive's
404 for a `local~` folder uid. Each folder had been made while its create was being queued:
offline, or, as for the client's own folder, through B118's fallback when the read-back missed.

**Where:** `Core::ensure_children` in `crates/pdfs-fuse/src/lib.rs`, and everything that calls
`State::invalidate_listing`.

**Cause.** A folder whose mkdir is still queued exists only here, so `serve_mkdir` records it as
listed and empty, and `ensure_children` never asks Drive about it. `State::invalidate_listing`
clears that flag for any folder, though, and so do its callers: `relocate` after a rename, and
`relist_offline_listings` when the link comes back. The next access asks Drive to list a `local~`
uid. Drive answers 404, and every lookup in the folder fails with `EIO` until its mkdir lands.
Right after it lands, Drive may not list the new folder yet (the lag of B118). Then the listing
fails with a 404 for the real uid too.

**Fix.** A folder still known by its stand-in is listed from the database and never asked of
Drive. Until its mkdir lands the folder is only here; once it has, the database holds what Drive
does. The second case, a listing by the real uid that Drive does not show yet, needs a create
that landed without being read back: the read-back waits up to 1.25 s for Drive to list the
folder, longer than the lag of any simulation profile. The runs keep counting both until they
show neither again.

**Test:** `a_folder_whose_mkdir_is_queued_lists_after_a_refresh` in
`crates/pdfs-fuse/src/sim/daemon.rs`: with sync paused, a folder is made with a file in it, a
refresh drops its listing, and it is listed again. With `PDFS_SIM_KNOWN=fail` the flaky profile
fails on it in the simulation runs; seeds 3 and 4 no longer reach it since phase 3.

---

### B124 — After a replacing rename fails, the file it was replacing is gone from the mount

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-lan, seed 1). A
rename `x/f.txt -> z/d` over an existing `z/d` failed with `EIO` (B122). Then `create z/d`
failed with `ENOENT`, although `z/d` was back on Drive.

**Where:** `Core::remove_replaced` and `Core::restore_replaced` in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** Before the rename, `remove_replaced` trashes the destination on Drive, drops it from
every mount's state and adds it to `hidden`, which filters listings. When the rename then fails,
`restore_replaced` restores the node on Drive but does not take it out of `hidden` or put it back
in the state, as the ordinary restore does. Until the daemon restarts, the file is on Drive but
missing from the mount, and a create by its name fails.

**Fix.** `restore_replaced` takes the node out of `hidden`, and drops the listing of the folder
it is restored to, and the kernel's entry for its name, in every mount that shows the folder. The
next lookup lists the folder again and finds the node.

**Test:** the unit test `a_replaced_node_put_back_shows_in_the_mount_again`. Since B122 is fixed,
the simulation runs no longer reach it through a rename across folders.

---

### B123 — A second write open on a file just written fails with `EIO`

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-lan, seeds 5 and
9). A write at an offset (seed 5) or a create over an existing file (seed 9) failed with `EIO`.
The daemon logged "refusing write over incomplete queued revision". The one-client-echoes profile,
whose events come late, twice and out of order, found it in four more seeds.

**Where:** the write open in `crates/pdfs-fuse/src/filesystem.rs`, the `complete` flag that
`queue_revision` in `crates/pdfs-fuse/src/lib.rs` stamps on a queued revision, and everything that
leaves the content cache without the bytes of the file's base.

**Cause.** A write open over a queued revision that is not complete is refused by design, because
a second partial edit on top of one with gaps cannot be represented. Ordinary cases left a
revision incomplete, though:

- A file closed empty never counted as complete. `queue_revision` compared the authored ranges
  with `[(0, len)]`, which for a length of 0 is `[(0, 0)]`, while the authored ranges are empty.
  The truncate path already treated a size of 0 as complete.
- The gaps of a partial edit are filled from the content cache, and the cache could be empty or
  out of reach then:
  - The echo of our own change evicted it, taken for someone else's. `rename_remote`,
    `move_remote` and the drain's `move_renaming` did not record an echo, and neither did a
    create made online, so the create's echo took the one the upload recorded. The feed can also
    deliver an event twice, or replay one after a batch out of order, and the second copy found
    the echo already taken.
  - Drive stamps a link's `ModifyTime` on a rename or a move too. The listing after it moved the
    file's mtime, and the cache, keyed by mtime and size, no longer matched.
  - When an upload landed, the drain let go of the staged blob, read the node back, rebased open
    write handles onto it, and only then cached the blob. A handle released in between found
    neither the blob nor the cached bytes.

Either way, the next write open on the file within the drain debounce (`DRAIN_REVISION_DEBOUNCE`,
2 s) failed, until the revision had landed.

**Fix.** `StagedWrite::covers` counts an empty file as complete, at every site that sets the flag.
`Core::changed_remote` records the echo of every rename and move, and `fetch_minted_node` the echo
of every create made online. The event sync skips a node update whose id it applied lately
(`RecentEvents`, now in `pdfs-vfs/src/changes.rs`). `State::intern` keeps a file's mtime, and the size a listing left out, while its
active revision id stays the same. `refresh_after_upload` caches the uploaded bytes before it
rebases open handles, and lets go of the staged blob only after.

**Test:** the unit tests `an_empty_write_covers_the_file_and_a_gap_does_not`,
`a_node_update_seen_again_is_skipped_but_other_events_are_not`,
`a_renamed_file_keeps_its_mtime_until_its_content_changes` and
`a_rename_or_move_drops_the_sdk_copy_and_expects_its_echo`, and the FUSE tests
`a_file_closed_empty_takes_a_second_write_at_once` and
`the_echo_of_our_own_rename_keeps_the_cached_bytes` in `sim::daemon`. The simulation runs no
longer tolerate it.

---

### B122 — A rename across folders fails with `EIO` when the source folder holds the new name

**Status:** Fixed (unverified).
**Found:** 2026-10-03, by the simulation runs (`sim::run`, profile one-client-lan, seeds 1, 7
and 10). A `rename(2)` like `x/f.txt -> z/d` failed with `EIO` while `x/d` existed. The daemon
logged "rename failed" with Drive's `AlreadyExists`.

**Where:** `serve_rename` in `crates/pdfs-fuse/src/filesystem.rs`.

**Cause.** Online, a rename that changes both the folder and the name is done in two calls. It
renames in the source folder first, then moves (`rename_remote`, then `move_remote`). A sibling in
the source folder with the new name makes Drive refuse the first call, although the destination
is free. B46's follow-up already notes that this path was not converted to the single
`move-multiple` request the drain uses. If the rename was replacing a file, B124 follows.

**Fix.** `Core::move_rename_remote` moves and renames in one `move-multiple` request, so the name
only has to be free in the destination. `serve_rename` uses it for every rename across folders,
and the drain uses it in place of its own `move_renaming`.

**Test:** the FUSE test `a_rename_across_folders_ignores_the_new_name_in_the_old_folder` in
`sim::daemon`. The simulation runs no longer tolerate it.

---

### B481 — A built-in pattern turned off and on again overrides the user's exceptions

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the Sync page of the settings
**Where:** `add_global_pattern` in `crates/pdfs-core/src/syncignore.rs`

**Repro:** In Preferences → Sync → Excluded Files, add `!keep.tmp`. Turn the built-in `*.tmp` off and on again. `keep.tmp` is
not synced any more. `pdfs sync ignore remove` and `add` do the same.

**Cause.** The last pattern that matches a file decides, and a pattern that was turned on went to the end of the list, after
the exception. The list also no longer equalled the built-in one, so it was saved, and patterns that a later release adds
would not have applied.

**Fix.** A built-in pattern goes back to its place among the built-in ones. The settings, **Add Pattern** on the Sync page
and `pdfs sync ignore add` share the code for it.

**Test:** `syncignore::tests::a_built_in_pattern_turned_off_and_on_leaves_exceptions_in_force`.

---

### B121 — A move right after a rename fails with `EIO`, and a rename across folders takes seconds

**Status:** Fixed (verified 2026-12-27: "regression B121" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-10-03, in the journal of the account run on flaky Wi-Fi. Each change answered
correctly, but slowly. One rename and move through the mount collected 13 `operation failed …
method=PUT status=422` warnings over 8.2 seconds, and another collected 7 over 3.9 seconds. Each
one was a request that Drive refused as out of date and the daemon tried again half a second
later.

**Where:** every remote rename and move: `serve_rename` in `crates/pdfs-fuse/src/filesystem.rs`,
the control `rename` and `move_to` in `crates/pdfs-fuse/src/lib.rs`, `move_between` in
`crates/pdfs-fuse/src/relocate.rs`, and the drain's renames and `move_renaming` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** A rename or move sends the node's current name hash as `OriginalHash`. The SDK takes
it from its entity cache before the hash in the link it has just fetched. Its own rename and move
do not update that cache entry. Only the event feed's echo of the change drops it, and the daemon
polls the feed every 10 seconds (`POLL_INTERVAL`). Until then, each rename or move of the same
node sent the old hash. A rename across folders, which is a rename and then a move, was refused
until the next poll, and the retries from B111 hid that as latency. A plain move was not retried
at all. When it came within the poll interval, `mv a b && mv b dir/` through the mount failed with
`EIO`, and `pdfs rename` followed by `pdfs move` failed with Drive's "out of date" error.

**Fix.** `Core::forget_sdk_node` passes the SDK the event its own change will echo, which drops
the cached node. Every rename, and every move but the drain's, goes through `Core::rename_remote`
or `Core::move_remote`. Both drop the entry once the change has landed, and before each retry of a
request Drive called out of date. The drain's `move_renaming` drops it once its move lands.

**Test:** the unit tests `a_rename_or_move_drops_the_sdk_copy_and_expects_its_echo` and
`every_remote_rename_and_move_rides_out_a_stale_hash`. On the account run, "regression B111" and
"regression B113" should show no `status=422` warnings.

---

### B120 — A file queued in a folder that has just landed is put off by five seconds

**Status:** Fixed (unverified).
**Found:** 2026-10-02, in the journal of the account run on flaky Wi-Fi. A folder made while the
link was down was queued as a mkdir. When it landed, the journal logged `pending create landed …
kind=mkdir`, and right after it `re-interned an authority missing from the local tree; retrying`
and `pending operation deferred … reason="the node was missing locally and has been re-read"` for
a file queued inside it. The file landed on the next recheck. No bytes were lost.

**Where:** `Db::finish_create` and `Db::remap_local_uid` in `crates/pdfs-core/src/db/ops.rs`, and
`adopt_real_uid` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** When a queued create landed, `finish_create` repointed the queued children at the real
uid and deleted the placeholder's row in one transaction. The real node's row was only written
later, by `adopt_real_uid`, after it had read the node back from Drive. A drain worker that picked
up a child in between found no row for its parent. It read the folder again from Drive and put
the child off by one recheck (`DRAIN_ACCESS_RECHECK`, 5 seconds).

**Fix.** `adopt_placeholder_row_tx` in `crates/pdfs-core/src/db/nodes.rs` hands the placeholder's
row to the real uid in the same transaction, along with the rows below it, and drops the old row
from the search index. `adopt_real_uid` writes the server's copy over it later. A row that the
real uid already has, from the event stream, is newer and is kept.

**Test:** the db tests `a_landed_folder_keeps_a_row_until_the_server_copy_replaces_it` and
`a_landed_placeholder_never_overwrites_the_server_copy`. The suite cannot queue a mkdir on demand,
because a mkdir online is made at once even while sync is paused. Instead, `--journal-check`
now counts `re-interned an authority missing from the local tree` as an error, so a run that goes
offline catches this race, and B117, if either comes back.

---

### B119 — Reading a file just written through the mount needs the network

**Status:** Fixed.
**Found:** 2026-10-02, by the account run on flaky Wi-Fi, which crashed at its very end. The
run's last step reads back a file it wrote to compare digests. The Wi-Fi had dropped, the read
waited for `open_revision` for 120 seconds and then failed with `EIO`, and the suite stopped with
an `OSError` traceback.

**Where:** the landed-upload path of the drain in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** Once an upload landed, the drain kept the staged bytes as cached content only for a
pinned file. For any other file it discarded them, and then dropped the reader too. The next read
of a file that had just been written therefore downloaded it again, and without a link it could
not.

**Fix.** After the upload, `refresh_after_upload` reads the node back and now returns it. The
staged blob becomes the file's cached content, linked rather than copied, and stamped with the
mtime and size of the revision just read back, so the cache treats it as current. A file larger
than a sixteenth of the cache budget (`LANDED_KEEP_SHARE`, 320 MiB of the default 5 GiB) is still
discarded unless it is pinned, so one large upload cannot push the rest of the cache out. Nothing
is kept when the read-back fails or reports a different size. The suite records a failed end-of-run
read-back as a failed check instead of crashing.

**Found again** on 2026-10-03, by "regression B119" on an account run over a slow link (uploads of
a few bytes took 1.4 seconds). The case failed with "block.bin not cached after the upload" at the
same second the journal logged that upload as landed.

**Cause, second part.** The drain retired the op first, and only then read the node back and
linked the blob into the cache. For that one round trip the status reported an empty queue for a
file that was not yet cached. Anything that waits for an empty queue before reading could still
need the network.

**Fix, second part.** `Core::landing_uploads` counts an upload from just before its op is retired
until its bytes are cached, and the status adds it to `pending_uploads`. The status reads the
queue before the count, so it always sees the upload in one of them. The op still goes first: an
op restored after a crash would re-send a revision this daemon has not yet recorded as its own,
and `revision_conflict` would keep it as a conflict copy.

**Found again** on 2026-12-24, by "regression B119" in one of six account runs of the code
for 4.5.0. It then passed 12 of 12 times when run without the rest of the suite.

**Cause, third part.** A listing of the folder that is on the wire while a create lands adds the files
that left the queue meanwhile (B166), as their rows have them. Until the tree has Drive's answer, the
row has the time the file was made here and no revision. The landing then put Drive's time into the
tree and stamped the cached bytes with it, and the listing put the older row back over it. The bytes
no longer matched the tree, so the file counted as not cached and was downloaded again. Only a file
whose two times differ by a second or more shows it.

**Fix, third part.** `State::keep_revision_mtime` keeps what the tree has of a file at a revision when
a node read without one arrives for it: a file does not lose its active revision, so that node is
older.

**Test:** the simulation test `a_listing_taken_while_a_create_lands_keeps_the_file_cached` (failed
before the third fix), the drain tests
`a_landed_upload_stays_cached_unless_it_would_crowd_the_cache_out` and
`a_landing_upload_counts_until_its_guard_goes`, `a_landed_upload_stays_pending_until_its_bytes_are_cached`
in `lib.rs`, and the acceptance case "regression B119", which writes two files, waits for the
queue and expects `pdfs ls` to list both as cached.

**Verified:** on 2026-12-24 "regression B119" passed in all five places it ran in, in a full acceptance run
on two accounts with the third fix.

---

### B118 — Creating a file or folder through the mount can fail with `ENOENT` although it was made

**Status:** Fixed (unverified).
**Found:** 2026-10-02, by the account run on flaky Wi-Fi. In the first on-demand folder, case 14
failed in its sqlite step with "unable to open database file", and case 15 failed in `mkdir`
with `FileNotFoundError`. In both, the file or folder had been made on Drive.

**Where:** `serve_create` and `serve_mkdir` in `crates/pdfs-fuse/src/filesystem.rs`.

**Cause.** After a create or mkdir succeeds, the mount reads the new node back to answer the
kernel. Drive can answer the create before its listing returns the new node. The read-back then
came back empty, which `fetch_node` reports as `ENOENT`, and the mount passed that on with nothing
in the log. The program saw its create fail for something that existed.

**Fix.** `Core::fetch_minted_node` asks again after 250 ms and after one more second
(`MINTED_READ_BACK_DELAYS`). If the node still cannot be read, the mount queues the create as it
does offline (`queue_local_node`), and the drain adopts the existing node by its name. The program
gets its file or folder either way. `pdfs mkdir` uses the same read-back, and when it still misses
it says that the folder was made but is not listed yet, instead of reporting that it does not
exist.

**Test:** none that replays it on demand, since the gap depends on Drive. The affected acceptance
cases ("application workloads" and "block boundaries") fail when it comes back.

---

### B117 — An upload queued for a file `pdfs move` moved is listed by its raw id and put off once

**Status:** Fixed (verified 2026-10-03: "regression B117" passed in My files on the account run,
and its journal had no deferral).
**Found:** 2026-10-02, while verifying B113 live. Three files were moved with `pdfs move` while
their uploads were queued. Until each upload landed, `pdfs sync queue` listed it by its node id
instead of its new path. After the resume, the first attempt of each logged `pending operation
deferred … reason="the node was missing locally and has been re-read"`, and the upload landed on
the next recheck, about 8 seconds later. No bytes were lost.

**Where:** `settle_source` in `crates/pdfs-fuse/src/relocate.rs` and `Core::rename` in
`crates/pdfs-fuse/src/lib.rs`, which forget the node. `pending_op_infos` in
`crates/pdfs-fuse/src/queue.rs`, and `resolve_unknown_authority` in `crates/pdfs-fuse/src/drain.rs`.

**Cause.** `State::forget` deletes the node's row as well as its entry in memory, so the mounts
re-listed it under its new path. Until a listing brought the row back, nothing local knew the
node. `pending_op_infos` then had no path for the queued op and fell back to its name, or to the
raw uid. The drain's access check found no node either. It re-read the node from Drive, stored it
and put the op off to the next recheck instead of going on with it. `pdfs rename` forgot the node
the same way.

**Fix.** `pdfs move` and `pdfs rename` move the node instead of forgetting it
(`Core::relocate_everywhere`). Each mount that has the destination folder moves the node in place
with `State::relocate`, which keeps its inode and writes its row through. A mount without the
destination drops the node from memory only and keeps the row. When no mount had the node, its
row is moved directly. Both names are invalidated in the kernel, as B114 needs.

**Test:** the fuse test `a_control_move_keeps_the_node_and_its_row_and_drops_the_old_name`, and
the acceptance case "regression B117". It pauses sync, rewrites an uploaded file and moves it with
`pdfs move`. It checks the path `pdfs sync queue` shows for the upload, and looks in the journal
for a deferral of the node after the resume.

---

### B116 — Trashing a folder keeps the queued creates in its subfolders

**Status:** Fixed (verified 2026-10-03: "regression B116" passed in My files on the account run).
**Found:** 2026-10-02, by the first live run of the acceptance case "regression B113". That
version wrote `*.part` files, which park their create until a rename instead of minting the file
(B70). It moved one of them, still named `moved.part`, into the subfolder `b113/moved here` and
then hung, waiting for a queue that held a parked op. The run was interrupted, and its cleanup
trashed the test root with `pdfs rm` and deleted it permanently. The parked create stayed queued
and kept its staged bytes. The cleanup reported it as left over (`queued create #2 for
…/b113/moved here/moved.part`).

**Where:** `drop_doomed_ops` in `crates/pdfs-core/src/db/ops.rs`, which
`Core::discard_queued_ops` runs when a folder is trashed.

**Cause.** The ops removed with a folder are those for the folder and for the nodes queued below
it through `pending_op.parent_uid`, plus the revisions of every file the node tree places below
it (B102). A create for a file inside a *real* subfolder is neither: its parent is not a queued
node, and the tree only contributes revisions. Such a create comes from a transient name, or
from a file created offline in a folder that already exists on Drive. A parked one stays queued
for good, holding its bytes. One that is due would run into a trashed parent, and by the code the
drain then re-homes it to the root (`parent folder is gone remotely; creating in the root
instead`), so the file would reappear in My files after its folder was trashed. Only the parked
case has been seen.

**Fix.** `drop_doomed_ops` also takes the queued creates and mkdirs whose parent is anywhere in
the node tree below the folder, together with everything queued below those.

**Test:** the db test `trashing_a_folder_drops_the_queued_creates_in_its_subfolders`, and the
acceptance case "regression B116", which replays the due case. With sync paused, it writes a
`*.part` file two folders below a new folder and renames it to its final name, so its create is
queued and due. It then trashes the folder with `pdfs rm` and expects the create gone. It restores
the folder before sync resumes, so a create that wrongly stayed lands where the file was written,
and fails if the file shows up in the root anyway.

---

### B482 — A setting that could not be saved looks changed

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the Sync page of the settings
**Where:** `change_patterns` and `wire_sync_prefs` in `crates/pdfs-gui/src/app/pages/preferences_sync.rs`

**Repro:** Make `config.json` unreadable as JSON, or its folder read-only. In Preferences → Sync, turn a built-in pattern
off, or change what happens to identical conflict copies. A message says that it was not saved, but the control stays on the
new choice.

**Cause.** The controls were set from the file when the page was opened, and not after a failed save.

**Fix.** They go back to what still applies.

**Test:** None. Read in the code.

---

### B115 — `pdfs ls` shows a file's encrypted size

**Status:** Fixed (verified 2026-10-03: "regression B115" passed in My files on the account run).
**Found:** 2026-10-02, while verifying B88 live. `pdfs ls ~/Downloads/pdfs-b88-test` listed the
6-byte `note.txt` as 57 bytes, and listed `tickets.pdf` as 202316 bytes where the mount's `stat`
said 202257. The acceptance case "open B115" then showed it for every file it wrote, in My files
and in an on-demand folder, right after the upload and again after `pdfs refresh`: 6 bytes listed
as 57, 4097 as 4150, and 4 MiB + 7 bytes (4194311) as 4194421. The mount's `stat` had the real
sizes throughout.

**Where:** `node_size` in `crates/pdfs-fuse/src/lib.rs` and `crates/pdfs-core/src/db/nodes.rs`.

**Cause.** `node_size` reports the node's `claimed_size` and falls back to
`total_size_on_storage` when it has none. That is the size on Drive's storage: encrypted blocks
plus their signatures. A folder is first listed without claimed sizes, to be quick, and the real
sizes are fetched for the whole listing in the background. `stat` through the mount waits for that
fetch. `pdfs ls` and the app's file browser read the listing straight away, so they showed the
encrypted sizes until it landed.

**Fix.** `Core::list_dir`, which serves both, waits for the listing's size fetch first
(`settle_listing_sizes`), for at most `SizeUpgrade::WAIT` (10 seconds), as `stat` does. Offline it
does not wait, since the fetch cannot succeed.

**Test:** the fuse tests `a_listing_for_the_cli_settles_sizes_before_reading_them` and
`a_listing_waits_for_the_whole_size_batch_but_not_forever`, and the acceptance case
"regression B115". It compares the sizes `pdfs ls` reports with the written ones, after the upload
and again after `pdfs refresh`.

---

### B114 — A name `pdfs rm` or `pdfs rename` took away still resolves for up to 30 seconds

**Status:** Fixed (verified 2026-10-03: "regression B114" passed in My files on the account run).
**Found:** 2026-10-02, while verifying B88 live. After `pdfs rm ~/Downloads/pdfs-b88-test` the
folder was gone from `ls ~/Downloads`, but `ls -d ~/Downloads/pdfs-b88-test` still found it for
up to 30 seconds. `~/ProtonDrive` behaves the same, so B88's routing did not cause it.

**Where:** `Core::rename` and `Core::delete` in `crates/pdfs-fuse/src/lib.rs`, and the `TTL` the
kernel gets for entries in the same file.

**Cause.** Both change Drive, forget the node and drop the parent's listing, but never tell the
kernel. The kernel cached the name's lookup for `TTL`, 30 seconds, and answers from that cache
until it expires. A rename or unlink through the mount has no such gap, because the kernel made
that change itself. `pdfs move` already sends `inval_entry` for its destination
(`settle_dest` in `crates/pdfs-fuse/src/relocate.rs`); its source was not checked.

The account run on flaky Wi-Fi on 2026-10-02 hit it in another place. "regression B111" renamed
a file with `pdfs rename` and straight back, and then failed with `FileNotFoundError`: the
kernel still pointed the first name at the inode the rename had forgotten.

**Fix.** `pdfs rm` forgets the node in every mount and sends each kernel session a delete notice
for the name (`Core::forget_everywhere`). `pdfs rename` and `pdfs move` invalidate the old and the
new name (`Core::relocate_everywhere`, see B117). The notices go out after the mount's lock is
released.

**Test:** the acceptance case "regression B114" removes one file with `pdfs rm` and renames another
with `pdfs rename`, then checks at once that neither old name resolves. It reproduced in My files
and in an on-demand folder before the fix.

---

### B113 — A new file moved before its upload drains lands as a conflict copy of itself

**Status:** Fixed (verified 2026-10-02).
**Found:** 2026-10-02, on the production account. aria2 downloaded two seasons into the on-demand
`~/Downloads`. The episodes were moved into `Videos/anime/…` while their uploads were still
queued. 45 of 48 landed as `(sync-conflict …)` copies next to a 0-byte original, each with
`the remote revision changed under the queued write (expected 0 bytes at mtime 1790955809, found 0
at 1790956593)`. The three that drained before the move uploaded normally.

**Where:** `serve_create` in `crates/pdfs-fuse/src/filesystem.rs`, `adopt_real_uid` in
`crates/pdfs-fuse/src/drain.rs`.

**Cause.** The handle a create opens is based on the empty file the server mints, but it was
given no revision id. B69 keys the drain's conflict check on the revision id, and without one it
falls back to `(mtime, size)`. The node's mtime is the link's modify time, which the server
advances on a move or rename. So a new file moved before its first write drained looked like
another device had changed it. A file created offline had the same gap in another place: a handle
still open when its queued create landed kept the placeholder's local-clock mtime and no revision
id.

**Fix.** `WriteHandle::created` takes the minted node's revision id along with its mtime. When a
queued create lands, `adopt_real_uid` rebases the handles still open on it onto the new node,
as `refresh_after_upload` already does after a sealed upload. Both go through
`WriteHandle::rebase_onto`.

**Verified live (2026-10-02)** on the installed daemon, in a scratch folder in `~/Downloads`. A
`pdfs move` advanced an empty file's server mtime from 1790962386 to 1790962408, the change the old
check took for another device's edit. With sync paused, three 16 MiB files were written and moved
into a subfolder while their uploads were queued. After the resume all three logged `pending upload
landed`, with no conflict warning or copy, and they read back at their exact sizes. Each upload was
put off once after the move (`the node is missing locally and was re-read`) and landed on the
retry about 8 seconds later. Meanwhile `pdfs sync queue` showed raw ids instead of the new paths.
Both are filed as B117. Not verified live: a file created offline that is still open when its
create lands. Only the unit test covers that half. The acceptance case "regression B113" replays
the online order through the mount, with a rename and a move, and passed in My files and in an
on-demand folder.

---

### B112 — Folders shared by the same person disappear from Shared with me

**Status:** Fixed (unverified).
**Found:** 2026-09-30, reported in #25. An account with several accepted shares from one other
account listed only some of them, in both the control listing and the FUSE mount. The journal
showed `skipping undecryptable node ... failed to decrypt: missing key`. Each missing folder
opened on the Proton Drive website and resolved when the SDK was asked for it alone.

**Where:** `proton-drive-rs` 0.7.1, `enumerate_nodes_detail`, which serves both
`enumerate_nodes` and `enumerate_nodes_light`. The app hit it in `list_shared_with_me`
(`crates/pdfs-fuse/src/sharing.rs`) and in the shared-root listing in
`crates/pdfs-fuse/src/lib.rs`.

**Cause.** The SDK cached parent keys per batch by the link's parent id. Every share root has
no parent, so all roots on one volume shared the `None` entry, and the roots after the first were
decrypted with the first root's share key (proton-sdk-rs#2).

**Fix.** Require `proton-drive-rs` 0.7.2, which names each key `Parent(folder)` or `Root(link)`.
No app code changes. The app-side workaround in #25, one SDK call per root, is not needed.
Unverified: no account with several shares from one owner has listed through 0.7.2 yet.

---

### B111 — Renaming a file back right after renaming it fails with EIO

**Status:** Fixed (verified 2026-12-27: "regression B111" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-29, by the acceptance case "unusual but legal names", on My files and on the
on-demand folder. The case renames each file to `renamed-N` and back at once. One rename back per
run failed with `EIO`, and the journal showed `rename failed ... proton api error
InvalidRequirements (http 422): This file or folder was out of date, rename failed.`

**Where:** every remote rename: `serve_rename` in `crates/pdfs-fuse/src/filesystem.rs`,
`drain_rename_in_place` in `crates/pdfs-fuse/src/drain.rs`, and the control `rename` in
`crates/pdfs-fuse/src/lib.rs`.

**Cause.** The SDK's `rename_node` sends the node's current name hash as `OriginalHash`. Right
after a rename of the same node, it still sent the old one. Drive then refuses the request as out
of date. The daemon reported this at once as `EIO`, although the same request succeeds a moment
later. The old hash comes from the SDK's entity cache, not from the server (see B121).

**Fix.** All remote renames go through `Core::rename_remote`. It retries a rename that fails with
`InvalidRequirements` up to 20 times, half a second apart, the same window the move after a
rename already uses. Any other error still returns at once.

**Test:** the acceptance case "regression B111" renames a file there and back eight times through
the mount, and three times with `pdfs rename`, and checks its name and content after each round.

---

### B110 — A read that settles a provisional size deadlocks on its own page lock

**Status:** Fixed (unverified).
**Found:** 2026-09-29, by the acceptance case "application workloads", which timed out on My
files and on the on-demand folder on a fast network. The journal showed `a fuse worker has held
the same job for a long time worker=pdfs-fuse-8 job=read` growing past 700 s with no network
error. `/proc/<pid>/task/*/wchan` put that worker, and one more, in `__folio_lock`, while the
daemon had no file on any mount open.

**Where:** `crates/pdfs-fuse/src/lib.rs` (`Core::apply_size_upgrade`).

**Cause.** B100 made `read` settle a provisional size before it fetches, through
`resolve_provisional_size` and `apply_size_upgrade`. That function tells the kernel about the new
size with `inval_inode(ino, 0, 0)`, which also drops the file's page cache. The kernel holds the
page lock of the read being served until the daemon replies. The invalidation waits for the same
lock, on the thread that has to send the reply, so neither ever finishes. The process that
issued the read hangs, and so does anything else that touches those pages.

**Fix.** The size upgrade invalidates attributes only (`offset -1`). A size upgrade does not
change content, so the page cache has nothing stale to drop. A daemon already stuck this way
needs a restart.

---

### B483 — Half a street map tile stays in the cache as a hole in the map

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the map of the Photos page
**Where:** `Worker::load` in `crates/pdfs-gui/src/app/pages/map/tiles.rs`

**Repro:** Turn on the online map and let the disk run full, or stop the app, while tiles come in. The tile being written
stays half on disk and is used until OpenFreeMap publishes its next build. It draws as nothing, or as empty land.

**Cause.** The file was written in place, so another reader could see part of it, and a write that did not finish left that
part behind. Past zoom 14 a whole screen of tiles is drawn from the same few files. Up to six of them asked for one file at
once, and each fetched it from OpenFreeMap and wrote it.

**Fix.** A tile is written to a temporary file and renamed. One request at a time loads a file, and the others then find it
in the cache.

**Test:** `map::tiles::tests::tiles_drawn_from_one_file_fetch_it_once_and_whole`, against a local server.

---

### B109 — A re-listing shrinks a file that is open for writing, and SQLite reads it as malformed

**Status:** Fixed (unverified).
**Found:** 2026-09-29, by the acceptance case "application workloads" on My files. It failed
several runs in a row with `database disk image is malformed` at the `SELECT COUNT(*)` right
after a 500-row insert, and the daemon logged nothing. A diagnosis added to the case showed
`workload.db` at 0 bytes while SQLite still held it open with 16 KiB written.

**Where:** `crates/pdfs-fuse/src/state.rs` (`State::keep_open_write_size`, called from
`intern_mem_with_access`), the local-uid remap in `crates/pdfs-fuse/src/drain.rs`, and the size
upgrade in `crates/pdfs-fuse/src/lib.rs`.

**Cause.** An online create seals an empty file on Drive. Until the last close, the written
bytes live only in the open handle, and the entry's size is the handle's. Any re-listing of the
parent re-interned the node from Drive, which replaced that size with 0. Such re-listings come
from event echoes and sibling creates, and SQLite's journal is one. The kernel then got size 0
from `getattr` and ended SQLite's reads at EOF without asking the daemon, so the database read
back as empty pages. Queued writes were already protected (B11); open handles were not.

**Fix.** A node that has an open write handle keeps the handle's size and its local mtime when
a listing, a size upgrade or a create landing replaces its entry. After the last close, the
queued write takes over as before.

---

### B108 — A file deleted during a mirror pass puts the sync folder in `error`

**Status:** Fixed (unverified).
**Found:** 2026-09-29, by the account run of `scripts/fuse-acceptance.sh --quick`. It stopped with
`sync folder … entered error` before the managed-move phase. At the same time the journal
showed `sync: step failed; continuing error=open …/workloads/tree.tar: No such file or directory`
for eleven files. The contract suite had removed its `workloads` tree while the mirror pass
was still uploading it.

**Where:** `crates/pdfs-fuse/src/sync.rs` (`upload_new`, `upload_revision`, `open_to_upload`).

**Cause.** A pass plans its uploads from a scan and runs them later. When a planned file was
deleted in between, opening it failed with `NotFound`. That counted as a failed step, so the pass
ended in `error` and logged "item(s) failed; will retry" for files nobody wanted any more.

**Fix.** An upload whose local file is gone when it starts is skipped (`Applied::Vanished`) and
does not count as an error. The next pass sees the deletion and handles it like any other.
Other open failures are still errors.

---

### B107 — One read on a stalled connection hangs the reading program for half an hour

**Status:** Fixed (unverified).
**Found:** 2026-09-29, by the acceptance case "application workloads" on My files, which hit its
180 s timeout. The journal showed `a fuse worker has held the same job for a long time
worker=pdfs-fuse-10 job=read` from `age_secs=124` up to `age_secs=2059`. Event polls in the
same window failed with `HTTP transport error` after 91-103 s.

**Where:** `crates/pdfs-fuse/src/reads.rs` (`Core::read_range_remote`, `READ_FETCH_TIMEOUT`).

**Cause.** The SDK bounds each request (30 s for the API, 300 s for a storage block) and retries
failed ones, but nothing bounds a whole read. A read can need a block table, several blocks and a
repair, each with its own retries. On a connection that stalled without dropping, one `read`
held its FUSE worker for about 34 minutes, and the program that issued it could not be
interrupted for that time.

**Fix.** The network part of a read now has a 120 s deadline. When it passes, the read fails
with `EIO`, the file's revision reader is dropped so the next read starts fresh, and blocks that
already arrived stay cached for the retry. A single read is at most a few 4 MiB blocks, so this
only fails a read on a link slower than about 70 KB/s. A block repair that has to download a
large file whole can also hit the deadline on a slow link; pinning the file avoids that.

The first version of this fix built the timer on the FUSE worker thread, outside the runtime.
Every read that went to the network panicked with `there is no reactor running`, and the kernel
got `EIO`. The next account run failed 11 cases on My files this way. The timer is now built
inside `block_on`, and a unit test runs that pattern from a thread without a runtime.

---

### B106 — Saving over a file that was just read fails with "already exists"

**Status:** Fixed (unverified).
**Found:** 2026-09-29, by the acceptance case "application workloads" on an on-demand folder,
after installing the B104 fix: `OSError: [Errno 5]` from `os.replace` in the editor-save loop,
at the third save. The journal had `rename failed … AlreadyExists (http 422): A file or folder
with name already exists` from `rename_node`.

**Where:** `crates/pdfs-fuse/src/lib.rs` (`Core::remove_replaced`,
`Core::withdraw_queued_ops`), `crates/pdfs-fuse/src/filesystem.rs` (`trash_child`,
`finish_release`), `crates/pdfs-fuse/src/drain.rs` (`Core::drain_revision`).

**Cause.** A regression from B104. The save loop writes a temporary file, renames it over the
document, and reads the document back. `close()` returns before the daemon sees the release, so
at the next save the replaced file still counts as open. B104 then left its queued upload in
the queue until the final close, and the drain could send it after the file had been trashed.
The next rename onto the name was refused. `unlink` of an open file had kept its queued upload
the same way.

**Fix.** A file trashed or replaced while open now loses its queued ops at once, and an upload
already under way is cancelled. Only the staged bytes stay, because the open handle reads them,
and they are deleted at the final close. A drain worker that claimed the op before it was
withdrawn checks that the op still exists before it sends any bytes.

---

### B105 — A file deleted while its upload is in flight comes back as a conflict copy

**Status:** Fixed (unverified).
**Found:** 2026-09-29, in the daemon journal of an acceptance run on the account. During the
SQLite workload two `queued write conflicts; keeping a conflict copy` warnings named files called
`recovered-XrPUSW5W` and `recovered-JbZM_pWK`, with the reason `the file was trashed remotely`.
Each was followed by `pending upload failed; will retry` and `No such file or directory`.

**Where:** `crates/pdfs-fuse/src/drain.rs` (`Core::drain_revision`),
`crates/pdfs-core/src/db/ops.rs` (`Db::op_exists`).

**Cause.** SQLite writes, syncs and deletes its journal file within milliseconds. The sync
queues an upload of the journal. The delete trashes the node and drops that queued upload, but a
drain worker that already holds the op carries on. It then asks the server about the node,
finds it trashed, and treats the trash as another device's change: it tries to upload the bytes
as a conflict copy. The tree has already forgotten the node, so the copy is named `recovered-…`
and placed in the Drive root. Here the blob was already gone and the attempt failed, but with
the blob still on disk the copy would land.

**Fix.** Before keeping a conflict copy, the drain checks that its op is still queued. When the
op is gone, the write was withdrawn by the delete, or superseded, while the worker held it, and
it is dropped. The check goes by op id, which the next op queued can take over (B133).

---

### B104 — Reading a file that was replaced by a rename fails with `EIO`

**Status:** Fixed (unverified).
**Found:** 2026-09-29, by the acceptance case "rename patterns" on My files and on an on-demand
folder: `OSError: [Errno 5] Input/output error` at
`os.pread(reader, 64, 0)` after `os.replace(replacement, target)` with `reader` open on `target`.
The mirror folder, a local disk, passed.

**Where:** `crates/pdfs-fuse/src/lib.rs` (`Core::remove_replaced`).

**Cause.** A rename over an existing file first trashes that file, because Drive has no atomic
replace. That step forgot the replaced inode outright and evicted its cache and reader, even
when a handle was still open on it. The next read through that handle found no inode and
failed. `rename(2)`, like `unlink(2)`, keeps a replaced file readable through the handles
already open on it. The unlink path (`trash_child`) already did this, but the rename path
did not.

**Fix.** `remove_replaced` now handles an open victim as `unlink` does. It keeps the inode as
an unlinked entry, and leaves its cache and reader to the final close. That applies both to a
node the server knows and to one whose create is still queued. Its queued ops at first also
waited for the final close; B106 moved them back to the trash.

---

### B484 — Tiles of the other map stay after switching between the online and the offline map

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the map of the Photos page
**Where:** `PlacesMap::start_tiles` in `crates/pdfs-gui/src/app/pages/map/mod.rs`

**Repro:** Turn the online map off in Preferences while its tiles are still coming in. Those under way are shown on the
offline map.

**Cause.** The tile worker finishes what it has begun after the map has let go of it, and its tiles went to whichever map was
shown by then.

**Fix.** What an earlier worker still finishes is dropped.

**Test:** None. Read in the code.

---

### B103 — One stuck trash refresh freezes the trash listing until the daemon restarts

**Status:** Fixed (unverified). The hang itself has not been reproduced on purpose.
**Found:** 2026-09-29, while timing the acceptance suite's wide-directory case. Its cleanup trashed
the test folder, then waited for it to show up in the trash so it could delete it permanently. It
never did. From 06:55 UTC on, every trash listing logged `trash refresh still running; answering
with what has materialized` and returned the same 362 entries. No `trash refresh: enumerated` line
followed, so the first server call of the refresh never returned.

**Where:** `crates/pdfs-fuse/src/lib.rs` (`Core::refresh_trash`, `within_trash_call`).

**Cause.** Trash refreshes are single-flight: a request joins the refresh already running instead
of starting another. The refresh awaited its server calls with no deadline, so one call that
never returned kept the flag set forever. Every later request joined it, waited out its 20 s
budget, and answered with the stale listing.

**Fix.** Each server call of a refresh (`enumerate_trash_node_uids`, and each `enumerate_nodes`
chunk) fails after `TRASH_CALL_TIMEOUT` (120 s). The refresh then ends with an error, clears the
flag, and the next request starts a fresh one.

---

### B102 — Removing a folder leaves the queued uploads of the files inside it

**Status:** Fixed (verified 2026-12-27: "regression B102" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-29, after the account run that found B101. Its cleanup removed both test roots
and reported "nothing left behind", but `pdfs sync queue` still listed two `revision` ops for
`pdfs-acceptance-…/boundaries/reshaped`, each holding about 8 MiB of staged bytes. They retried
against the trash forever ("the share has not been writable for 300s").

**Where:** `crates/pdfs-core/src/db/ops.rs` (`drop_doomed_ops`, used by
`Db::replace_ops_with_trash` and `Db::delete_ops_for_uid`), `crates/pdfs-fuse/src/lib.rs`
(`Core::delete`, `Core::release_dropped_ops`).

**Cause.** Two gaps.

- **The queue could not see which files a folder holds.** Removing a node dropped the ops for it
  and for anything *queued* beneath it, found through `pending_op.parent_uid`. Only `create` and
  `mkdir` ops carry a parent, so a `revision` of a file that already existed remotely was never
  found, however deep in the removed folder it sat.
- **`pdfs rm` dropped nothing at all.** The control socket's delete trashed the node remotely but
  left every op queued for it, unlike an unlink through the mount.

**Fix.** Removal also follows the node tree (`nodes.parent_uid`) and drops the `revision` ops of
every file below the node, with their blobs, pending entries and in-flight uploads. Queued renames
below it are kept: one that moved a node into the folder still has to land for the node to go to
the trash with it. `pdfs rm` now drops the queued ops once the remote trash succeeds. The
acceptance janitor lists the daemon queue after cleanup and reports any op still naming one of its
roots as a leftover.
Regression test: `trashing_a_folder_drops_the_queued_revisions_of_files_below_it`.
The acceptance case "regression B102" pauses sync, rewrites a file two folders down in each of
two folders, and removes one folder with `pdfs rm` and the other with `rm -r` through the mount.
Neither revision may stay queued.

---

### B101 — A shrunk file written past its end gets old bytes back, or fails with `EIO`; a write during a create's upload is lost

**Status:** Fixed (verified 2026-12-27: "regression B101" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-29, by the new acceptance case "block boundaries and overwrites that change
the block count". It failed with `Input/output error` in My files and in an on-demand folder, every
time. The journal had `the revision's block table disagrees with the node size ... fsize=8388611
reader_size=0`, then `pending upload failed; will retry ... gap-fill from base failed: Errno(5)`
on every retry.

**Where:** `crates/pdfs-fuse/src/state.rs` (`WriteHandle::record_write`),
`crates/pdfs-fuse/src/drain.rs` (`Core::drain_local_node`, `Core::retire_create`),
`crates/pdfs-fuse/src/lib.rs` (`Core::enqueue_staged_write`),
`crates/pdfs-core/src/db/ops.rs` (`Db::finish_create`).

**Cause.** Two defects.

- **The hole of a write past the end was not authored.** A write handle tracks which ranges it
  wrote; everything else below the base size is filled from the base when it is committed. A
  grow through `setattr` marks its new tail as written, but a `pwrite` past the end did not mark
  the hole it leaves. After `ftruncate(fd, 4 MiB)` and `pwrite(fd, data, 4 MiB + 10)`, bytes
  4 MiB to 4 MiB + 10 were refilled from the old base instead of reading as zeros. That silently
  restored truncated bytes. When the base was itself a queued revision the remote did not have
  yet, the fill read a revision of the wrong size, and B84's check failed it: `EIO` on read, and
  a drain that retried forever.
- **A write that closed while its file's create uploaded was lost.** The create of a new file
  drains on its own, often while the file is still open. A write that closes meanwhile attaches
  its blob to the create's queue row. When the create landed, the drain deleted that row by id,
  so the server kept the older bytes (often an empty file) and nothing was queued to replace
  them. A handle still open after the create landed carried the placeholder uid, found no create
  to attach to, and failed its `close` with `EIO`.

**Fix.** A write past the end authors the hole (`WriteHandle::record_write`).
`Db::finish_create` retires a landed create in one transaction: if the row now holds a newer blob
than the one uploaded, it becomes a revision of the real uid instead of being deleted. The drain
does this under the `pending` lock, which `enqueue_staged_write` holds from attaching a blob until
it records the pending entry, and then repoints open write handles to the real uid. A write that
still finds the create gone waits for its inode's real uid (`Core::landed_uid`) and queues a
revision against it.
Regression tests: `a_write_past_the_end_authors_the_hole_it_leaves`,
`a_write_attached_while_its_create_uploads_becomes_a_revision`,
`a_create_whose_blob_landed_is_retired`, and the live acceptance cases "block boundaries and
overwrites that change the block count" (now also read back after the queue drains) and
`regression B101`.

---

### B100 — A freshly copied file reads as `EIO` or 53 bytes too big

**Status:** Fixed (verified 2026-12-27: "regression B100" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-29, checking a 222-file copy into `Documents/pi-backup` on 2.7.0. `find -printf
%s` showed 10 small files 52 to 59 bytes bigger than their originals. `cat` of one of them failed
with `Input/output error`, and the journal had `the revision's block table disagrees with the
node size ... fsize=221 reader_size=169` followed by `repair download did not match the node
size`. The node's DB row and `claimed_size` were correct (169). A few minutes later the same files
reported the right size and matched the originals byte for byte.

**Where:** `crates/pdfs-fuse/src/filesystem.rs` (`read`, `serve_open`),
`crates/pdfs-fuse/src/lib.rs` (`Core::upgrade_sizes`, `Core::run_size_upgrade`).

**Cause.** Three things together.

- A listing built from the cheap enumeration (B12) has no `claimed_size`, so a file reports its
  ciphertext size until the size upgrade lands. The upgrade's own documentation said reads were
  unaffected because the revision reader carries its own size.
- B84 made that untrue. `read_block` now treats a revision that disagrees with the size it was
  given as damage: it repairs from the whole-file download, and when that does not match either,
  it fails the read. With a provisional size the two never match, so every read failed.
- `getattr` normally settles the size before answering (B14), which kept this rare. But only
  `MAX_SIZE_UPGRADES` (8) folders may upgrade at once, and past that cap `upgrade_sizes` returned
  nothing. The `stat` was answered with the ciphertext size at once, and nothing retried the
  folder until the next `stat`. A recursive walk over many fresh folders goes past the cap.

A write open had the same fault: its handle started at the provisional size, so the file would
gain the encryption overhead and reading the base would fail.

**Fix.** `read` and a write `open` settle a provisional size before using it
(`Core::resolve_provisional_size`, one node fetch, on the worker that already goes to the
network). A folder past the cap is now queued instead of dropped. When a running upgrade ends,
its thread takes over the oldest queued folder, so at most 8 threads still run.
Regression tests: `a_folder_past_the_cap_is_queued_not_dropped`,
`a_finished_batch_hands_its_thread_the_oldest_queued_one`. The read and open paths need a live
mount and have no unit test; the acceptance case `regression B100` covers them on a real mount.

---

### B99 — Conflict copies in synced folders are logged again on every start and shown as "Resolved"

**Status:** Fixed (unverified). No daemon carrying the change has been restarted against the
affected copies yet.
**Found:** 2026-09-27. The Activity page listed the same six conflict copies every day, e.g.
`Conflict [EMBER] Oshi no Ko S2 - 12 (sync-conflict 1786815864).mkv` with `Differs from … · 24 times
since Sep 20, 13:13 · Resolved`. `find` showed all six copies still on disk, in `~/Videos` and
`~/Documents`. Both are on-demand sync folders. `pdfs conflicts` answered `No conflicts.`. The
journal showed the daemon mounting at 17:29:33, and the entries were stamped 17:30. That is the
sweep's 30-second warmup.

**Where:** `crates/pdfs-fuse/src/sweep.rs` (`flag_conflict`, `Sweeper::sweep_once`),
`crates/pdfs-fuse/src/conflicts.rs` (`list_conflicts`), `crates/pdfs-fuse/src/control.rs`
(`ResolveConflict`).

**Cause.** There were two faults.

- The sweep kept its "already flagged" set only in memory. Every daemon start forgot it, so the
  first pass logged every open conflict again.
- The sweep flags copies anywhere in the account's own tree. `list_conflicts` only reported copies
  below My Files, and resolving only accepted paths under the primary mount. A copy in a synced
  folder was logged but never listed, so the GUI read it as resolved. It also could not be
  resolved from the GUI or the CLI.

**Fix.** `Core::conflict_path` names a copy by its mountpoint-relative path under My Files, or
by its absolute local path inside a synced folder. It reuses the roots that search already
resolves hits through. The listing uses it, and the sweep flags only copies it can name. So the
feed never holds a conflict the listing cannot answer for. `ResolveConflict` routes an absolute
path to the on-demand mount that serves it. For a copy in a mirror folder, it says to edit the
local file instead. Before logging, `flag_conflict` checks the activity log
(`Db::activity_has`), so a restart does not log the same copy again. The copy's name carries its
own timestamp, so the name identifies the copy. No schema change.
Regression test: `activity_has_finds_only_matching_kind_and_target`.

---

### B98 — A superseded upload spins its drain thread forever and shows as "Uploading" at 0 bytes

**Status:** Fixed (verified 2026-12-27: "regression B98" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-23. The Sync page showed `Unconfirmed 654050.crdownload — 0 bytes of 23.8 MiB`
for hours after Brave had finished and renamed the download. `pdfs transfers` listed the same
entry, `pdfs diagnostics` showed every worker idle, and `/proc/<pid>/task` showed `pdfs-drain-1`
in state `R` at 100% CPU, holding a deleted staging blob open.

**Where:** `crates/pdfs-fuse/src/transfers.rs` (`CountingReader::read`).

**Cause.** A write that lands while a revision is on the wire cancels that upload through the
flag `CountingReader` checks before every read. The reader reported the cancel as
`ErrorKind::Interrupted`. Every read loop treats that kind as "try again", including the SDK's
`read_full_block`, and the flag never clears, so the loop never ended. The `TransferGuard` was
never dropped, so the transfer stayed in the registry, and the drain thread was lost until the
daemon restarted. A browser download is the natural trigger: the `.crdownload` file keeps growing,
so each new write supersedes the upload of the previous one.

**Fix.** The cancel is reported as `ErrorKind::Other`, which the SDK turns into an error.
`drain_revision` already recognises a cancelled upload and returns without counting a failure.
Regression test: `a_cancelled_upload_fails_its_read_instead_of_asking_for_a_retry`.
The acceptance case "regression B98" appends to a 64 MiB file while its upload is on the wire. The
superseded transfer has to end, and the file has to land at its full size. The case skips when the
upload finishes before it is seen.

---

### B485 — Ctrl+F leaves the sign-in page while signed out

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the window's shortcuts
**Where:** `install_shortcuts` in `crates/pdfs-gui/src/app/main.rs`

**Repro:** Sign out and press Ctrl+F on the sign-in page. My files opens, with nothing in it and no way back to the sign-in
page.

**Cause.** The shortcut works from every page, and did not look whether anyone was signed in. The other ways to a page do.

**Fix.** The window's shortcuts do nothing while signed out.

**Test:** None. Read in the code.

---

### B97 — Photo refreshes stack up on the control socket, and shutdown turns the resolve pass into a burst of "undecryptable photo" warnings

**Status:** Fixed (unverified) — the daemon carrying the change has not been driven against a real
library yet.
**Found:** 2026-09-19, while reading the journal for issues that were still open. `pdfs diagnostics`
had reported a `Refresh` running for 23 minutes with `in_flight` at 5, and every mount that ended
in a `systemctl --user restart` was followed by ~95 `skipping undecryptable photo` warnings.

**Where:** `crates/pdfs-fuse/src/control.rs` (`Refresh` handler), `crates/pdfs-fuse/src/photos.rs`
(`refresh_timeline`), `crates/pdfs-fuse/src/diagnostics.rs` (`request_kind`).

**Cause.** Two unrelated faults with one symptom each.

The stall: every `Refresh` arm is individually cheap — a directory refresh resolves and
invalidates one listing, a photos refresh clears one state key and spawns the real work — but
nothing stopped several of them running at once. A front end that asks again while the first
refresh is still going gets a second handler that does the whole thing again: `invalidate_photos`,
optionally `photos_mark_all_unresolved` over the entire timeline, `invalidate_albums`. Each of
those takes the database lock the already-running refresh holds for minutes at a time, so the
duplicates queue behind it, hold a control handler slot, and appear as a wedged `Refresh`. The
report could not even say which view was wedged: `request_kind` reads only serde's external tag,
so all three scopes logged as a bare `Refresh`.

The warning burst: `refresh_timeline` resolves photo metadata in chunks and keeps going through
teardown. The runtime is cancelled under it, every decrypt task in flight fails with "task was
cancelled", and the SDK logs one `skipping undecryptable photo` per node. Nothing was corrupt —
the library was fine on the next mount, because `photos_replace` preserves prior metadata and
leaves `resolved_at` null so the next refresh re-reads exactly those photos.

**What changed.** A refresh scope is now single-flight: `RefreshGuard` holds the scope key
(`dir:<path>`, `trash`, `photos`, `photos:full`) for as long as one is being served, and a second
request for that same key is answered `refreshing` immediately instead of repeating the work. A
non-full photos refresh is additionally skipped while `timeline_refreshing()` is true, since that
work outlives the request that started it. `request_kind` now names the scope, so the diagnostics
report says `Refresh(Photos)` rather than `Refresh`. And the resolve loop stops asking for chunks
once `Shutdown::is_stopping()`, logging `stopped` and the resolved-versus-wanted counts on the way
out.

---

### B96 — Staged bytes that name no node are never retired, and are re-announced on every boot

**Status:** Fixed (unverified).
**Found:** 2026-09-19, in the journal: the same "staged bytes belong to no queued upload" warning
appeared once per blob per mount, forever. The staging directory held 138 blobs / 575 MiB, of
which 95 (~445 MiB) referenced no node at all; the oldest were two months old.

**Where:** `crates/pdfs-fuse/src/lib.rs` (`reconcile_staging`).

**Cause.** Startup reconciliation is deliberately conservative: staged bytes are the only copy of
an un-uploaded write, so a blob it cannot match to a queued op is kept rather than deleted. But
"kept" had no end. A blob whose node is gone from the database can never be matched by any future
boot, so the warning was both permanent and per-blob, and the bytes accumulated with no ceiling.

**What changed.** A blob that names no node and whose mtime is older than `STAGING_ORPHAN_RETAIN`
(30 days) is retired, with its size logged. A month is long enough that a write stranded by a bug
can still be recovered by hand. Younger orphans are still kept, but they are now counted and
reported as one aggregated warning with one example path, not one line each.

---

### B95 — A real `index.tmp` is treated as a browser tempfile and parked forever

**Status:** Fixed (verified 2026-12-27: "regression B95" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-19, while working out why 43 uploads were parked. Most of them were
`index.tmp` and `preview.tmp` files from a Google Photos Takeout import — ordinary files whose
final name simply ends in `.tmp`.

**Where:** `crates/pdfs-core/src/syncignore.rs` (`TRANSIENT_SUFFIXES`).

**Cause.** One suffix list served two mechanisms with very different consequences. On a mirror
mount, calling a name transient means "do not reconcile it yet", which is reversible and costs
nothing if wrong. On an on-demand mount it means "park the create until the writer renames it"
(B70) — and a file whose real, final name ends in `.tmp` is never renamed, so the park stands
forever and the bytes never go up.

**What changed.** `.tmp` and `.temp` are out of `TRANSIENT_SUFFIXES`. The remaining suffixes
(`.crdownload`, `.part`, `.partial`, `.download`, `.swp`, `.swx`) belong to writers that always
rename. A `.tmp` write from a program that does rename is still handled — by the rename itself,
which supersedes the create.

**Test:** the acceptance case "regression B95" writes `index.tmp` and `preview.temp` and waits for
the queue, which fails at once on a parked op.

---

### B94 — A parked create has no exit but the rename, so an abandoned one is stuck forever

**Status:** Fixed (verified 2026-12-27: "regression B94" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-09-19, while reading the journal: 43 rows in `pending_op` carried the
`PARK_UNTIL` sentinel, some for weeks. `pdfs status` reported them as parked uploads that never
moved.

**Where:** `crates/pdfs-core/src/db/ops.rs` (`parked_create_ops`, `PARK_EXPIRY_MS`),
`crates/pdfs-fuse/src/drain.rs` (`sweep_parked_creates`).

**Cause.** B70 parks a transient create by writing `PARK_UNTIL` into `next_attempt_at`, and the
only thing that clears it is the transient-to-final rename (`Db::set_create_hold`). If the rename
never happens — the writer crashed, the user deleted the temp file, or the name was never
transient in the first place (B95) — the row is invisible to `claim_next_due_op` and stays in the
queue permanently, holding its staged blob.

**What changed.** The primary drain worker sweeps parked creates when the queue is idle, which is
exactly when a park that has outlived its writer matters. A parked create whose node is gone from
the database has its queued ops discarded. One whose node still exists, that is older than
`PARK_EXPIRY_MS` (1 hour) and that nobody has open, is un-parked rather than dropped — drain
invariant 1 says staged bytes are only dropped once their op has landed, so the sweep lets the
bytes through under the transient name instead of destroying them. An open node is left parked
whatever its age: it is still being written.

**Test:** the acceptance case "regression B94" deletes a `*.part` file whose create is parked and
waits for the create to leave the queue. That is the delete exit. The hour-long expiry is not
driven.

---

### B93 — A photo whose node would not resolve lost its name, and with it its tab and its group

**Status:** Fixed (unverified) — found and fixed while making the timeline refresh incremental
(B92); no library with an undecryptable photo in it has been driven against the fix.
**Found:** 2026-09-19, by reading `photos_replace` before making a refresh skip photos it has
already resolved. Skipping one means writing a `TimelineRow` that carries only the uid and the
capture time, which is exactly the row a failed resolve already produced.

**Where:** `crates/pdfs-core/src/db/photos.rs` (`Learned`, `photos_replace`).

**Cause.** `photos_replace` keeps what a refresh could not learn — ratio, thumbnail verdict, media
type, favourite flag, content hash, photo relation all survive a `None`. The `name` did not:
`Learned` never held it, the SELECT never read it, and the INSERT bound `row.name` straight
through. So a photo the SDK could not decrypt (it logs and skips the node) had its stored name
overwritten with `NULL` on every refresh. That is not a cosmetic loss — both the tab split and the
grouping are derived from the name. `PhotoKind::classify` is extension-first, so a nameless RAW
file classifies as a still photo and leaves the Raw tab; `name_stem` returns `None`, so the RAW and
the JPEG of one shot stop being one shot; and `redate` skips nameless photos outright.

**What changed.** `Learned` carries the name like everything else, and the kind and the group stem
are computed from the carried name rather than the incoming row. A row that *was* resolved is now
authoritative instead: its fields are taken as they are, so a photo unlinked from its main on
another device finally loses its `main_uid` — a carry could never express "the server says none".

---

### B92 — Refreshing the gallery reported "Resource temporarily unavailable"

**Status:** Fixed (unverified) — the daemon carrying the change has not been driven against a real
library yet.
**Found:** 2026-09-19, while checking why a 12,445-photo timeline still showed the pre-grouping
layout after pressing Refresh. `pdfs refresh photos` failed after about two minutes with:

```
Caused by:
    0: io: Resource temporarily unavailable (os error 11)
    1: Resource temporarily unavailable (os error 11)
```

**Where:** `crates/pdfs-fuse/src/control.rs` (`RefreshScope::Photos`),
`crates/pdfs-core/src/control.rs` (`READ_TIMEOUT`, the new `PhotosRefreshStatus`),
`crates/pdfs-gui/src/app/main.rs` (`refresh_then`), `crates/pdfs-cli/src/main.rs` (`cmd_refresh`).

**Cause.** `Refresh { Photos }` awaited `refresh_timeline()` before replying, on the reasoning that
somebody who presses Refresh wants the truth rather than a stale page. But the refresh resolves
every photo's node in batches of `TIMELINE_ENRICH_CHUNK` (200), so a 12,445-photo library is 63
server round-trips — minutes of work. The client's read bound is `READ_TIMEOUT` = 120 s, so the
socket timed out with `EAGAIN` while the refresh was running perfectly. In the GUI the timeout was
invisible: `refresh_then` ignores the reply and loads the page anyway, which re-read the *old*
timeline and made Refresh look like a dead button.

**What changed.** The daemon starts the refresh (`spawn_timeline_refresh`, which already dedupes)
and replies `refreshing` at once. `Request::PhotosRefreshStatus` reports whether one is running;
the gallery polls it every 2 s and reloads the page when it clears, and `pdfs refresh photos`
polls in the same way so the command still means "the timeline is up to date when I return".
`refresh_timeline` now logs `photos`, `chunks` and `elapsed_ms`.

**What changed, second pass (2026-09-19).** The refresh is incremental. `photos.resolved_at`
(schema v31) records that a photo's node was read, and `refresh_timeline` resolves only the photos
that have no such mark — the ones it has never read, and the ones a remote event marked stale.
A library that has already been read costs one `enumerate_timeline` and no `enumerate_nodes` call
at all.

The favourite question resolved by moving it off the refresh and onto the event feed:
`classify_photo_events` turns a `NodeUpdated` into `photos_mark_unresolved(uid)` instead of a
blanket "re-read everything", so a favourite toggled on a phone costs one node read rather than
63. A local toggle is claimed as our own echo (`note_self_change`), because the feed replays it and
a `NodeUpdated` carries nothing that says what changed. `ContinuityLost` / `ScopeAccessLost` and
`pdfs refresh photos --full` drop every mark, which is the one way back to a whole-library read.
`TIMELINE_ENRICH_CHUNK` is 150, matching the SDK's own `MAX_BATCH_COUNT` — a chunk of 200 was split
there into a full request and a 50-uid tail.

**Still open.** `invalidate_albums()` drives the same pattern per album
(`crates/pdfs-fuse/src/albums.rs:96` and `:191`). It is bounded by album size rather than library
size, so it is nowhere near as expensive, but the technique that fixed this would apply there too.

---

### B492 — A click on a selected photo ends the app

**Status:** Fixed, checked on 2027-01-01 in the running app against `demo_daemon`
**Found:** 2027-01-01, checking the fix of B491 in the running app
**Where:** `wire_drag_select` in `crates/pdfs-gui/src/app/pages/photos.rs`

**Repro:** Select a photo in the timeline, and click it again to take it out of the selection. The app is gone, with
`RefCell already borrowed` on standard error.

**Cause.** A press on a selected photo is left to the drag that carries photos out, so the drag that selects denies its own
gesture. GTK ends the gesture within that call. The handler of the end took the state of the drag, which the handler of the
start still held.

**Fix.** The handler lets go of the state before it denies the gesture.

**Test:** Looked at in the running app: a click on a selected photo takes it out of the selection, and the app goes on.

---

### B491 — The photo timeline jumps to the top when a photo is selected

**Status:** Fixed, checked on 2027-01-01 in the running app against `demo_daemon`
**Found:** 2027-01-01, issue #509
**Where:** `repaint_rows` in `crates/pdfs-gui/src/app/pages/photos.rs`

**Repro:** Scroll down in Photos, click Select and then a photo. The timeline is at the top again.

**Cause.** Selecting changes what the rows show, so every row was replaced in the list. A list whose rows are all replaced has no
place to keep.

**Fix.** A row that holds the same photos in the same boxes stays in the list, and its tiles show their new check or star in
place. The pictures stay too. Rows are still replaced when their photos or sizes change. A tile that stays also reports the click
that picked it with Ctrl or Shift, which it did not live to do before, so that click is ignored.

**Test:** `a_selection_changes_what_a_row_shows_but_not_its_layout`. Looked at in the running app, scrolled down: entering and
leaving selection mode, single photos, a range, a whole day and everything.

---

### B490 — The favorites and "not in an album" filters of Photos do nothing

**Status:** Fixed, checked on 2027-01-01 in the running app against `demo_daemon`
**Found:** 2027-01-01, issue #510
**Where:** `wire_gallery` in `crates/pdfs-gui/src/app/pages/photos.rs`

**Repro:** Open Photos, then Filters, and turn on "Only favorites" or "Only photos not in an album". The switch moves, and the
timeline stays as it is. No count shows on the button, and "Clear filters" cannot be clicked.

**Cause.** The change that made the kind tabs one switcher (d1865553) took out the handlers of the two switches with the code
around them.

**Fix.** The handlers are back. `demo_daemon` answers the "not in an album" filter now, so it can be seen to work.

**Test:** Looked at in the running app: each switch filters the timeline and counts on the button, and "Clear filters" turns both
off.

---

### B489 — A file moved with `pdfs move` into a folder just made disappears for a while

**Status:** Fixed (unverified)
**Found:** 2027-01-01, the simulation `a_pdfs_rename_after_a_queued_rename_is_not_undone` failed in a full local run, and
then in 13 of 200 runs at 14 at a time, on `main` as well
**Where:** `relocate_in_mount` in `crates/pdfs-fuse/src/lib.rs`

**Repro:** Make a folder in the mount, and at once `pdfs move` a file into it, or move it there in the app, just as the
folder reaches Drive. The file is in neither folder. The move itself is queued and lands.

**Cause.** The move reads the folder's uid, queues the change and then moves the file in the tree. When the folder's create
landed in between, the tree had the folder under the uid Drive gave it. The one the move had read was not found, which was
taken for a folder no mount has, and the file was dropped from the tree. The same for the moved file itself: it then
stayed at its old place.

**Fix.** `State::ino_of` finds a node by its stand-in after it landed too, since its inode stays the same.

**Test:** `tests::a_control_move_finds_what_landed_meanwhile`, and the simulation above, repeated under load.

---

### B488 — A file deleted here and restored on another device stays missing

**Status:** Fixed (unverified)
**Found:** 2027-01-01, checking what else hides a deleted file while fixing B487
**Where:** `WriteState` in `crates/pdfs-vfs/src/writes.rs`, `apply_update` in `crates/pdfs-fuse/src/background.rs`,
`Drain::queue_trash_authorized` in `crates/pdfs-vfs/src/drain/enqueue.rs`

**Repro:** Delete a file through the mount and wait for it to reach Drive's trash. Restore it in the web app. Its folder
does not list it until the daemon restarts.

**Cause.** A node deleted here is left out of every listing, since Drive can list it for a moment longer. Only a restore
made by this client ended that. The files in a folder removed with `rm -r` were each left out the same way, although only
the folder is trashed on Drive.

**Fix.** The event feed is in order: a node it reports live after it reported it in the trash was restored, and is listed
again. A live report before that is a late one of an older change, and changes nothing. What a folder's trash takes along
is no longer left out by itself, as the folder is.

A file trashed and restored between two polls may be reported live only. Drive is asked about a file deleted here that is
reported live, unless its trash is reported within 30 seconds.

**Test:** `writes::tests::only_a_node_reported_in_the_trash_is_taken_for_restored`, and the simulations
`a_file_removed_here_and_restored_elsewhere_is_listed_again`,
`a_file_restored_before_its_removal_is_reported_is_listed_again` and
`a_folder_removed_here_and_restored_elsewhere_has_its_files_again`.

---

### B487 — A file removed with `pdfs rm` right after its upload is listed again

**Status:** Fixed (unverified)
**Found:** 2027-01-01, the acceptance case "regression B88" failed on one of nine locations, on a fast link
**Where:** `Core::delete` in `crates/pdfs-fuse/src/requests.rs`

**Repro:** Write a file, and run `pdfs rm` on it, or delete it in the app, in the moment after its upload landed. The file
is in Drive's trash, but its folder lists it again, under the name it was uploaded with.

**Cause.** After a create lands, the drain reads the node back from Drive and writes its row. B355 keeps it from doing that
for a file deleted meanwhile, which it tells by the mark a delete through the mount sets. `pdfs rm` and the app send their
delete to Drive at once and never set the mark. The row was back, and the next listing took the file from it, since a
file made here moments ago may be missing from Drive's answer (B427).

**Fix.** `Core::delete` sets the mark before it asks Drive, and takes it back if Drive refuses.

**Test:** the simulation `a_file_removed_by_path_as_its_create_is_read_back_stays_removed`.

---

### B486 — Similar photos are never shown while a photo has no thumbnail on Drive

**Status:** Fixed (unverified)
**Found:** 2026-12-31, reading the photo timeline
**Where:** `photo_similar` and `hash_similar` in `crates/pdfs-fuse/src/photos/timeline.rs`

**Repro:** Have a photo on Drive that its uploader made no thumbnail for, and do not scroll to it, which makes one here. Open
Photos → Find Duplicates → Similar. It stays at "Comparing photos…" and asks Drive for that thumbnail about once a second.

**Cause.** The app asks again until no pass runs. Each question started a pass for the photos not compared yet, and one
without a thumbnail is never compared, so there was always a pass running.

**Fix.** A pass remembers the photos it found no thumbnail for. Another starts only for other photos, or a minute later.
The app then shows what was found, and how many photos could not be compared.

**Test:** `photos::timeline::retry_tests::a_photo_without_a_thumbnail_does_not_start_pass_after_pass`.

---

### B91 — The daemon hung overnight, and nothing could say what it was waiting on

**Status:** Open — the hang itself is undiagnosed. What is fixed (unverified) is the
*undiagnosability*: the daemon now reports what it is doing, warns when it stops making progress,
and is restarted by systemd when it stops answering.
**Found:** 2026-09-18, from a user report — the mount stopped responding and only came back after
`systemctl --user restart`.
**Where:** `crates/pdfs-fuse/src/{workers.rs,diagnostics.rs,supervisor.rs,systemd.rs,mount.rs}`,
`packaging/proton-drive.service`.

**Symptom.** The mount stops answering. The process is alive and is not spinning; there is no
panic, no error, and no log line after the moment it stopped. The accounting for the hung run:

```
Consumed 43min 39.045s CPU time over 20h 8min 15.733s wall clock time,
5.2G memory peak, 65.7M memory swap peak
```

It went silent at 17:10 and stayed that way until the manual stop at 13:18:54 the next day. A
restart picked everything back up, which rules out corrupt local state.

**What made it undiagnosable.** Nothing in the daemon could be asked what it was doing:

- the worker pool published no state at all — not which threads were busy, not with what, not for
  how long, not how deep the queues were;
- control requests were not tracked, so a handler that never returned looked exactly like a
  handler that was never asked for;
- there was no watchdog, so a daemon that stopped answering stayed "active (running)" for twenty
  hours;
- resident size was never sampled, so the 5.2 G peak was only visible in systemd's post-mortem.

**Related, and a real bug on its own.** At 2026-09-18 09:58:35 a meta worker panicked during
shutdown:

```
thread 'pdfs-fuse-meta-0' (3044) panicked at ...:
A Tokio 1.x context was found, but it is being shutdown.
```

The pool was flagged closed at teardown but never joined, so the process could drop the tokio
runtime while a worker was still inside a job. `catch_unwind` caught it, which is why it was only
ever a log line — but it is teardown ordering, not an error.

**What changed.**

- `Workers` publishes per-thread state (busy, job label, age) plus queue depths and per-lane
  completion counts, all outside the queue lock, and every FUSE handler labels the job it hands
  over.
- `Request::Diagnostics` / `pdfs diagnostics` reports that, the in-flight control requests with
  their ages, the handler count against its limit, resident size and the pending-op count. It is
  built to answer while the daemon is wedged: atomics and `try_lock` only, with the one database
  read on a throwaway thread behind a 500 ms deadline.
- A supervisor thread WARNs when a worker has held one job for 120 s, when a control request has
  run that long, or when a lane has a queue but completed nothing since the last tick; it samples
  RSS every 5 minutes.
- The supervisor answers the systemd watchdog, but only after a real round trip over the control
  socket — so the ping means "a client can still talk to this daemon" rather than "a thread is
  still scheduled". `WatchdogSec=120` and `Restart=always` turn the next hang into a restart
  instead of a morning of downtime, and `MemoryHigh=2G`/`MemoryMax=6G` bound the growth.
- Teardown joins the worker pool, with a 10 s deadline, before the caller drops the runtime.

**Still open.** None of this says *why* it hung. The candidates the evidence does not yet separate:
the 5.2 G working set (a leak, or a legitimately huge listing retained), a lock held across an
await somewhere in the control plane, and the ~150 `rt.block_on` sites on the control path that
have no op-level deadline of their own — each individual HTTP call is bounded by the SDK's 30 s
API / 300 s storage timeouts, but a sequence of them is not. The next occurrence should be a
one-line answer from `pdfs diagnostics` or from the stall WARN.

**What is needed (2026-12-26).** A new occurrence. No issue has reported one since, and there is no
reproduction, so only new evidence helps. If the mount stops answering, before any restart:

1. `timeout 10 pdfs diagnostics > hang.txt`. It shows which part is stuck.
2. `journalctl --user -u proton-drive.service --since "1 hour ago" > journal.txt`
3. Post both in an issue, with `pdfs --version`.

systemd restarts a daemon that stops answering. The journal from before the restart is then what to post.

---

### B90 — The local-file indexer walks into foreign FUSE mounts, and a dead one makes the daemon unkillable

**Status:** Fixed (unverified) — the walker no longer stats a nested mountpoint. The stuck-daemon
half cannot be fixed in userspace at all; see "Why there is no second line of defence".
**Found:** 2026-09-16, from a user report of `systemctl --user restart` failing in a loop.
**Where:** `crates/pdfs-core/src/localindex.rs` (`default_excludes`, `scan`),
`crates/pdfs-fuse/src/background.rs` (`scan_local_once`).

**Symptom.** Stopping the service times out, SIGKILL does not help, and every subsequent start
fails with `another Proton Drive daemon is already using .../cache.db`:

```
systemd[2196]: proton-drive.service: State 'final-sigterm' timed out. Killing.
systemd[2196]: proton-drive.service: Killing process 2221 (pdfs) with signal SIGKILL.
systemd[2196]: proton-drive.service: Processes still around after final SIGKILL. Entering failed mode.
systemd[2196]: proton-drive.service: Unit process 2221 (pdfs) remains running after unit stopped.
pdfs[73921]: ERROR mount failed; retrying in 5s error="open cache db: another Proton Drive daemon
             is already using /home/narl/.local/state/proton-drive-linux/cache.db"
```

**Diagnosis.** The surviving process is a zombie that still has a live thread:

```
$ cat /proc/2221/status | grep -E 'State|Threads'
State:  Z (zombie)
Threads: 2
$ cat /proc/2221/task/73231/comm; cat /proc/2221/task/73231/stack
pdfs-localindex
request_wait_answer
```

`pdfs-localindex` is parked in a FUSE request nobody will answer, in uninterruptible `D` state, so
it ignores SIGKILL. The thread group leader exits, the thread does not, the process cannot be
reaped — and it keeps the `cache.db` lock, which is what turns one stuck scan into a permanent
restart loop. The same dead connection also blocked an unrelated `duf` in `fuse_statfs`
(`/sys/fs/fuse/connections/69/waiting` was 2).

**Cause.** `scan_local_once` walks `$HOME`, and `default_excludes` only excluded the Drive
mountpoint plus our own state and cache dirs. The reporter's home also held
`~/remote/narl.io` (sshfs) and `~/remote/gdrive` (rclone) — third-party FUSE mounts the walk
descends into.

`scan` does set `same_file_system(true)`, which looks like it should already cover this. It does
not: in `ignore` 0.4.33 the check is `is_same_file_system` → `device_num(path)` →
`path.metadata()` (`walk.rs:2164`), i.e. **a stat of the mountpoint**, performed in `run_one`
*after* the directory has been queued. To discover that a mount is foreign, the walker first has
to touch it. Against a network FUSE mount whose server is gone, that stat never returns.

**Fix.** `localindex::nested_mount_points` reads `/proc/self/mounts` and returns every mountpoint
strictly below the scan root; `scan_local_once` appends those to the excludes. `filter_entry` runs
before the device stat (`walk.rs:1926`, before `send`), so a path-only rejection keeps the walker
from ever touching the mount. Mountpoint fields are octal-unescaped, because a `\040` left in
place would silently fail to match and put the mount back in the walk. Re-read per scan, not
cached at startup: a mount that appeared since the daemon started is the likeliest to be a
half-alive network filesystem.

This changes nothing about what gets indexed. A nested mount is a different device, so
`same_file_system(true)` was always going to skip it — the exclude only removes the stat that had
to happen first.

**Why there is no second line of defence.** Once a thread is in uninterruptible FUSE wait, no
userspace change rescues it: not a join timeout, not `std::process::exit`, not SIGKILL. The kernel
will not reap the task until the syscall returns, which needs someone to answer the request or
abort the connection (`echo 1 > /sys/fs/fuse/connections/<id>/abort`, root-only). Avoiding entry is
the entire fix. That makes any *new* code path that stats a user-supplied or mount-crossing path
from a daemon thread a repeat of this bug — mirror-folder scanning is the obvious next candidate.

**Recovery for an already-wedged daemon.** As root, abort the connection with waiters
(`grep . /sys/fs/fuse/connections/*/waiting` finds it), which releases the thread, lets the zombie
be reaped and frees the `cache.db` lock. A reboot also clears it.

---

### B89 — The recorded SDK dependency is three minor versions out of date in the working memory

**Status:** Closed (2026-10-06). `proton-dev/CLAUDE.md` no longer exists, so there is nothing left to correct. It was open as documentation only.
**Found:** 2026-08-17, while checking B85's evidence against the reader implementation.
**Where:** `proton-dev/CLAUDE.md` (the container-level file, not in this repo).

`CLAUDE.md` states that `proton-drive-linux/Cargo.toml` declares `proton-sdk = "0.1"` /
`proton-drive-rs = "0.1"` and that `Cargo.lock` pins **0.1.11** from the registry, against a local
`proton-sdk-rs/` at 0.1.12. Neither half is true any more: the lock pins **0.6.0**, bumped by
1.7.1 (see its changelog entry, "Workspace deps bumped to `proton-sdk` / `proton-drive-rs` 0.6.0")
and never reflected in the working memory.

**Why it matters beyond tidiness.** The whole point of that section is to tell you which source
you are reasoning about when you read SDK code. Verifying B85 meant establishing what `read_at`
does in the version the client actually builds against; following `CLAUDE.md` sends you to
`proton-drive-rs-0.1.11` in the registry cache, and to a local checkout described as one patch
ahead of it when it is in fact five minor versions behind. The conclusion happened to be the same
in every version — but that was luck, and the next question of this shape may not be.

**Fix:** correct the versions, and prefer describing where to *look* (`grep -A2 'name =
"proton-drive-rs"' Cargo.lock`) over restating a number that goes stale on every dependency bump.

---

### B88 — `pdfs pin`, `rename`, `move`, `delete` and sharing still cannot name a path under a secondary mount

**Status:** Fixed, checked on 2026-12-30 by the acceptance case "regression B88" on a live account.
B86's fix covers `ls` and `refresh`. `move` takes paths in any location
through `Core::move_between`. `rm`, `rename` and `mkdir` were fixed and verified live 2026-10-02.
`pin` and `unpin` route since B281. A folder's size, opening a file, versions and sharing route
since 2026-12-16. Uploads (`UploadPaths`), `copy`, a relative `move` and the thumbnail build
(`StartThumbnailBuild`) route since 2026-12-17. Only `AttachSyncFolder` still reads its path
against the primary mount, on purpose: it names the Drive folder to attach, by its place in My
files.
**Found:** 2026-08-17, while fixing B86.
**Where:** `crates/pdfs-fuse/src/control.rs`, every handler still calling `rel_to_mount`.

B86's second half added `Core::rooted_at` and `control.rs::route_to_mount`, which resolve a path
against whichever mount the daemon owns it under and answer the request in that mount's inode
space. Only `ListDir` and `RefreshScope::Dir` were routed through it, because those two were what
the B86 repro needed: an escape hatch for a folder serving a stale listing.

Every other path-addressed control request — `Pin`, `Unpin`, `Rename`, `Move`, `Delete`,
`CreateFolder`, `OpenFile`, the sharing and public-link requests, `ListRevisions` — still uses the
primary-only `rel_to_mount`, so an absolute path inside a secondary on-demand mount is rejected
with "is not under the mountpoint". The user can now *see* such a folder's contents and cannot act
on them by path.

**Why it was left.** Routing a mutating request is not the same change as routing a read. Each of
those handlers resolves an inode, checks access, performs a remote operation and then invalidates
local state, and several of them invalidate `self.state()` — the primary — explicitly. Routing
them means auditing each for which mount's state it is really talking about, which is a larger and
riskier change than the one B86 needed. Doing it half-way would be worse than not doing it.

**Required fix/test:** move the remaining handlers onto `route_to_mount`, auditing each for
per-mount state assumptions as it goes; the `for_each_state`/uid-keyed helpers are the pattern for
the ones that touch more than their own inode space. Test: a `pdfs pin` and a `pdfs rename` by
absolute path inside a secondary on-demand mount, plus a path under no mount still erroring.

**Fix so far (`rm`, `rename`, `mkdir`):** the three handlers go through `control.rs::route_change`,
which is `route_to_mount` plus the mirror-folder hint and escape check that `ResolveConflict`
already had. The audit found nothing primary-only in `Core::delete`, `Core::rename` or
`Core::create_folder`. `Core::rooted_at` swaps in the fork's state, notifier, session flag and size
upgrades, the same per-mount fields `Core::fork_state` makes fresh. So `self.state()` in a routed
call already is the fork's inode space. My files and the on-demand folders do not overlap, so
`delete` forgetting the node in its own space alone is enough. `rename` already forgets it
everywhere (B74).

Routing raised a hazard the primary mount never had. An on-demand folder's root has a parent on
Drive, so `pdfs rm ~/Downloads` would have passed `source_parent_uid` and trashed the whole synced
folder from under its mount. `rm` and `rename` therefore go through `route_node`, which refuses a
path naming a mount's root. Test: `only_a_path_below_a_mount_root_names_a_node`. There is still no
handler-level test, because a `Core` can only be built against a live client.

**Verified live (2026-10-02)** in `~/Downloads`, an on-demand folder. `pdfs mkdir` created a
folder. `pdfs rename` of a file whose upload was still queued reached Drive under the new name, at
6 bytes and with no conflict. `pdfs rm` trashed a file and then the folder. `pdfs rm ~/Downloads`,
`pdfs rename ~/Downloads …` and `pdfs rm ~/ProtonDrive` were refused as the root of a synced
location, and a path outside every mount as not under the mountpoint. `mkdir` and `rm` in
`~/ProtonDrive` still work. Not verified: the refusal in a mirrored folder, because the account has
none. The acceptance case "regression B88" repeats this on every location of a run, and an
`--account` run checks the refusal in the mirror folders it registers.

**Fix so far (folder size, opening a file, versions, sharing):** `FolderSize`, `OpenFile` by path,
every path-addressed revision request (`ListRevisions`, `RestoreRevision`, `DeleteRevision`,
`SaveRevisionAs`) and every path-addressed sharing request go through `control.rs::route_read`, which is `route_within` with a hint for a
path in a mirror folder, so a path that leaves its mount is refused there too. Each resolves the
node in the routed mount and acts on it by uid; the one that touches local state,
`RestoreRevision`, invalidates the listing in that same mount. A share is by uid and touches no
mount's state, so only its lookup is routed. Test:
`sim::daemon::tests::a_file_in_an_on_demand_folder_answers_reads_by_its_path`, which failed on
`main` with "is not under the mountpoint". The fake Drive does not serve the folder-size,
revision-list and share-list calls, so for those three the test checks that the call went out for the node in its
own mount; opening the file is checked by its bytes.

**Fix (uploads, copy, a relative move, thumbnails):** `UploadPaths` goes through `route_change`
and uploads into the routed mount. `copy` reads its source through `route_read` and its
destination through `route_change`; Drive copies by node, so `Core::copy_to` takes the source in
one mount and the destination folder in another, and lists the copy in the destination's. `move`
always goes through `Core::move_between`: a relative path is made absolute under the primary
mount first, as it was always meant, so a pair of one absolute and one relative path no longer
falls back to the primary-only reading. `StartThumbnailBuild` goes through `route_read`; the build
lists folders through the routed mount and makes thumbnails by uid. Test:
`sim::daemon::tests::uploads_copies_and_moves_take_a_path_in_an_on_demand_folder`. With each of
the four handlers put back alone, it fails on that request with "is not under the mountpoint".

---

### B87 — A revision's block geometry is learned a read too late

**Status:** Open — a bounded, self-correcting cost, accepted deliberately in 1.8.2.
**Found:** 2026-08-17, while fixing B85. This is the residue that fix leaves.
**Where:** `crates/pdfs-fuse/src/reads.rs` (`Core::block_geometry`, `read_block`).

B85's fix takes block boundaries from the revision instead of assuming 4 MiB. The geometry comes
from `RevisionReader::block_sizes()`, and a reader is expensive to open — link details, ancestor
keys, an S2K node-key unlock and the block table, which is exactly the per-read work the block
cache exists to avoid (B12). So the geometry is *learned* as a side effect of the first read,
which has to open a reader anyway, and written to a `<key>.geom` sidecar for later reads.

The first read of a file therefore still plans on `BlockGeometry::uniform`. On a file whose blocks
are not 4 MiB that plan is wrong, and it costs exactly one straddling fetch: the reader fetches
two of the revision's blocks to answer for one client block, and the block written to the cache is
at an offset the *next* read — now planning correctly — will not ask for, so it ages out unused.
Every read after the first is right.

**Why it is not being fixed now.** The alternatives are all worse than the cost. Resolving a
reader before planning reintroduces B12's per-read key derivation on every file. Persisting the
geometry at upload only covers files this client wrote, which are the ones the fallback is already
correct for. Fetching the block table alone still costs the node-key unlock.

**Worth doing if:** non-4-MiB revisions turn out to be common on real accounts rather than a
handful of files on one, or if the block table becomes reachable without unlocking the node key.
Measure before deciding — one wasted fetch per file per revision is not obviously worth paying
anything to remove.

---

### B86 — An on-demand mount serves a listing that predates the mirror engine's own uploads

**Status:** Fixed (verified 2026-12-27: "regression B86" passed in an on-demand folder on the account run).
**Found:** 2026-08-16, while trying to drive B42's remote-delete path from one machine.
**Where:** `crates/pdfs-fuse/src/sync.rs` upload path (no listing invalidation) meets the cached
children snapshot the on-demand mount enumerates from.

**Repro.** With folder 6 (`~/pdfs-live-mirror`) in mirror mode: create `c1.txt` and `c2.txt`,
`pdfs sync now 6` — the activity feed reports `c1.txt new file`, `c2.txt new file` and
`sync_entry` gains rows carrying real `remote_uid`s. Switch the folder to on-demand and list it:

```
$ ls ~/pdfs-live-mirror
b25.txt
b40.bin          # c1.txt, c2.txt and the conflict copy are missing
```

`ls ~/pdfs-live-mirror/c1.txt` returns `ENOENT`. Restarting the daemon does not help — the stale
children snapshot is in the database, not in memory. Switching the folder back to mirror proves
the files were on the server the whole time: the pass downloads all five, and `b40.bin` comes back
md5-identical.

**Effect.** No data loss — the mirror side is correct and the files are intact remotely — but a
user who switches a synced folder to on-demand sees an incomplete folder, and anything that walks
it (a backup, an indexer, `rm -r`) sees the same incomplete folder. It also blocks B42's live
verification, because `pdfs rm` cannot name a file the mount will not admit exists.

**Second, smaller gap in the same repro:** `pdfs refresh` and `pdfs ls` reject any path that is
not under the *primary* mountpoint (`Error: … is not under the mountpoint`), so a secondary
on-demand mount has no manual escape hatch either.

**Required fix/test:** invalidate (or update) the parent's cached children when the sync engine
creates a remote node, the same way the FUSE write path does; and let `refresh`/`ls` resolve a
path under any mount the daemon owns, not just the primary. Test: the repro above, asserting the
new files appear immediately after the mode switch.

#### Fix (2026-08-17)

Two halves, matching the two halves of the report.

**The stale listing.** `Core::invalidate_children_of` (`pdfs-fuse/src/lib.rs`) drops a folder's
cached children *by uid*. The existing `invalidate_parent_listing` could not serve here for two
reasons: it names the folder by inode, and a mirror folder has no inode space at all at the moment
the engine writes to it; and the listing that outlived the pass was not a hot-cache map but the
`listed` flag on the folder's DB row — which is why restarting the daemon did not help. The new
helper clears that flag unconditionally and then invalidates whichever mounts happen to hold the
folder resident. The sync engine calls it after every remote mutation it makes: folder creation
and file upload (`apply_one`, `upload_new`), and the three remote-trash sites, whose parent uid
comes from the pass's folder-uid map or the baseline (`parent_uid_of`).

**The missing escape hatch.** `StateRegistry` now carries each mount's `size_upgrades` map as well
as its state, notifier and liveness flag — that set is exactly the per-mount half of a `Core`
(everything `fork_state` replaces) — and `StateRegistry::covering_parts` returns it for the mount
that most specifically covers a path. `Core::rooted_at` swaps those fields into a clone of the
`Core`, giving a view rooted at the owning mount plus the path relative to *its* root. `pdfs ls`
and `pdfs refresh` route through it (`control.rs::route_to_mount`), so a secondary on-demand mount
can be named at last; a path under nothing this daemon has mounted still gets the familiar "is not
under the mountpoint" error. The other path-addressed control requests deliberately still use the
primary-only `rel_to_mount` — routing the mutating ones is a larger change and was not what
blocked the repro.

Test: `covering_parts_route_a_path_to_the_mount_that_owns_it` covers the routing rule (nested
mount wins, suffix relative to it, its own inode space and upgrade batches, a path under no mount
routes nowhere). The listing-invalidation half is the live repro, which is what is still pending.

**Test:** the managed matrix of an `--account` run replays the repro. Before it switches a mirror
folder to on-demand, it writes `pdfs-mode-switch.bin` there and forces a pass. After the switch it
checks that the mount lists the file with its bytes, as "regression B86" under "mode switches".
Only the third pairing of the full matrix switches a folder that an earlier pairing had
on-demand, which is the stale case. `--quick` does not get there.

---

### B85 — The read path assumes 4 MiB blocks; some revisions do not have them

**Status:** Fixed in code (2026-08-17) — the geometry now comes from the revision. See
"Correction to the diagnosis" below: the premise that this was *losing* data does not survive
reading the SDK, and the fix is a cost fix, not a correctness one.
**Found:** 2026-08-16, while live-verifying B84 (see its journal evidence)
**Where:** `crates/pdfs-fuse/src/reads.rs`, `crates/pdfs-core/src/cache.rs` (`BLOCK_SIZE`,
`block_len`)

**Cause:** The whole range path is built on one assumption — that a revision is a series of
`BLOCK_SIZE` (4 MiB) blocks with a remainder at the end. `block_len(size, idx)` encodes it, the
on-disk block cache is keyed by that index, and `read_block` asks the SDK's `RevisionReader` for
`[idx * BLOCK_SIZE, block_len)`.

Some revisions on this account are not laid out that way, and B84's diagnostic caught it in the
act. The warning it logs reads "shorter", but the numbers say the opposite:

```
bidx=0 blen=4194304 got=4939506 fsize=4939506     # one block holding the whole file
bidx=1 blen=745202  got=0       fsize=4939506     # …so there is no block 1
bidx=0 blen=4194304 got=5239804 fsize=11537412    # first block is ~5.0 MiB, not 4
bidx=1 blen=4194304 got=5670228 fsize=11106988    # …and they are not even uniform
bidx=2 blen=4194304 got=5233034 fsize=19932790
```

`reader.size()` agrees with `fsize` in every one of these, so B84's primary gate — the one that
catches a block table that does not add up — correctly does *not* fire. The file is intact and
the reader knows its real boundaries; it is this client that is asking for the wrong ones.

**Why it is not currently losing data:** B84's length check catches every one of these and routes
the file through the whole-file manifest-verified download, so reads are correct. The cost is
real, though: any file with non-4-MiB blocks is downloaded whole on first read, however few bytes
were asked for, and one above `REPAIR_MAX` (512 MiB) fails `EIO` and can only be read by pinning
it.

**Fix direction:** take the geometry from the revision instead of assuming it.
`RevisionReader::block_sizes()` already exposes it and B84 already logs it. That means block
offsets become a prefix sum over the real sizes rather than `idx * BLOCK_SIZE`, and — the part
that makes this its own change rather than a patch — the on-disk block cache is keyed and
length-validated on the 4 MiB assumption too (`block_len`), so its key scheme has to follow the
file's own geometry or the cache has to hold ranges rather than blocks.

**Open question:** what produced these revisions. Uniform-but-not-4-MiB would suggest another
client's chunk size; these are *not* uniform (5239804, 5670228, 5233034), which looks more like a
size recorded per block after some transformation. Worth answering before choosing the fix, since
"blocks are whatever the revision says" and "blocks are a different constant" lead to different
designs.

#### Correction to the diagnosis (2026-08-17)

**The logged numbers cannot have come from `read_at`, and the "this client asks for the wrong
range" reading is wrong.** `RevisionReader::read_at(offset, length)` does not assume any geometry:
it computes `end = min(offset + length, file_size)`, plans over the *real* block sizes
(`plan_blocks`), and splices each block clamped to `[offset, end)` (`splice_block`). Both are
present and identical in the version the client actually builds against — `Cargo.lock` pins
`proton-drive-rs` **0.6.0**, not the 0.1.11 the top-level `CLAUDE.md` still describes — and in
0.1.11 as well. So a `read_at(bstart, blen)` can return at most `blen` bytes, and every quoted
line has `got > blen`:

```
bidx=0 blen=4194304 got=4939506     # got exceeds the length requested
bidx=1 blen=4194304 got=5670228     # …as does this one
```

The only site in the client that logs this shape (`reads.rs`, the `blen`/`got`/`fsize` warning)
reaches it solely on the `bytes.len() != blen` branch of a `read_at(bstart, blen)`. Those two
facts cannot both hold. Either the numbers were transcribed with `blen` and `got` swapped, or they
came from a build that is not in the history. **This wants re-capturing from the journal before
anything is concluded from it** — and in particular, the entry's claim that B84's repair path is
"currently masking data loss" here is not supported.

What *is* true, and is what got fixed: the client assumed the geometry. `idx * BLOCK_SIZE` and
`block_len(size, idx)` encoded "4 MiB blocks with a remainder" in the range planner, the in-memory
ring, the in-flight fetch key and the on-disk block cache. When a revision is not shaped that way,
nothing breaks — but every client block straddles two server blocks, so the reader fetches and
decrypts two to answer for one, and the block written to disk lines up with nothing the next read
asks for. That is a real and unbounded cost on exactly the files the entry found, and it defeats
the property the block cache was built around.

#### Fix (2026-08-17)

`BlockGeometry` (`pdfs-core/src/cache.rs`) is a prefix sum over a revision's block sizes, with
`BlockGeometry::uniform(size)` reproducing the old constant-block arithmetic exactly. Blocks are
now addressed by `BlockSpan { idx, start, len }` rather than by index, everywhere: the range
planner (`spans(offset, end)`), the in-memory ring, the in-flight-fetch key, and the on-disk block
cache. The span is the identity because the index alone stopped naming one byte range — block 1
under the fallback and block 1 under the real geometry are different bytes — so the block
sidecar records the block's plaintext `start` and a re-planned read misses rather than being
served the wrong offset. Sidecars written before that field existed read as "wherever the 4 MiB
assumption put it", which keeps the existing cache intact for every file this client uploaded.

The geometry itself is learned as a side effect of the first read (which has to open a
`RevisionReader` anyway) and written to a `<key>.geom` sidecar under the block cache;
`Core::block_geometry` reads it back and falls back to `uniform` when it is absent. Resolving a
reader just to *plan* would reintroduce the per-read key derivation the block cache exists to
avoid (B12), so the first read of a file still plans on the fallback and self-corrects. A recorded
table whose sizes do not sum to the node's size is refused outright, and eviction takes the
geometry with the blocks it describes.

The open question above is still open, and no longer blocks anything: "blocks are whatever the
revision says" is now what the code does, so a different constant is just another table.

Tests: `the_uniform_geometry_is_the_old_block_arithmetic`,
`a_non_uniform_geometry_places_blocks_by_prefix_sum` (built on the exact sizes from the log
above), `a_cached_block_is_not_served_to_a_different_geometry`,
`a_recorded_geometry_is_returned_only_for_the_revision_it_describes`.

---

### B84 — A block read that comes back short truncates the file, silently

**Status:** Fixed and **live-verified 2026-08-16**. **Data correctness** — an application reading a large
file through the mount could get a truncated copy that reported success. The truncation is now
impossible: a disagreement is repaired from the whole-file download, or the read fails `EIO`.
Re-verified on 1.8.1 after the release build: `118454731_p0.png`, `121677947_p0.png`,
`123349685_p0.png` and `128451683_p0.png` each delivered exactly their `stat` size
(19471492, 11811519, 22055175, 11393178 bytes) with no `Invalid argument` reply in the journal.
**Found:** 2026-08-16, chasing what looked like log noise. GNOME's file indexer
(`localsearch-3`) was filling the journal with `libpng error: Read Error`,
`libpng error: IDAT: CRC error` and `File too small to be a PNG` on files under
`~/ProtonDrive/Pictures`, interleaved with 49 `ERROR fuser::reply: Failed to send FUSE reply:
Invalid argument (os error 22)` from the daemon in one afternoon. The indexer was right and we
were wrong.

**Where:** `Core::read_block` (`crates/pdfs-fuse/src/reads.rs:566`), the assembly loop in
`Core::read_range_remote` (`reads.rs:759-769`); upstream, `RevisionReader::read_at` /
`splice_block` and `rank_block_sizes` (`proton-drive-rs` 0.6.0, `revision.rs`,
`transport.rs:256`).

**Repro.** Deterministic per file, no account state needed beyond the files themselves:

```bash
stat -c %s FILE            # what the mount reports
cat FILE | wc -c           # what the mount can actually deliver
```

| file | `nodes.size` / `stat` | bytes readable |
|---|---|---|
| `Pictures/old/92433593_p0.png` | 4317497 | 4194304 (tail block yields **0**) |
| `Pictures/old/79779657_p0.png` | 11574982 | 10567052 |
| `Pictures/old/2022-07-09_04-53.png` | 6388959 | 4389310 |

`pdfs pin` on the third file, then re-read: **6388959 bytes, a fully valid PNG** — every chunk
CRC passes, IEND is reached, the IDAT stream inflates to 44.8 MB. So the remote data is intact,
`nodes.size` is right, and the whole-file (manifest-verified) download path is right. Only the
block/range path truncates. Pinning is the workaround.

**Root cause.** `read_block` asks the SDK for `blen = BLOCK_SIZE.min(fsize - bstart)` bytes and
never checks how many it got:

```rust
let bytes = reader.read_at(bstart, blen).await.map_err(...)?;   // reads.rs:577
```

`RevisionReader::read_at` clamps the range to its own `file_size` — summed from the *believed*
per-block sizes `rank_block_sizes` resolved — and `splice_block` clamps again to
`plaintext.len()`. Both are silent. A short block then vanishes in the assembly loop: with
`block.len()` short, `e = (end.min(bstart + block.len()) - bstart)` collapses, and for an empty
block `s < e` is false, so nothing is appended at all. The FUSE read returns fewer bytes than
asked for, the kernel hands userspace a short read, and every tool reads a short read as EOF.
The `EINVAL` reply errors are the same mismatch seen from the other side.

Nothing on this path validates a block against the length the file's own size implies
(`block_len(fsize, bidx)` — which the *cache* does check, in `ContentCache::cached_block`, and
which is why a short blob on disk is rejected and refetched while a short blob from the network
is served).

**Not yet known:** which rung of `rank_block_sizes` these revisions land on. The three
reader-vs-node deltas fit no constant ratio, so this is per-revision metadata rather than block
padding — the terminal `block_count <= 1` fallback (`vec![4 MiB; block_count]`) would explain
the file that stops at exactly 4 MiB but not the other two. Needs a live probe printing
`RevisionReader::block_sizes()` against `nodes.size` for these three uids. That answer decides
whether the real fix belongs in this repo or in `proton-sdk-rs`.

**Fix (2026-08-16).** `Core::read_block` no longer trusts the range path blindly.

1. **The disagreement is caught before any bytes are read.** If `reader.size() != fsize`, the
   revision's block table does not describe this file and *no* block of it can be trusted — not
   just the short ones. Sizes that overstate a block shift every block after it and return
   full-length reads of the wrong bytes, which no length check would ever catch (the SDK's
   `rank_block_sizes` documents exactly this failure). So the whole file leaves the range path.
2. **A short block is caught as a second net,** compared against `block_len(fsize, bidx)` — now
   `pub` in `pdfs-core::cache`, because it is the contract the read path shares with the cache
   rather than a detail of the cache. The assembly loop in `read_range_remote` re-checks the same
   thing and fails `EIO` rather than contributing fewer bytes than the range it covers, which is
   the line that actually turned a bad block into a truncated file.
3. **A file that fails either check is repaired, not just refused.** `Core::repair_block` pulls
   the whole revision through `download_file_to` — the manifest-verified path, which does no
   boundary arithmetic and is why pinning worked — into a scratch file, checks it against
   `nodes.size`, and adopts it as the cached blob via `store_file`. Every later read of the file
   is then answered by `ContentCache::read_range` before the block path is consulted at all. One
   download per file, not per block: `content_repairs` holds a lock per file so the concurrent
   block reads that all discover the same bad table share it. Bounded by `REPAIR_MAX` (512 MiB) —
   past that one unlucky read would pull down gigabytes, so it fails `EIO` and says to pin.

Nothing short is cached or promoted: `read_block` only reaches `store_block` and the `block_ring`
insert with bytes that passed. `store_block` itself deliberately does *not* check — its fixtures
store 4 KiB "blocks" of notional 1 GiB files to keep the budget tests cheap, and the read side
(`cached_block`, `has_block`) already rejects a wrong-length block as a miss. Validation is the
reader's job, at the point of fetch.

`getattr` needs no change after all: `pdfs pin` proved `nodes.size` is the correct one and the
reader's belief is the wrong one, so the fix is to stop serving the reader's belief — not to
publish it through `stat`.

**Verified live (2026-08-16).** Four multi-block PNGs under `Pictures/wallpaper/` were read whole
through the mount on the running 1.8.1 daemon; every one delivered exactly its `stat` size
(5558846, 1098729, 2015463, 2291122 bytes), and no `fuser::reply … Invalid argument` appeared. The
journal shows the second net firing and the repair path serving each of them:

```
WARN block came back shorter than the file's size implies bidx=0 blen=4194304 got=4939506 …
INFO served a short block from a repaired whole-file download bidx=0 …
```

**Answered, and not as expected.** The open question was which rung of `rank_block_sizes` these
revisions take. The evidence says the reader is not the confused party: `reader.size()` equals
`fsize` in every case — the gate in step 1 never fires — and the blocks it returns are *larger*
than 4 MiB, not smaller (4939506 for a whole 4.9 MB file; 5239804 and 5670228 as first blocks).
This client's fixed 4 MiB block geometry is the thing that is wrong. Filed as **B85**; the repair
path above is what keeps those files readable in the meantime, at the cost of a whole-file
download on first read.

---

### B83 — An access-deferred op retries forever and is reported as an ordinary queued upload

**Status:** Fixed (partly verified) 2026-08-16 — both halves are in and
unit-tested. The reporting half was confirmed against the live 28-op backlog on
1.8.0 (schema migrated to v27, all 28 rows window-stamped, `WARN` lines per op);
the resolution half has not yet been observed draining that backlog.
**Found:** 2026-08-16, running `scripts/fuse-acceptance.sh --live` on a
throwaway CLI-made mount. Four regression cases (B69, B70, B74, B79) failed with
`TimeoutError: daemon mutation queue did not drain` — the suite's
`wait_for_queue()` polls the *global* `status.mount.pending_uploads`, which had
been sitting at 28 for 30 days on the development machine. `pdfs status` called
them 28 queued uploads holding 18.4 GiB; `pdfs transfers` showed nothing;
`failing_ops` and `parked_uploads` were both 0.
**Where:** `run_pending_drain` / `run_authorized_drain`
(`crates/pdfs-fuse/src/drain.rs`), `require_uid_writable`
(`crates/pdfs-fuse/src/lib.rs`), `Db::effective_node_access`
(`crates/pdfs-core/src/db/share_access.rs`),
`Db::defer_op_without_attempt` (`crates/pdfs-core/src/db/ops.rs`).

**Root cause.** `effective_node_access` returns `Ok(None)` when the uid has no
row in `nodes`, and `require_uid_access` maps that to `EACCES` — "I have never
heard of this node" and "you may not write this node" are the same answer. The
drain reads `EACCES` as `DrainDisposition::AccessDeferred` and calls
`defer_op_without_attempt`, which by design touches neither `attempts` nor
`last_error`. So the op was re-deferred every `DRAIN_ACCESS_RECHECK` (5s)
indefinitely, and every channel that could have surfaced it stayed empty:
`attempts` 0, `last_error` NULL, `parked` counts only `PARK_UNTIL` rows,
`failing` counts only `attempts >= FAILING_ATTEMPTS`, and the one log line was
`debug!`. On the machine that found it, all 28 uids were absent from `nodes`:

```sql
select (select count(*) from pending_op p
          where exists(select 1 from nodes n where n.uid = p.uid)) as in_nodes,
       (select count(*) from pending_op) as total;
-- 0 | 28
```

**Fix, part 1 — stop guessing.** `WriteAuthority { Writable, Denied, Unknown }`
replaces the `Result<(), Errno>` the drain's access check used to return
(`Core::uid_write_authority`). `require_uid_writable` still collapses both
refusals to `EACCES`, which is right for a syscall: a stale handle must not be
admitted because the tree forgot the node. The drain does not collapse them —
`Unknown` becomes `DrainDisposition::AuthorityUnknown(uid)`, and
`Core::resolve_unknown_authority` asks the remote:

- node still there → `upsert_node` re-interns it and the op is deferred for one
  recheck, so the next pass gets a real access answer;
- node gone (`Ok(None)` / `is_gone`) → `record_op_failure` **immediately**, with
  a message naming the vanished uid, rather than waiting out the 5-minute window
  to say something vaguer;
- could not ask → ordinary deferral.

The authority asked about is the op's own (`pending_op_authorities`), so a
`create`/`mkdir` refetches its *parent*, not the node it has not made yet. The
row and its staged blob survive every branch.

**Fix, part 2 — say something.** Schema v27 adds `pending_op.access_deferred_since`.
`Db::defer_op_for_access` stamps it on the first deferral of a run and returns
the stamp on every one; `Core::defer_for_access` warns on the first deferral and,
once the run passes `DRAIN_ACCESS_DEFER_LIMIT` (5 min), reports it through
`record_op_failure` so it enters the ordinary backoff and shows up in
`failing_ops` and the status error text. `record_op_failure` clears the window so
each escalation re-arms it rather than firing every recheck, and an attempt the
access check admits clears it too (`clear_op_access_deferral`). The row and its
staged blob are untouched on every path — this changes only what the user can
see.

The deferral window stays as the backstop for everything that does not resolve,
including a refetch that keeps not helping, and `AccessDeferral` now carries the
reason into both the log line and the recorded `last_error`.

**Still open:** the acceptance runner waits on the *global* queue
(`ManagedSyncPair.wait_for_queue`), so any unrelated stuck op fails those four
cases on a machine that has one — that is what turned this backlog into four
apparent FUSE regressions.

---

### B82 — A `parent_uid` cycle hangs the daemon on any short search

**Status:** Fixed (unverified) 2026-08-12 — unit-tested, not driven against a
real corrupted database (nobody has one).
**Found:** 2026-08-12, writing a test for B80. The test built a two-node cycle
and called `search`; `cargo test -p pdfs-core` then sat at
`search_excludes_a_parent_cycle` for 29 minutes with **zero CPU** before it was
killed. Two earlier runs had already been abandoned to the same stall without
the cause being understood — it looks exactly like a cargo lock contention
problem, which is what it was first blamed on.
**Where:** `path_of` (`crates/pdfs-core/src/db/utils.rs`), `upsert_node_tx`'s
`descendants` CTE (`db/nodes.rs`).

**Root cause.** Both walks are recursive CTEs using `UNION ALL`, which does not
deduplicate, so `a.parent = b, b.parent = a` never terminates. The index side
was never exposed — `node_is_indexable_tx` rejects a cycle — but a query shorter
than `TRIGRAM_MIN` (3 chars) takes the `LIKE` lane, and **that lane reads
`nodes` directly and never consults the index**. Every row it returns is then
handed to `path_of`. So typing two characters into the prompt was enough, and
the spin happens while holding the daemon's only SQLite connection: the mount,
the drain, and every control request stop with it.

The API is what would produce such a cycle (a rename/move race, a malformed
event), so this is not a "corrupt your own DB" scenario only.

**Fix.** `path_of` is depth-capped at 256 and returns the truncated path rather
than hanging; `path_relative_to` already carried a 1024 cap, which is the
precedent. The `descendants` CTE in `upsert_node_tx` got the same guard for the
write side. Cycles also stay out of the index (see B80).

**Still open:** `pin_is_pinned`'s ancestor walk (`db/pins.rs`) has the same
shape and no guard. Not reached from search, so it was left alone.

---

### B81 — Prompt labels every Drive hit "My files", including device folders

**Status:** Fixed (unverified) 2026-08-12 — needs a GUI/dmenu run.
**Found:** 2026-08-12, reading the prompt while fixing B80: with B80 fixed, a
device-folder hit would render as `My files / Downloads`, a folder that does not
exist under the primary mount, while activating the same row opens
`~/Downloads/…`. Label and action disagreed.
**Where:** `Hit::location()` (`crates/pdfs-gui/src/prompt.rs`), shared by the
GTK prompt and the dmenu front-end.

The label was built from `SearchHit::path` with a hardcoded `My files /` prefix.
The daemon already resolves a device/sync-folder hit to a real local path in
`mounted_path` (`Core::mounted_search_path`), which is also what activation
uses; the label now derives from that when it is set, and falls back to
`My files` only for the primary mount.

**Second defect, same area.** Pin rows set `is_dir` from `Pin::recursive`
(`prompt.rs`, `dmenu.rs`). That flag is pin *policy* — whether the subtree is
kept on disk — not node kind, so a folder pinned non-recursively drew a file
icon and sent an invalid `OpenFile`. `Pin` now carries an `is_dir: Option<bool>`
resolved from the `nodes` row by `pin_list`, serde-defaulted so an older daemon
(which omits it) still parses; front-ends fall back to `recursive` only when the
node is not cached.

---

### B80 — 29% of the account is absent from the search index

**Status:** Fixed (verified 2026-12-27: "regression B80" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-08-12, auditing `cache.db` after a user report that search felt
unreliable. `pdfs search tickets` returned only the My Files folder
`Documents/Tickets`, never the `tickets.pdf` sitting in the device folder
`Downloads`. Counting the tables explained it:

```
nodes                     9252
nodes_fts                 6547     ← 2705 rows never indexed
nodes in orphan subtrees  2705     ← exactly the missing set
```

**Where:** `node_is_indexable_tx` (`crates/pdfs-core/src/db/nodes.rs`).

**Root cause — the same one as B79.** A node was indexed only if walking
`parent_uid` reached a row with `parent_uid IS NULL`. Exactly one row is stored
that way (the My Files root). A device folder's root lives in `device` /
`sync_folder` and is **never persisted as a `nodes` row**, so `Downloads`,
`Pictures`, `Documents`, `Music` and `Videos` walk up to a parent that does not
exist and were judged unindexable, along with everything beneath them. Stale
`pdfs-acceptance-*` roots hit the same path.

The v16 backfill did *not* share the bug — it rooted its walk at any node whose
parent is null **or absent**. So the index was correct immediately after
migrating and then lost each subtree the first time one of its nodes was
rewritten. That divergence between backfill and write path is why this survived:
a fresh install looks fine.

**Fix.** Indexability now requires only that the walk terminates with nothing
trashed on the way; a cycle is still rejected explicitly (B82). `MIGRATION_V21`
(`SCHEMA_VERSION` → 21) rebuilds `nodes_fts` so existing installs recover
without waiting for each node to be rewritten, and fixes two gaps in the v16
walk it replays: descendants of a trashed folder stay out, and the walk is
depth-capped.

Replayed against a `.backup` of the live DB: **9276 non-trashed nodes → 9276
indexed** (from 6547), 300 rows under `Downloads`, `tickets.pdf` at
`Downloads/tickets.pdf`.

**Watch for.** That path is the second thing this uncovered: the backfill first
seeded an uncached-parent root with an empty path, so the migration indexed
`tickets.pdf` while a later upsert indexed `Downloads/tickets.pdf` — the same
node with two paths depending on which code wrote it. Any future rebuild of this
index has to match `path_of`, not invent its own root rule.

**Related, not a defect.** The local half of the prompt indexes 110,187 files,
63,399 of them (58%) the Go module cache. Candidates are capped at 1000 and
scored *after* SQLite, so for a common term the pool filled with vendored files
before a real one was considered — for "test", 367 of the 500 best-ranked
candidates came from `go/pkg/mod`. `SKIP_DIRS` gained `dist`/`build`, a new
`SKIP_PATH_SUFFIXES` covers `go/pkg/mod`, and both candidate functions gained a
whole-query prefix lane ahead of the existing single-character one.

**Test:** the acceptance case "regression B80" writes a file with a unique token in its name,
rewrites it, and waits for `pdfs search` to find it. In an on-demand sync folder, that file sits in
the device-folder subtree the index used to lose.

---

### B79 — Every write in an on-demand device-folder mount fails EACCES

**Status:** Fixed (verified live 2026-07-31, running in a locally rebuilt 1.2.1
package since)
**Found:** 2026-07-31, user on packaged 1.2.1: `touch ~/Documents/test` →
`Permission denied`, while the same operation under `~/ProtonDrive` succeeds.
**Where:** `crates/pdfs-fuse/src/state.rs`, `State::hydrate_access`

Not a mode-bit problem — the mount root reads `drwxr-xr-x` and the kernel's
`default_permissions` check passes. The denial comes from the queue guard:
`serve_create` → `Core::require_uid_writable`, which **intersects the access
every live inode space reports for that uid** (`lib.rs:721`) before anything
reaches `pending_op`.

The on-demand fork itself says `Owner`. The **primary** state says `Unknown`:

- `Core::hydrate` (`lib.rs:1012`) loads *every* `nodes` row into the primary
  state, including the subtrees that belong to on-demand device folders — they
  are on the same volume, in the same table.
- A device folder's `parent_uid` is the **device root**, which is never
  persisted as a node. In this account's DB all six device-folder roots
  (`Downloads`, `Pictures`, `Music`, `Documents`, `Videos`, `narl`) have
  `parent_uid = <device root>` with no matching row, so pass 2 parks them at
  `ORPHAN_INO`.
- `hydrate_access` then hit its "parent is not resident" branch, which had no
  answer and fell back to `Access::Unknown` — fail closed.
- `Unknown` is not writable, so the intersection denies every create, mkdir,
  write, rename, setattr and trash in every on-demand mount, permanently: those
  entries are never re-interned in the primary state, so nothing recomputes them.

`~/ProtonDrive` was unaffected because its nodes descend from `ROOT_INO`, which
`ProtonFs::new` hardcodes to `Owner`.

Two facts make this a *classification* bug rather than a policy one: the
persisted authority `Db::effective_node_access` already answers `Owner` for
exactly these uids (no `share_access` row covers them — the table holds only
`virtual~sharedwithme` and one accepted share), and the design table in
`mount-architecture.md` §2.2 says *not under a share, no role → Owner, fail
open*. The in-memory path disagreed with both.

**Fix:** the non-resident-parent branch now mirrors the persisted authority — a
recorded `share_access` row above the node still wins, otherwise fail **open**
to `Owner` on the mount's own volume and fail **closed** to `Unknown` on a
foreign one (`State::is_own_volume`). Foreign-volume shared content keeps its
fail-closed behavior, which is what B34 needs.

**Second-order effect, also fixed by the same change:** `downgrade_known_shared_access`
selects roots with `entry.access != Access::Owner`, so a `ScopeAccessLost` /
`SharedWithMeUpdated` event would additionally have force-downgraded every
device-folder tree to `Viewer` in memory.

**Tests:** `state::tests::own_volume_nodes_without_a_resident_parent_stay_owned`,
`foreign_volume_nodes_without_a_resident_parent_fail_closed`,
`persisted_authority_outranks_the_own_volume_fail_open`. The first fails on the
pre-fix branch with `left: Unknown, right: Owner`. The standing live guard is the
`regression B79` acceptance case, which finds a mounted on-demand device folder
through `pdfs locations --json` and writes into it (skipping when this machine
has none).

**Verified live (2026-07-31):** the packaged 1.2.1 daemon denies
`touch ~/Documents/pdfs-b79-test`, `mkdir`, and `>` redirect while
`~/ProtonDrive` accepts them; a local `--release` build of this fix accepts all
three on the same account and DB, the write drains (`pending_op` back to 0, the
new nodes carry real `G88km…` remote uids rather than local ones), and the
daemon log has no `403`/EACCES. `~/ProtonDrive/Shared with me/` stayed
`dr-xr-xr-x`, and the accepted editor-role share under it stayed writable — the
foreign-volume fail-closed path is unchanged.

**Side note for whoever runs this next:** stopping the daemon and touching a
file in an on-demand *mountpoint* while it is unmounted leaves that file in the
local directory, and `restore_ondemand_mounts` then refuses to mount over the
non-empty dir (`WARN … local dir is not empty; refusing to mount over it`).
Empty the directory and restart the unit.

---

### B78 — Profile backup fails: Cannot create file at the root of a device

**Status:** Fixed (verified live 2026-07-31). Same defect as **B68**, which was
found first on the managed-live matrix; B68's second half — making backup health
visible — is still open.
**Found:** 2026-07-29, user reported `upload profile: proton api error NotEnoughPermissions (http 422): Cannot create file at the root of a device`

The background task that backs up the machine's profile (sync folder mappings, pins, cache budget) currently attempts to write `profile.json` directly to the device root node (`device.root_uid`) on the Drive backend. The Proton Drive API has started enforcing a restriction that files cannot be created directly at the root of a device; they must be placed inside a folder.

**Consequence:** The upload is rejected with HTTP 422. The daemon retries when changes happen but the profile is never successfully backed up. Local changes (pinning, adding a sync folder) still take effect locally, but they will not be restorable on a new machine.

**Fix applied (matches the original `RECOVERY.md` spec):** the profile now lives
in a `.proton-drive-linux` folder inside the device root.

- `pdfs_core::profile::PROFILE_DIR_NAME` — the new constant, next to
  `PROFILE_FILE_NAME`.
- `profile.rs:ensure_profile_dir` — reuses the folder by name via the existing
  `find_device_child_folder`, creating it on the first save. Reuse-by-identity
  matters: a second folder of the same name would split the record in two with
  nothing to say which is current.
- `profile.rs:save_profile` — both upload branches (new file, new revision) now
  address the folder, never the device root.
- `profile.rs:load_profile` — reads the folder first, then falls back to a
  device-root `profile.json` written by an older client. The fallback is
  read-only and the legacy document is **not** trashed: another machine may
  still be running a pre-fix client that reads it.
- `profile.rs:list_restorable_folders` — filters `.proton-drive-linux` out, or
  the restore picker would offer to sync the bookkeeping back onto the machine
  it describes.
- `devices.rs:add_sync_folder` — refuses a local folder named
  `.proton-drive-linux`, which would otherwise be reused as the remote profile
  folder by name and then reconciled (i.e. overwritten) by the sync engine.

**Verified live (2026-07-31)** against the real account: first save logged
`created device profile folder name=".proton-drive-linux"` then
`profile backed up folders=6` with no 422; a second trigger reused the folder
(no second create) and uploaded a revision; `pdfs sync restore --json` lists
exactly the six device folders and not the profile folder.

**Tests:** `profile::tests::the_profile_is_never_uploaded_to_the_device_root`,
`loading_falls_back_to_a_legacy_device_root_profile`,
`the_profile_folder_is_not_offered_as_user_data` — source-level guards in the
style of `lib.rs`'s queue-guard ordering tests, because both upload branches are
pure network calls with nothing to assert offline.

**Not covered by this fix:** B68 also asks for backup *health* to be visible
(currently a `WARN` in the log and nothing in the UI), and for the
replacement-machine / fresh-state restore to be re-run end to end.

---

### B75 — Network work on fuser's single dispatch thread freezes the whole mount

**Status:** Fixed in-tree 2026-07-26 — live-validated. Found 2026-07-26 while
chasing what was thought to be a B74 regression.
**Impact:** any burst of concurrent writes froze the entire mount — not the
files being written, the *mount*. `ls` on an unrelated directory of it timed out
for minutes. The daemon itself stayed healthy throughout: the primary mount and
the control socket answered normally while a sync-folder mount was unreachable.

**Root cause.** `mount.rs` and `devices.rs` both build their session from
`Config::default()`, which leaves `n_threads` unset, and fuser 0.17 defaults it
to 1 (`session.rs:254`). One dispatch thread per mount reads a request, runs the
handler to completion, and only then reads the next. Six handlers were handed to
the [`Workers`] pool — `lookup`, `getattr`, `readdir`, `read`, `getxattr` and the
slow `serve_lookup` — and everything else ran inline, including handlers that
block on the API:

| handler | blocking work |
|---|---|
| `create` | `upload_file` to mint the node, then `fetch_node` — two round trips |
| `mkdir` | `create_folder`, then `fetch_node` |
| `rename` | `rename_node`, then `move_node`, plus a trash on the replaced-destination path |
| `unlink` / `rmdir` | `trash_nodes`; `rmdir` enumerates the folder first |
| `setattr` (path truncate) | `queue_truncate` → `fill_gaps`, which reads the kept prefix from the remote |

So eight applications each creating a file served one create at a time, and
every `read`, `open` and `lookup` on that mount queued behind them.

**Measured**, acceptance suite's `independent and shared-file concurrency` (8
threads × 16 files), and a 3-second `ls` of the mount root sampled every 4 s
throughout:

| | before | after |
|---|---|---|
| concurrency case | 200 s watchdog ×2, 37 s ×1 | 16.9 / 24.1 / 29.1 s, all pass |
| `ls` of the mount during the run | 33 of 55 probes timed out | 0 of 85 |
| `readdir stability` | 148.8 s | 62.9 s |
| `namespace operations` | 31.3 s | 15.7 s |

**Fix:** each of those handlers now parses its arguments inline — cheap, and it
keeps the error paths prompt — and hands the body to the worker pool as a
`serve_*` method, the pattern `lookup`/`readdir` already used. Metadata work
takes `Lane::Meta`; the truncate path takes `Lane::Transfer` because it can pull
a whole file.

**`release` was deliberately left inline, and this is load-bearing.** Moving it
too made all three concurrency runs fail with `concurrent file 1 mismatch`. The
kernel does not wait for a `release` reply before letting `close(2)` return, so
the only thing sequencing the staging of the written bytes against the `open` +
`read` an application issues immediately afterwards is that both are served by
the same dispatch loop. From a worker, the read overtakes the staging and is
answered from the remote's older revision. Taking `release` off the loop — worth
doing, since `queue_revision` gap-fills a partial write from the network — needs
a per-node "staging in flight" barrier that reads wait on, not the dispatch
loop's accidental ordering.

**Not fixed here.** `n_threads` is still 1; with the blocking handlers moved off,
the loop is short enough that raising it is a separate question. Related findings
from the same audit, still open: cache/reader validity is keyed on
`(mtime, size)` while the revision identity is `active_revision_id`
(`cache.rs:84` — two same-size revisions within one mtime second collide, which
is what a SQLite page rewrite looks like); `local_finish_scan` holds the daemon's
one SQLite connection across a full FTS5 trigram rebuild (`db/local.rs:79`);
`earliest_due_at` has no `<= now` filter where `next_due_op` does, so the drain
busy-spins when offline with a due op (`db/ops.rs:385` vs `:421`); and
`drain_local_node` deletes its op before the fallible `adopt_real_uid`
(`drain.rs:346`).

---

### B74 — A drained create never reaches a sync-folder mount's inode space, so the file reads as empty

**Status:** Fixed in-tree 2026-07-26 — live-validated. Found 2026-07-26 by the
expanded acceptance suite (`regression B70` case), then isolated to a broader
trigger.
**Impact:** on a *sync folder* mount (not `~/ProtonDrive`), a file whose create
was still queued reads back as **0 bytes for as long as the daemon runs**, even
though the bytes are on Drive intact. This is the write-to-temp-then-rename
pattern used by every browser download, most editor saves, `rsync`, and `git`.

**Not data loss.** An earlier revision of this entry called it permanent data
loss; that was wrong and is corrected here. The uploaded revision is complete and
correct: for every "lost" file the node row carried the right `size` and
`active_revision_state: "Active"`, and a daemon restart made all of them read
back with the expected sha256. Nothing had to be recovered. The defect was
entirely local and entirely in the read path.

**Reproduction** (on an on-demand mount, per file: write, close, rename, wait for
`pdfs status` to report the queue drained, then read back):

| scenario | result |
|---|---|
| plain name, never renamed | content intact |
| plain name, renamed after close | **0 bytes until restart** |
| `.crdownload`, renamed after close | **0 bytes until restart** |
| `.crdownload`, never renamed | content intact |
| already-settled file, renamed | content intact |
| any of the above, after a daemon restart | content intact |

The gap between `close()` and `rename()` does not matter — 0 s, 2 s and 20 s all
behave the same. The boundary is not timing but state: the affected node is one
whose **create op was still queued**, on a mount that is not the primary one.

**Root cause — one drain thread, many inode spaces.** The daemon mounts
`~/ProtonDrive` plus one FUSE session per `ondemand` sync folder. Each of those
is a `Core::fork_state` clone with its **own** `State` — its own `entries`,
`by_uid`, `children`, `next_ino` — while sharing `db`, `cache`, `pending` and
`client`. There is exactly **one** `pdfs-drain` thread in the process, owned by
the primary mount, and it serves the whole shared `pending_op` table.

So when a create queued by a sync-folder mount lands, the drain calls
`adopt_real_uid` — which looked only at `self.state`, the *primary* mount's inode
space. The fork's entry keeps its `local~…` placeholder uid forever. And
`Core::read_range` (`crates/pdfs-fuse/src/reads.rs:314`) short-circuits a local
uid to an empty vec:

```rust
if is_local_uid(uid) { return Ok(Vec::new()); }
```

which is why the read is silent, instant, and zero-length. A restart rebuilds
every state from the DB, where `remap_local_uid` had already written the real
uid, so the file reads correctly from then on.

Confirmed live: `read handler uid=local~1785067300752-0 fsize=140000` three
seconds after `pending create landed`, and at the same moment
`adopt_real_uid … hit=None strays=[]` — the primary state had no entry for the
uid at all. `/proc/<pid>/task/*/comm` showed 1 `pdfs-drain` against 8 fuser
sessions.

**Fix:** `Core` gained a `states: Arc<StateRegistry>` — a `Vec` of weakly-held
mounts that every mount publishes itself into (`Core::register_state`, called
from `mount.rs` for the primary and from `fork_state` for each fork), plus
`Core::for_each_state`, which walks every live inode space one lock at a time.
A uid is unique across mounts, so at most one state matches and the rest are
no-ops. Five drain sites were converted: `adopt_real_uid`, `adopt_drained_name`,
the conflict-copy `invalidate_listing`, the `active_writes` baseline rebase in
`refresh_after_upload`, and that function's closing `intern`.

**It was completely silent.** No `ERROR`, no `WARN`, no failed op, no conflict
copy, no retry — `pdfs status` reported the queue drained, because it had. Any
diagnosis that relies on the journal or on queue state will not see this.

**Regression cover:** `scripts/fuse-acceptance.py`, case
`regression B74: rename after close keeps its content` — the narrowest form
(plain names, no overwrite, no transient suffix). It failed in two consecutive
live runs before the fix and passes after it. The pre-existing B70 case failed on
the same cause and now passes too.

**Audit of the rest of the daemon.** Every background-thread `state.lock()` was
reviewed for the same shape. The rule that came out of it: **a uid is unique
across mounts, so uid-keyed work must be broadcast; an inode number is only
meaningful to the mount that minted it, so inode-keyed work must not be.** What
changed:

| file | site | why |
|---|---|---|
| `background.rs` | `apply_event` | the read-side twin of this bug — remote deletes, trashes and renames only ever reached the primary mount's tree |
| `sweep.rs` | conflict-copy `forget_or_unlink` | a conflict copy inside a sync folder lives in that fork's inode space |
| `sweep.rs` | `is_busy` | answered "idle" for every file open on a fork, letting the sweep delete one with a writer attached |
| `sharing.rs` | `rel_path_for_uid` | a share of a node in a sync folder could not be named |
| `drain.rs` | `node_place` | fell through to a DB lookup for fork-resident nodes |
| `lib.rs` | `queue_trash`, `rename`, `remove_replaced` (×2), `drop_local`, `restore` | uid-keyed `forget`/invalidate |

Deliberately left on `self.state`: `upload.rs` (`parent_ino`/`pino` are inode
numbers), the size-upgrade path in `lib.rs`, and `drain.rs`'s `root_uid`, which
is correctly primary-only. The 38 `filesystem.rs` sites are FUSE callbacks —
they already run on the right mount's session thread. `parent_is_gone` never
touches state at all; an earlier note here saying it did was wrong.

The registry is now a `StateRegistry` type with a unit test
(`state_registry_walks_every_live_mount_and_reaps_the_rest`) covering the case
this bug was: a fork that fails to appear in the walk, or one that lingers after
unmount.

**One regression came out of the audit, and is fixed.** Broadcasting
`apply_event`'s parent-listing invalidation meant forks started receiving
invalidations they had never received — and it invalidated a folder once per
event, while a burst of our own uploads produces one event per file all naming
the *same* folder. Every following lookup in that folder then re-enumerated it
from the API: quadratic in the folder's size.

Two mitigations, both in `background.rs`. A batch is collapsed to one
invalidation per folder — `apply_event` records the parent in `DirtyParents` and
`flush_dirty_parents` publishes it once after the batch loop (every `break` path
falls through to it). And a change the daemon made *itself* is recognised as its
own echo rather than treated as foreign: the drain records it
(`Core::note_self_change`, consumed once within `SELF_CHANGE_TTL_MS`), which
stops the feed's report of our own upload from evicting the content blob we just
sent. Neither weakens the result — the state after a batch is what it always was.

**The hang that showed up alongside this was a different bug, and this entry
originally misattributed it.** `readdir stability` at 133.94 s and a concurrency
case that blew past its timeout were blamed here on the invalidation storm. They
were not: the mount was freezing because network work runs on fuser's single
dispatch thread, which is B75. Fixing that took the concurrency case from two
timeouts in three runs to 16.9 / 24.1 / 29.1 s and `readdir stability` to 62.9 s.
The coalescing above is still worth having — it is a real amplification — but it
was never the stall.

**Note on B70:** B70's own fix was never implicated. The `.crdownload` park/un-park
behaves correctly in isolation; the empty read arrived with the rename, on the
same path a plain temp file takes. B70's live validation was blocked on this and
is now unblocked — its acceptance case passes.

---

### B73 — Unimplemented FUSE handlers log a WARN per probe

**Status:** Fixed in-tree 2026-07-26 — live-validated. Found 2026-07-26 by the
expanded acceptance suite.
**Found:** `scripts/fuse-acceptance.sh --live` step "unsupported operations refuse
cleanly". Each probe produced a multi-line `fuser` warning in the daemon journal:

```
WARN fuser: [Not Implemented] symlink(parent: INodeNo(0x2d), link_name: "symlink", target: "link-target")
WARN fuser: [Not Implemented] link(ino: INodeNo(0x94), newparent: INodeNo(0x2d), newname: "hardlink")
WARN fuser: [Not Implemented] mknod(parent: INodeNo(0x2d), name: "fifo", mode: 4516, umask: 0x12, rdev: 0)
WARN fuser: [Not Implemented] setxattr(ino: INodeNo(0x91), name: "user.pdfs.probe", flags: 0x0, position: 0)
WARN fuser: [Not Implemented] lseek(ino: INodeNo(0x93), fh: 0, offset: 0, whence: 3)
```

**Cause:** `ProtonFs` does not implement these callbacks, so `fuser`'s default
trait method answers `ENOSYS` *and logs at WARN*. The refusal is correct — the
acceptance suite accepts every one of them as a clean refusal — but the logging
is not conditional on anything the user did wrong.
**Impact:** cosmetic, but these are not exotic calls: `git` probes symlinks,
`cp -a` probes hard links, `tar` and `cp --sparse` probe `SEEK_HOLE`/`SEEK_DATA`
(`whence: 3` above is `SEEK_DATA`), and any xattr-aware tool probes `setxattr`.
Warnings that look like faults bury real ones and make both `--journal-check`
and manual triage noisier.
**Measured** across two full acceptance runs against one daemon lifetime (PID
887441, mount never remounted):

| op | warnings | behaviour |
|---|---|---|
| `link` | 11 | repeats on every call |
| `symlink` | 4 | repeats on every call |
| `mknod` | 2 | repeats on every call |
| `setxattr` | 1 | kernel cached the `ENOSYS`; never asked again |
| `lseek` | 1 | cached |
| `copy_file_range` | 1 | cached |
| `fsyncdir` | 1 | cached |

So the FUSE kernel module remembers `ENOSYS` for the file-level operations and
stops issuing them for the lifetime of the mount, but not for the namespace
operations, which are re-issued forever.

`link` leads for a sharper reason than "tools probe it": git uses `link()` to
place **every loose object**, falling back to `rename()` when it fails. In one
workloads run, 9 of 10 `link` warnings carried a 38-hex-character name — the
`.git/objects/ab/<38 hex>` layout — from just 3 commits over 3 files. The volume
is therefore proportional to work done, not a fixed startup cost: a `git clone`
of a real repository emits one multi-line warning per object. The lone `symlink`
that is not the acceptance probe is git's `core.symlinks` detection at
`git init` (a random name pointing at `testing`).

That moves this from cosmetic to a genuine operational problem: ordinary use of
git inside a mount can bury every other log line.

**Fix (applied):** all seven callbacks are now implemented explicitly in
`crates/pdfs-fuse/src/filesystem.rs`, each answering with **the same errno
`fuser`'s default would** and nothing else — no WARN. Following `ioctl`
(which already used this pattern and says why in its comment), the errno
contract is unchanged, so the acceptance suite's clean-refusal assertions hold
byte for byte:

| op | errno | why that one |
|---|---|---|
| `symlink`, `link` | `EPERM` | meaningful operation, unrepresentable on Drive; git falls back to `rename()` |
| `mknod` | `ENOSYS` | no devices/FIFOs/sockets; regular files arrive via `create` |
| `setxattr` | `ENOSYS` | surfaces as `EOPNOTSUPP`; reads stay implemented for the thumbnail interface |
| `fsyncdir` | `ENOSYS` | kernel absorbs it and reports success; dir changes are already durable in SQLite |
| `lseek`, `copy_file_range` | `ENOSYS` | **must stay** `ENOSYS` — it is what makes the kernel emulate `SEEK_HOLE`/`SEEK_DATA` and coreutils fall back to read/write instead of failing |

Only the three namespace ops were strictly required (the other four silence
themselves once the kernel caches `ENOSYS`), but implementing all seven keeps the
refusal explicit and documented at the call site rather than inherited.

`copy_file_range` has since been implemented: the daemon copies a range whose bytes are on this
machine (an open write handle, a queued write, the cache) into the destination's scratch file,
and answers `EOPNOTSUPP` for anything it would have to download. Unlike `ENOSYS`, that errno makes
the kernel copy that one call through read and write and keeps asking the daemon next time.
A warm `cp` of a 256 MiB file inside the mount went from about 100 MiB/s to about 450 MiB/s
(sim, debug build; `a_copy_inside_the_mount_measures_its_speed`).

**Verified:** full live acceptance run after the fix — 19 pass / 1 skip, the
capability diff identical to the pre-fix run, and **0** `Not Implemented` lines
in the journal across the whole run (was 17, 10 of them `link`).
**Regression cover:** the acceptance suite's clean-refusal probes assert the
errno contract; they pass unchanged.

---

### B72 — `pdfs trash` never returns

**Status:** Fixed and verified live (2026-12-25)
**Found:** capturing a trash baseline before the B69/B70 live validation. `pdfs trash`
produced no output and was still running when killed at 120 s. Daemon was healthy
and every other CLI call (`pdfs sync list`, `pdfs --version`) returned promptly.
**Where:** `Core::list_trash` (`crates/pdfs-fuse/src/lib.rs`). Not the CLI: the
client's 120 s `READ_TIMEOUT` (`pdfs-core/src/control.rs`) is what ends the call,
and the daemon never writes a response line.

**Root cause.** The trash of this account had never been fetched successfully —
`trash` table empty, no `trash_synced_ms` in `sync_state`. `list_trash` therefore
always took its "never fetched → `rt.block_on(refresh_trash())`" branch, which:

- materialized the *entire* trash in one `enumerate_nodes` call (one S2K unlock
  per node) before persisting anything, so nothing was ever saved and no later
  request could be served from the DB;
- had no single-flight guard on that branch (only `spawn_trash_refresh` did), so
  every attempt started another full refresh;
- was never cancelled when the requester timed out, because the control handler
  sits in `block_on` on its own thread and nothing signals it.

So each look at the trash added a permanent, full-cost refresh to the daemon.
Measured on the live daemon after a handful of GUI/CLI attempts: **11 stale
`pdfs-control` threads**, RSS 2.9 GB. Concurrent with a drain backlog that was
uploading conflict copies continuously (1991 `Conflict` activity rows, multi-GB
uploads), none of the refreshes ever finished.

**Fix (in-tree).** `list_trash` never blocks on the whole refresh: it kicks the
single-flighted background refresh, waits at most `TRASH_FIRST_WAIT` (20 s, well
under the front-end read timeout) on a `Notify`, and answers with whatever has
materialized. `refresh_trash` now materializes in `TRASH_MATERIALIZE_CHUNK` (150)
batches, persisting the cumulative listing after each one, and logs the uid count
plus per-batch and total elapsed at INFO/DEBUG — previously the whole path was
silent, which is why the stall could not be located from the journal.

**Still open:** *why* one refresh is slow enough to matter. The new INFO lines
(`trash refresh: enumerated` / `batch` / `done`) answer that on the next run:
whether `enumerate_trash_node_uids` returns at all, how many nodes the trash
holds, and the per-batch cost. If the count is large, materializing with
`enumerate_nodes_light` (skips the per-file node-key S2K; `size` would fall back
to on-storage size) is the next lever.

**Impact:** the trash listing is the user's recovery path after any destructive
operation, including the B71 sweep. It needs to work before the sweep is allowed
to trash anything.

**Measured live (2026-12-25).** 4.4.3 with a new database: 78 items in the trash were listed in 2.8 s and
878 in 5.4 s, of which 0.4 s was the list of uids. The next `pdfs trash` was answered at once. So the
first refresh is no longer slow enough to matter.

---

### B71 — Conflict sweep is not production-ready (auto-trash loop, CRIT-13)

**Status:** Fixed (unverified). Items 1 to 4 were fixed on 2026-07-26, the rest on 2026-12-25. The sweep
stays report-only by default; `enforce` has not been run on a live account.
**Where:** `crates/pdfs-fuse/src/sweep.rs`, spawn site `crates/pdfs-fuse/src/mount.rs`,
config surface `crates/pdfs-core/src/config.rs`.

The B69 fix (see above) shipped a `pdfs-conflict-sweep` thread that **trashes user
files on the real Drive** from a background loop. The identity check itself is
conservative (equal size *and* equal `content_sha1`, missing digest treated as
divergent), but the machinery around it is not yet safe to run unattended. Review
found the following, ordered by severity. Each is a separate defect; they are
grouped because they gate the same feature.

**Blockers (all fixed 2026-07-26 — the sweep may not trash anything without them):**

1. **Data-loss race — trash-then-discard (CRIT).** `remove_conflict_copy`
   (`sweep.rs:137-155`) trashes the node remotely and *then* calls
   `discard_queued_ops(uid)`, which deletes the node's queued ops **and discards
   their staged blobs** (`lib.rs:1544-1553`). The decision was made from the
   `load_all()` snapshot taken at `sweep.rs:77`, with network round trips in
   between. A user edit landing in that window is destroyed — the queued write is
   dropped and its staged bytes, which may be the only copy, are discarded. This
   violates the invariant that `staging/` is never purged. *Fix:* re-read the node
   from the DB and re-verify `active_revision_id` immediately before trashing;
   skip the node outright if `Core.pending` or the op table has any entry for it;
   never let the sweep discard staged bytes.
2. **No kill-switch (CRIT).** `mount.rs:234-239` spawns the loop unconditionally.
   There is no `AppConfig` field and no environment override, so the only way to
   stop a destructive background loop is to uninstall. *Fix:* add
   `AppConfig.conflict_sweep: Option<bool>` (same `Option` idiom as `cache_budget`
   / `ignore_patterns`), a `PDFS_CONFLICT_SWEEP=off` override for support, and a
   Settings toggle.
3. **Open handles ignored (HIGH).** Nothing checks for a live file handle before
   `forget_or_unlink` + `evict_reader`, so the sweep can trash a node a reader
   currently has open. *Fix:* skip nodes with open handles.
4. **Enforcing on day one (HIGH, process).** The sweep exists because B69 proved
   the previous revision-identity check was wrong; betting deletion on the
   *replacement* check in the same release, with no field evidence, is the wrong
   order. *Fix:* ship report-only (log `would-trash` plus the existing
   `ActivityKind::Conflict`), collect a release cycle of real logs, then flip to
   enforcing.

**Fix for 1–4 (landed 2026-07-26):**

- **`SweepMode`** (`pdfs-core/src/config.rs`) — `Off` / `Report` / `Enforce`,
  serialised into `AppConfig.conflict_sweep` (`#[serde(default)]`, so configs
  predating the field still load). `Default` is **`Report`**, which is blocker 4:
  an existing install that has never heard of the setting cannot get the
  enforcing behaviour on upgrade. `AppConfig::resolved_conflict_sweep` layers
  `PDFS_CONFLICT_SWEEP` over the stored value; the precedence is a pure
  `resolve_sweep_mode(env, stored)` so it is testable without mutating process
  state. An unparseable value falls through to the config rather than guessing a
  mode in either direction.
- **Spawn gate** (`mount.rs`) — `SweepMode::Off` skips the thread entirely rather
  than starting an idle one, so the setting is verifiable from outside the
  process (`ls /proc/<pid>/task/*/comm`). Both branches log the resolved mode at
  startup. `mount` grew past clippy's argument limit, so `username` +
  `sweep_mode` moved into a `MountOptions` struct resolved by the caller —
  `mount` still reads neither config nor environment.
- **Interlocks** (`sweep.rs::duplicate_still_removable`) — re-checks, immediately
  before the destructive call, everything the pass decided from its stale
  snapshot: no queued op (new `Db::has_any_op`, a cheap `COUNT` — a queued op
  means bytes are owed an upload and `discard_queued_ops` would throw away the
  staged blob holding them), no open write handle or shared scratch file
  (`Core::is_busy`, checking `active_writes` + `handles` under one `State` lock),
  and the node still at the same revision id, size, digest, name, parent and
  untrashed state. Any doubt — including a failed DB read — means leave it alone:
  a copy that survives to the next pass costs nothing, a wrongly removed one
  costs data. This is blockers 1 and 3.
- **Testability** — the decision moved into a pure
  `decide(node, sibling, base, mode) -> SweepAction`, the same extraction used
  for `revision_changed` and `is_own_self_supersede`; everything that can fail or
  race stays in the caller. Tests now cover removal-when-enforcing,
  report-mode-never-removes, size-differs, digest-differs, missing-digest in both
  directions, and orphaned copies. Gate: `cargo fmt` / `clippy -D warnings` clean,
  `cargo test --workspace` 282 passed (was 270).

**Should fix:**

5. **`load_all()` every pass (MED).** Each 300 s pass pulls the entire node table
   into a `Vec<StoredNode>` and builds a full `(parent, name)` `HashMap`. *Fix:*
   query only conflict-named rows (`name LIKE '% (sync-conflict %'`) and look up
   siblings per parent — O(conflicts), not O(drive).
6. **No batching or per-pass cap (MED).** The B69 incident produced 151 copies;
   that is 151 sequential `trash_nodes` calls in one pass with no cap and no
   backoff. `trash_nodes` takes a slice — batch it and cap per pass.
7. **`online` sampled once per pass (MED).** Read at `sweep.rs:100`, ahead of a
   loop that does network I/O; going offline mid-pass yields a long run of failing
   calls. *Fix:* bail on the first transport error.
8. **Ambiguous sibling index (MED).** `by_parent_name.insert` (`sweep.rs:97`) is
   last-write-wins, so with duplicate `(parent, name)` rows the surviving entry
   depends on `load_all` row order. *Fix:* make the choice deterministic or skip
   ambiguous parents.
9. **Trashed ancestors (LOW).** A copy under a trashed folder finds no live
   sibling and is flagged "orphaned", spamming the activity feed. *Fix:* skip
   nodes with a trashed ancestor.
10. **SHA-1 provenance unverified (MED).** `is_identical` (`sweep.rs:181`)
    compares digests without asserting they belong to the current
    `active_revision_id`. A stale `XAttr` digest from an earlier revision plus a
    size collision would delete real data. (The *missing* digest case is already
    handled correctly.)

**Also required to close:**

- **Tests.** The *policy* is now covered via the pure `decide` (see above). Still
  untested are the *interlocks*, which need a `Core`: pending-op→skip,
  open-handle→skip, revision-moved→skip, offline→skip. Those want a test harness
  that can build a `Core` against a temp DB and a stub client.
- **`conflict_notified` is unbounded.** `HashSet<NodeUid>` that only grows except
  on trash (`sweep.rs:157,170`).
- **Docs.** `docs/ARCHITECTURE.md` thread map does not list `pdfs-conflict-sweep`;
  `docs/RECOVERY.md` needs a "the sweep trashed a file, recover it from Proton
  trash" path.

**Fix for the rest (2026-12-25):**

- **5** was fixed earlier: the pass asks for names with the marker (`Db::live_files_named_with`).
- **6:** still one call per copy, on purpose. What is read again just before the call is only worth
  something right before it, and a batch puts the other copies in between. The sweep runs on its own
  thread, and nothing waits for it.
- **7:** the link is asked for before each copy, and an error that means Drive cannot be reached marks the
  mount offline, which ends the trashing for that pass.
- **8:** with several files of the original's name, the copy is a duplicate only if all of them have its
  content.
- **9:** a file under a folder in the trash is not a live file for the query.
- **10:** the digest was wrong in one way: a write that is still queued changed the node's size and kept
  its digest. An original edited to other content of the same size counted as identical to the copy of its
  old content, and `enforce` would have trashed the copy. The digest now goes with the old size
  (`nodes::set_unsealed_size`). The original is also read again just before the copy is trashed, and an
  original that is open, has a queued write or is gone keeps the copy.
- `conflict_notified` keeps only copies that are still there.
- **Tests** for each interlock, against the fake Drive and a temporary database (`sweep::tests`).

**Mitigating context from the 2026-07-26 pre-run snapshot:** the account had only
2 conflict copies left, both divergent in size *and* `content_sha1`, so the
correct behaviour for the first live pass is to trash nothing.

---

### B70 — Browser in-flight temp files uploaded and conflict-forked on the on-demand mount

**Status:** Layers A + B fixed in-tree 2026-07-25 — **live-validated 2026-07-26**.
Validation was blocked until B74 was fixed (its scenario ends in a rename, which
B74 made read back as empty); with that out of the way the acceptance case
`regression B70: transient download name is not sealed` passes live.
**Found:** triaging the divergent conflict copies B69 left behind. In `~/Downloads`
(an on-demand mount) the complete files had been forked into `(sync-conflict)`
copies while their truncated partials kept the canonical name — e.g.
`teamspeak.tar.gz` (30 MB partial live vs a 3.77 GB conflict copy) and `nils.zip`
(17 MB vs 3.18 GB). The conflict copies were byte-exact to the user's independent
gdrive backups, proving the *conflict copy* was the finished download and the
*live* file the stub. The smoking gun: four `Unconfirmed NNNNN (sync-conflict …).crdownload`
copies — Brave's in-flight temp files, forked *mid-download*. User confirmed the
trigger: downloading with Brave directly into the on-demand folder, where a stall
+ "resume" is routine.
**Where:** on-demand write path — `crates/pdfs-fuse/src/filesystem.rs` `release`
(`queue_revision`, ~line 780) and `rename` (~line 933); drain seal in
`crates/pdfs-fuse/src/drain.rs`. The existing ignore system
(`crates/pdfs-core/src/syncignore.rs`, `DEFAULT_IGNORE_PATTERNS`) is wired **only**
into mirror reconcile (`sync.rs`), so it never sees on-demand writes.

**Cause:** A browser downloading into the mount writes a growing temp file
(`*.crdownload`, or `*.part` for Firefox) and, on a stall, closes the fd. `release`
hands every closed write to `queue_revision`, so a *partial* revision gets sealed
as the canonical file. On resume the browser reopens and rewrites the full file;
its baseline revision has moved (the client sealed the partial itself), so the
drain diverts the finished bytes into a `(sync-conflict)` copy. Net: the stub wins
the name, the real file is exiled to a conflict copy, and every abandoned
`.crdownload` is uploaded as its own multi-hundred-MB node. Unlike B69 this is a
*genuine* two-revision divergence, so B69's revision-id detection correctly refuses
to auto-sweep it — the fix has to stop the fork from happening, not reconcile it
after.

**Fix — two layers, both without an SDK release (A stops transient names ever
sealing; B stops a single-writer resume forking against its own seal):**

- **A — transient names never seal a revision until finalized (done 2026-07-25).**
  A new `syncignore::is_transient_name` recognises browser download temps
  (`*.crdownload`/`*.part`/`*.partial`/`*.download`), generic scratch
  (`*.tmp`/`*.temp`), editor swap/backup (`*.swp`/`*.swx`/`*~`), and office/lock
  files (`.~lock.*`, `~$*`). On `create` (filesystem.rs) a transient name is kept
  **purely local** — no empty remote node is minted — and its queued create is
  **parked**: `next_attempt_at` is set to the new `PARK_UNTIL` sentinel so
  `Db::next_due_op` never selects it. Written bytes still ride on that create via
  the existing `attach_blob_to_create`, whose `next_attempt_at` reset now
  *preserves* a park (SQL `CASE … >= PARK_UNTIL`), so a growing download attaches
  revision after revision without ever waking the drain. The finalize `rename`
  (`foo.crdownload → foo`) goes through the existing `is_local_uid` branch
  (`rewrite_op_target` renames the queued create); when the old name was transient
  and the new one is not, it calls `Db::set_create_hold(uid, false)` and wakes the
  drain, so the *completed* file uploads exactly once. Net: no partial and no
  abandoned temp ever reaches Drive, and nothing forks. Reuses the whole
  create/attach/rename/drain pipeline — the only new surface is the predicate, the
  `PARK_UNTIL` sentinel, `set_create_hold`, a `hold` arg on `queue_local_node`,
  and the attach-preserves-park `CASE`. Tests: `syncignore` predicate cases +
  `db::a_parked_transient_create_stays_off_the_drain_until_finalized`. No SDK
  dependency.
  - *Not yet covered by A:* apps that write the final name in place with **no**
    temp suffix (rare), and Firefox multi-connection `.part` files that it may
    rename per-segment — those still rely on B. An abandoned transient file (a
    cancelled download left on disk) now stays local-only forever rather than
    polluting Drive; a later janitor could reclaim its staged blob.
- **B — don't self-conflict a single-writer sequential rewrite (done 2026-07-25,
  no SDK dep).** The safety net for names A does not recognise (an app writing the
  final name in place, Firefox per-segment `.part` renames, or any resume the
  in-memory rebase machinery missed). The daemon now records the server revision
  id it *itself* seals per node (`Core.own_sealed_revs`, written in
  `refresh_after_upload` where the sealed node is already fetched, dropped on
  trash). When a queued write drains and `revision_changed` fires,
  `Core::revision_conflict` checks whether the remote sits at one of *our own*
  sealed revisions (pure `is_own_self_supersede`): if so, no other device touched
  the file — it is a single-writer stall→resume — so it chains (supersedes)
  instead of forking a `(sync-conflict)` copy. Gated on `meta.complete`: an
  incomplete blob's gaps still refer to the stale base, so it keeps the
  non-destructive conflict-copy path. This is a superset guard over the existing
  `refresh_after_upload`/`rebaseline_pending` rebasers, which only fire while a
  handle/op is live; B catches the windows they miss (fresh open during the
  earlier upload's flight, a stale inherited baseline). Tests: `is_own_self_supersede`
  cases in `drain.rs`. *Residual:* the map is in-memory only, so a daemon restart
  between the partial seal and the resume drops the record and that one write can
  still fork — narrow, and B69's revision-id keying already covers the mtime-drift
  half. A persisted own-seal ledger would close it.

**Triage of the copies already made is done (2026-07-25):** all completed files
were promoted back to their canonical names (metadata-only rename, no re-upload)
and the abandoned `.crdownload` stubs trashed.

---

### B69 — Spurious `(sync-conflict)` copies from mtime-keyed revision identity (B16/B25 root fix)

**Status:** Fixed — offline-tested 2026-07-25, **live-validated 2026-07-26** (see below)
**Found:** 2026-07-24, user reported `test_export (sync-conflict 1784898786).xml` created after a normal save from an application into the on-demand mount. A full-mount scan turned up ~156 conflict copies; 151 were byte-identical to their live sibling.
**Where:** `crates/pdfs-fuse/src/{drain,filesystem,lib,state,sweep,sync,sync/planner}.rs`, `crates/pdfs-core/src/cache.rs`, `crates/pdfs-core/src/control.rs`; SDK `proton-drive-rs` `node.rs`/`client.rs`/`public_link.rs`.

**Cause:** Two independent false-positive sources, both from `(mtime, size)` being used as a revision identity (the weakness B25 flagged; the recurrence B16 could not fully close):
1. **Re-stamped mtime.** `revision_conflict` compared the queued write's baseline mtime against the remote's. The server stamps a sealed revision with its own commit time (`…780`), a few seconds off the optimistic time the client baselined at (`…777`). Same bytes, same size, drifted mtime → the drain diverted the write into a conflict copy of its own base.
2. **First-sync of pre-existing files.** `plan_file` classified `(local, remote, no-baseline)` as `Conflict`, so the *first* reconcile of a folder cut a conflict copy of every file that already existed identically on both sides — the ~151-file storm, all in one ~40s window.

**Fix:** Make conflict detection key on the server **revision id**, the true identity (it advances iff a new revision was sealed):
1. **SDK** exposes `active_revision_id` and `content_sha1` (plaintext SHA-1 from the revision's decrypted `XAttr`) on `NodeKind::File` — both already on the wire / already decrypted, no extra round trips.
2. **`Baseline`** gains `revision_id`, captured at write-open (`WriteHandle.base_revision_id`) and carried across supersede/rebaseline like the mtime. `revision_changed` (extracted, pure, unit-tested) trusts the id when both sides have it and only falls back to `(mtime, size)` for an old sidecar. A re-stamped mtime on the same id is no longer a conflict; a same-size edit by another device (new id) still is.
3. **Planner** adds `FilePlan::AdoptBaseline`: a no-baseline pair of equal size is recorded into the baseline instead of conflicted. Divergent sizes stay a real conflict.
4. **Auto-sweep** (`sweep.rs`, `pdfs-conflict-sweep` thread, 5-min cadence): removes conflict copies proven identical to their live sibling (equal size **and** equal `content_sha1`, trashing the copy remotely) and surfaces divergent/orphaned ones once as a new `ActivityKind::Conflict` entry. Never removes a copy it cannot prove is a duplicate.

**Verified:** `proton-sdk-rs` 50/61 lib tests + clippy clean; client `cargo fmt`/`clippy -D warnings`/`cargo test --workspace --locked` all green (258 tests, incl. new `revision_changed`, planner `AdoptBaseline`, and `conflict_base_name` cases). The 151 identical copies were removed manually during triage; the 5 divergent ones are left for the user.

**Live validation (2026-07-26):** 1.1.0 installed over the production account (6
FUSE mounts of real data), daemon restarted, sweep observed across its warmup pass
and a full 5-minute interval. Pre-run snapshot: exactly 2 `(sync-conflict)` copies
left on the account, both divergent in size *and* `content_sha1`, so the correct
behaviour was to remove nothing. Result: **nothing removed** — the conflict
manifest was byte-identical before and after, the activity feed gained zero
`auto-removed duplicate` entries, and the copies were flagged `differs from …` as
intended. (The 40 `trash` entries in the feed for that window are
`trashed from the mount` — a previous FUSE-acceptance run's queued cleanup ops
replaying through the drain, unrelated to the sweep.) The sweep's *removal* path
therefore remains unexercised against a real account; it is now report-only by
default (B71) precisely so that stays true until there is field evidence.

**Shipping note (resolved 2026-07-25):** the client's revision-id/sha1 use depends on new SDK surface (`proton-sdk`/`proton-drive-rs` **0.2.2**). That version is now **published to crates.io**; the client's workspace deps were bumped `"0.2"` → `"0.2.2"`, the `Cargo.lock` re-resolved to the registry crates, and the local `[patch.crates-io]` shim removed. No local patch remains. (Live validation of the fix against a real account is still pending.)

---

### B68 — Profile backup cannot be written to the device root

**Status:** Fixed. The destination (2026-07-31, see **B78**) and the restore (2026-12-25) are verified
live. The retry of a failed backup is tested in simulation only.
**Found:** complete managed-live mode matrix against the 1.0.0 release binary
**Where:** `crates/pdfs-fuse/src/profile.rs`, profile backup destination

**Repro:** Every sync-folder registration or mode transition attempted the
profile backup and received `NotEnoughPermissions` (HTTP 422): `Cannot create
file at the root of a device`. The filesystem matrix itself passed, but profile
backup never became durable remotely.

**Impact:** The recovery feature appears active but does not preserve the device
profile, so a replacement machine still lacks modes, pins, mount settings, and
the explicit remote-folder mapping. Repeated retries also add noisy warnings.

**Required fix/test:** Store the profile below a writable application folder
rather than directly at the device root, reuse that folder by stable identity,
and make backup health visible. Verify upload, replacement, restart restore, and
byte-identical fresh-state recovery on a dedicated account.

**Fix for the health of the backup (2026-12-25).** A save that failed was dropped with a line in the journal.
A folder added offline was in no backup until something else changed. The change is now noted in the database
(`profile_due_since`) until a save took it, and a save that failed is tried again after 5 s, 30 s and 5 min, and
when the link is back or the daemon starts. `pdfs diagnose` shows when the last save got through, or since
when one is waiting and why. A change made just as a save ended could also be left out, and is not any more.

The first save of a new computer could fail on its own: it listed the folder it had just made, which Drive
may not list yet. It knows that folder to be empty and does not ask any more.

Without a computer on Drive there is nothing to save, and `pdfs diagnose` gives no time then. A save that
fails notes the change again if the save before it took that note.

**Test:** `sim::daemon::tests::a_settings_backup_that_failed_offline_is_made_once_online`,
`profile::tests::the_outcome_of_a_save_is_noted` and `a_failed_settings_backup_is_a_warning`.

**Restored on a new computer, live (2026-12-25).** 4.4.3 on a dedicated account: a mirror folder and an
on-demand folder with 21 files each, a pin and an ignore pattern. The settings, state, cache and both
folders were moved away and the client was started anew. The host name was the same, so `pdfs sync restore
--yes` found the computer without `pdfs devices adopt`. Both folders were back in their modes, all 42
files byte-identical, with no conflict copies. The ignore pattern did not come back (B382). The pin did
not either, which `RECOVERY.md` lists as a known gap.

---

### B67 — Fresh-state restore can silently select a new device (HIGH-22)

**Status:** Fixed (unverified)
**Found:** 2026-07-22, 1.0 disaster-recovery audit
**Where:** device discovery/adoption; `docs/RECOVERY.md`

**Cause:** Restore depends on hostname and folder basename. After local-state
loss, a mismatch can silently create/select another device rather than attach
the intended remote roots, making recovery appear complete while data is absent.

**Required fix/test:** Require explicit adoption/confirmation on ambiguity and
show old/proposed device and root IDs. Test state loss, hostname change,
duplicates, renamed folders, multiple devices, and byte-identical restoration.

**Repro:** `sim::daemon::tests::asking_what_can_be_restored_registers_no_computer` and
`sim::daemon::tests::two_computers_with_this_hostname_are_not_guessed_between`, both from the two cases
in #381.

**Fix.** Finding out which computer this is and registering it are separate steps
(`Devices::identify`, `Devices::ensure_device`). Asking what can be restored registers nothing. When
several computers have this hostname, or a restore finds none with it while the account has others, the
request fails with `ErrorKind::ChooseDevice`: the CLI lists the computers and the command to run, and
the app asks. `pdfs devices adopt --new` is the answer that it is none of them.

**Verified:** the two simulation tests. The drill of [RECOVERY.md](RECOVERY.md) ran on a live account on 2026-12-27:
with the client's database, cache and settings gone, `pdfs devices adopt` and `pdfs sync restore --yes` brought back a
mirror folder and an on-demand one, 32 files the same byte for byte, with an empty folder, the modes, a file kept offline and an
ignore pattern. The sign-in was kept.

---

### B66 — Local-only pending data is not protected at shutdown (HIGH-21)

**Status:** Fixed, unverified live
**Found:** 2026-07-22, 1.0 recovery audit
**Where:** shutdown, CLI/GUI status, logout/unregister workflows

**Cause:** Undrained writes may exist only on one machine, but there is no flush
command with a completion contract, prominent pending byte/count health, or
shutdown/logout warning/inhibition.

**Required fix/test:** Add `pdfs sync flush`, expose pending operations/bytes
and last errors, and protect destructive lifecycle actions. Test offline stop,
logout, unregister, reboot, retry exhaustion, and drain. Credential removal must
never delete staged bytes.

**Fix:** `crates/pdfs-fuse/src/inhibit.rs` takes a logind shutdown inhibitor
(`systemd-inhibit --what=shutdown --mode=block`) while the queue holds changes
the drain can send, and lets it go once they land. Parked transient files and
changes that need the user are left out, so they never hold a power-off up for
good. `pdfs sync flush` retries failed changes and waits for the queue, with
its own exit codes for "needs you" and timeout. `pdfs logout` and the app's
Sign Out dialog say how many changes are still queued and that they stay
staged. Credential removal never touched `staging/`.

**Verified:** unit tests for which work holds the lock; `systemd-inhibit` in
block mode taken by a user process on 2026-11-21. A power-off with a queued
upload is still owed.

---

### B65 — Release artifacts lack supply-chain verification (MED-11)

**Status:** Fixed (unverified). No release has gone through it yet
**Found:** 2026-07-22, 1.0 supply-chain audit
**Where:** CI and release workflows

**Cause:** Releases do not enforce advisory/license policy or publish signed
provenance, SBOMs, and verifiable checksums for exact distributed artifacts.

**Required fix/test:** Add locked audit/license gates, SBOM and provenance,
checksums and signatures, documented verification, and an independent clean-job
verification/install test.

**Fix:** The release workflow checks `deny.toml` before it publishes. It adds a CycloneDX SBOM of
`Cargo.lock` and `SHA256SUMS` to the release and attests every file with GitHub's build provenance,
which needs no key of our own. A job of its own then downloads the published release, verifies each
file and installs the `.deb` in a clean Ubuntu, before the AUR and COPR packages are built.
Third-party actions are pinned to a commit. The steps are shared by the apps and live in
[proton-rs](https://github.com/narrrl/proton-rs/tree/main/.github/actions).
[INSTALL.md](INSTALL.md#check-a-download) says how to check a download.

**Test:** `release-actions.yml` in proton-rs attests and verifies a small file. The `.deb` of 4.5.0
passes the install step.

---

### B64 — Stable publishing lacks data-safety and recovery gates (CRIT-12)

**Status:** Partly fixed — automated gates and managed-live matrix pass; recovery approval remains open
**Found:** 2026-07-22, 1.0 release audit
**Where:** CI and `.github/workflows/release.yml`

**Cause:** A tag can publish without required format/lint/tests, offline and
dedicated-account live acceptance, migrations, or crash/recovery drills. Fixes
still marked unverified can ship as stable.

**Required fix/test:** Publish immutable RC artifacts only after all workspace
checks, full managed mode matrix, migration/power-loss recovery, clean install/
upgrade tests, and explicit sign-off for every critical/high integrity issue.

**What is needed (2026-12-26).** A decision by the maintainer, not code that someone else can write first. The
release workflow runs the checks, the offline acceptance suite and an upgrade through apt before it publishes,
and `Before a release` in [TESTING.md](TESTING.md#before-a-release) lists the runs on test accounts. Nothing
makes a tag wait for those. A GitHub environment with a required reviewer would, set in the repository's settings
and named in the `publish` job. The one there is, `rpm signing`, has no reviewer. If a release should not wait,
this can be closed as accepted.

---

### B63 — Release version identity is inconsistent and unenforced (HIGH-20)

**Status:** Fixed (2026-12-17). Every crate takes its version from `[workspace.package]`. The
identity sent to Proton is built from it (`APP_VERSION` and `USER_AGENT` in
`crates/pdfs-core/src/config.rs`, checked by `the_client_identity_follows_the_release`), and an old
config holding the fixed `0.1.0-alpha` identity follows the release too. A tag whose version differs
from `Cargo.toml`, `packaging/PKGBUILD` or the RPM spec fails the release workflow, and the AppImage
and Nix builds check `pdfs --version`. Originally: Partly fixed — tag/workspace/PKGBUILD equality is
enforced; protocol identity remains.
**Found:** 2026-07-22, 1.0 release audit
**Where:** manifests, client identity constants, tags, release workflow

**Cause:** Workspace/binary versions, protocol identity strings, and tags can
disagree; the workflow trusts any `v*` tag without checking package metadata or
installed `--version` output.

**Required fix/test:** Establish one version source and fail CI on every tag,
manifest, package, and binary mismatch. Document any intentionally independent
protocol identity.

---

### B62 — Debian artifact omits required service and autostart units (HIGH-19)

**Status:** Fixed in workflow; clean-install VM verification pending
**Found:** 2026-07-22, 1.0 packaging audit
**Where:** `.github/workflows/release.yml`; `packaging/`

**Cause:** The generated package omits `proton-drive.service` and the tray
autostart entry even though normal login/GUI flows assume that lifecycle.

**Required fix/test:** Package all units/resources with correct paths, modes,
and hooks. In clean supported-distribution VMs test install, login, reboot,
daemon/tray/FUSE, upgrade, rollback, and uninstall without deleting user state.

---

### B61 — Rotated single-use credentials can be lost (HIGH-18)

**Status:** Fixed, not verified live
**Found:** 2026-07-22, 1.0 authentication audit
**Where:** `crates/pdfs-core/src/auth.rs`, refresh callback

**Cause:** Failure to serialize or persist rotated credentials is only logged
(and some setup failures are silent). The daemon continues in memory while the
keyring retains an invalid single-use refresh token, so restart loses login.

**Required fix/test:** Expose unhealthy persistence, retry with bounded backoff,
notify the user, and define a safe re-login/shutdown path. Test locked/full/
unavailable keyrings, callback races, repeated rotations, death, and restart.

**Fix (2026-10-09, issue #35).** A rotation the keyring refuses is kept as unsaved and retried
in the background after 1 s, 5 s, 30 s and then every 5 minutes, until it is written or the blob
has moved on (B201). The refusal is an error in the log naming `pdfs login`, and the daemon's stop
writes a rotation still unsaved, logging an error if that fails too. The re-login path is B201's:
an old session never writes into a newer login.

Until it is written, the rotation also waits in the kernel keyring (`kernelkey::UNSAVED_TOKENS`),
so a crash or SIGKILL before a retry lands no longer loses it. The next resume, by the daemon or
`pdfs unlock`, puts it back in when the blob still holds the refresh token it spent, and writes
it. One that belongs to an older login is dropped. The kernel keyring lasts until the user's last
session ends, so a refused write followed by a crash and a logout still loses the rotation.

While a rotation waits, `Response::Status` carries `tokens_unsaved`. The tray says "Sign-in not
saved — unlock your keyring" and needs attention, the app's status says the same, `pdfs status`
prints a `Keyring` line and `pdfs diagnose` warns.

**Test:** `auth::tests::a_rotation_the_keyring_refused_is_written_once_it_takes_it` and
`auth::tests::an_unsaved_rotation_goes_only_into_the_blob_it_was_refused_for`, and the tray's
`tests::a_sign_in_the_keyring_refused_needs_attention`.

---

### B60 — Config writes are non-atomic and parse errors are overwritten (HIGH-17)

**Status:** Fixed in code; fault/concurrent-save verification pending
**Found:** 2026-07-22, 1.0 configuration audit
**Where:** `crates/pdfs-core/src/config.rs`, `load_config` / `save_config`

**Cause:** Save truncates in place without sync. Load treats read/parse failure
as absence and best-effort overwrites with defaults, silently losing mountpoint,
ignore policy, budget, and explicit device adoption.

**Required fix/test:** Atomically publish a restricted, synced temporary file
and sync its directory. Preserve malformed input and report an actionable error.
Test invalid/truncated JSON, permissions, `ENOSPC`, crash points, and concurrent
saves.

---

### B59 — Private state permission enforcement fails open (HIGH-16)

**Status:** Fixed in code with symlink regression; wrong-owner integration verification pending
**Found:** 2026-07-22, 1.0 local-privacy audit
**Where:** `crates/pdfs-core/src/config.rs`, `AppDirs::ensure`

**Cause:** chmod/creation failures are warned about or ignored while decrypted
content, plaintext metadata, and the authenticated socket may remain accessible
to other local users.

**Required fix/test:** Before loading credentials or serving data, verify every
sensitive directory is owned by the effective user, is not a symlink, and is
owner-only. Test wrong owner, symlink substitution, read-only filesystems,
permissive restored directories, and chmod failure. This tightens B6/B35.

---

### B58 — Control socket has unbounded frames and connections (HIGH-15)

**Status:** Fixed in code with frame-limit regressions; connection-flood verification pending
**Found:** 2026-07-22, 1.0 IPC audit
**Where:** `crates/pdfs-fuse/src/control.rs`

**Cause:** The server uses unbounded `read_line`, a new thread per connection,
and no concurrency or idle limit. A local process can exhaust memory, file
descriptors, and threads, blocking filesystem control and safe shutdown.

**Required fix/test:** Bound frames, clients, and idle lifetime. Test slow/no-
newline clients, oversized/truncated JSON, floods, and recovery. B6/B35 cover
socket authority and permissions, not resource bounds.

---

### B57 — Event cursor can advance past unapplied state (HIGH-14)

**Status:** Fixed (unverified)
**Found:** 2026-07-22, 1.0 event-recovery audit
**Where:** `crates/pdfs-fuse/src/background.rs`, `run_event_sync`

**Cause:** Cache invalidation failures are ignored while the batch cursor still
advances. Cursor-persistence failure also leaves the in-memory cursor moving;
first-seed persistence failure can later reseed at a newer head. Applying state
and committing its cursor have no atomic relationship.

**Required fix/test:** Apply idempotently and persist derived DB state plus the
cursor atomically, or advance only through the last durable event. Retry failed
prerequisites. Crash/fault-test every event and cursor boundary, first seed,
duplicate replay, malformed events, and database-full conditions.

**Fix for a write that fails (2026-12-25).** An event drops its folder's listing in the tree at once and in
the database right after. If the second failed, on a full disk say, it was only logged, and the cursor was
stored all the same. After a restart the folder still counted as listed, and no event named it again: a file
made on another device stayed out of sight. The database now remembers that a change to the tree was lost.
Before the cursor is stored, no folder is left marked as listed, so the next start reads them all again. If
that cannot be written either, the cursor stays and the events come again.

**The other cases.** Restart between two events, a lost first cursor, a repeated event and a failed apply have
tests in `pdfs_vfs::changes` and `sim::daemon` (B361, B362). The photo feed stores its changes and its cursor
in one transaction (`photo_feed_failure_keeps_the_cursor_and_a_stale_listing_cannot_restore_deleted_rows`).

**Test:** `a_change_whose_listing_could_not_be_dropped_on_disk_is_seen_after_a_restart` in `sim::daemon`. It
fails in 3 of 3 runs without the fix and passes in 3 of 3 with it.

---

### B56 — Database schema version parsing fails open (HIGH-13)

**Status:** Fixed (unverified)
**Found:** 2026-07-22, 1.0 database audit
**Where:** `crates/pdfs-core/src/db/migrations.rs`, `Db::migrate`

**Cause:** Missing, malformed, or non-numeric version values become zero, while
all future versions are accepted. Corruption can replay migrations, and an
older binary can open a newer incompatible database.

**Required fix/test:** Distinguish a new DB from corrupt metadata; reject
malformed/future versions without mutation and validate required schema. Test
empty, malformed, negative, future, partial/interrupted migration, and upgrade
fixtures from every released schema.

**Fixed so far:** a version newer than the build's is refused (`refuses_a_schema_newer_than_the_running_build`).
A version that is not a number of at least 1, or a database with tables but no version, is refused
too, without changing the database; only a database with no tables yet is new. The version is read
with `optional()`, so a database error is no longer taken for "no version" either. Test:
`refuses_a_malformed_or_missing_schema_version_without_touching_it`, which failed on `main`: a
database holding only `schema_version = 'abc'` opened and was migrated from the first version.

**Released schemas (2026-12-25).** No migration a release has shipped was changed later, compared over every
release tag up to 4.4. So a database of any release has the tables that the migrations up to its version
make. `a_released_migration_is_never_changed` keeps it that way. Upgrades are tested from a database 2.8.2
wrote and from V16, V17, V35 and V40 fixtures.

**The tables (2026-12-26).** A database that lacks a table or column its version has is refused as it opens,
and the error names what is missing (`check_tables`). Before, it opened, and failed at the first query of what
was missing, with the mount up. The check runs after the migrations and before they are committed, so a refused
database is left as it was. More tables or columns than the version has are no reason to refuse. The tables are
listed in `crates/pdfs-store/src/db/tables.txt`, which `the_listed_tables_are_what_the_migrations_make` holds to
the migrations.

Tests: `refuses_a_database_without_a_table_or_column_its_version_has`, which failed on `main`, and
`a_database_of_every_version_upgrades_to_what_a_new_one_is`, which upgrades an empty database of each version.

---

### B55 — Incomplete local scans are interpreted as deletions (CRIT-11)

**Status:** Fixed, with injected iterator/stat failure tests (2026-08-17).
**Found:** 2026-07-22, 1.0 mirror-sync audit
**Where:** `crates/pdfs-fuse/src/sync.rs`, local scan/reconciliation

**Cause:** Directory-entry and metadata errors omit paths instead of marking the
snapshot incomplete. Reconciliation can treat omissions as intentional local
deletions and propagate them remotely.

**Required fix/test:** Carry completeness/errors into planning; an incomplete
subtree must make the pass non-destructive and retain its prior baseline. Test
`readdir`, `stat`, permission, transient-I/O, and disappearing-entry failures.
B42 covers the inverse local-delete failure.

**Verification (2026-08-17).** The scan body was lifted out of `Core::walk_local` into a free
`walk_local_tree`, so it can be driven against a real tree with a real unreadable directory in it
and no `Core` at all. Every failure in it is fatal to the pass by construction — a `read_dir` that
fails, an entry that cannot be stat-ed, a name that is not UTF-8 — because a skipped path is a
path reconciliation reads as a deletion and propagates to Drive.

Tests: `an_unreadable_subdirectory_fails_the_scan_instead_of_shrinking_it` (chmod `000` on a
subdirectory holding a file, asserting the error names the subtree),
`an_unreadable_root_fails_the_scan`, `an_absent_root_fails_the_scan` (the unmounted-device case),
`a_non_utf8_name_fails_the_scan`, and `a_readable_tree_scans_completely` as the complement — the
strictness must not cost a working pass, so a healthy tree still reports every entry and still
skips symlinks by design.

B196 later relaxed this: a path the user may not read, an entry that vanishes mid-scan and a name
that is not UTF-8 are left out of the pass instead of failing it, and the pass drops everything
under them from classification, so the B55 guarantee holds without the wedge.

Not covered: transient I/O errors, and an entry that disappears between `read_dir` and `stat`.
Both are races that would need a filesystem shim to force; the code path they take is the same
`symlink_metadata` failure the permission test drives.

---

### B54 — Total-wipe guard does not protect a one-entry baseline (CRIT-10)

**Status:** Fixed, with one-entry, absent-root, unreadable-root and replaced-mountpoint
regressions (2026-08-17). The live mode matrix is still the only thing unexercised.
**Found:** 2026-07-22, 1.0 mirror-sync audit
**Where:** `crates/pdfs-fuse/src/sync/planner.rs`

**Cause:** The safeguard activates only when the baseline has at least two
paths. A one-file local folder that is missing, unreadable, or wrongly mounted
can therefore trash its sole remote file.

**Required fix/test:** Protect every non-empty baseline and require an
independently complete scan plus an explicit deliberate-delete signal for a
total wipe. Test absent roots, replaced mountpoints, permissions, and one-file
folders in every mode combination.

**Verification (2026-08-17).** The guard reads `!baseline.is_empty()`, so every non-empty baseline
is protected; `guard_local_wipe_blocks_only_a_total_disappearance` already carried the one-entry
case. The "independently complete scan" half is B55's fix — an absent, unreadable or partially
readable root now fails the pass before the guard is reached, which those tests cover.

What was missing is the case where nothing fails: a root that is readable but is no longer the
tree it was, an empty directory left where a mount used to be.
`a_replaced_mountpoint_trips_the_guard_at_every_baseline_size` walks a real empty root, confirms
the scan honestly reports nothing, and asserts the guard fires for baselines of one, two and three
paths — then that it steps aside the moment the tree is back, so a remounted folder resumes
instead of staying wedged.

**Deliberate divergence from the required fix:** there is no explicit deliberate-delete signal.
The guard refuses a total wipe outright rather than offering a way to confirm one. That is
stricter than asked for, and it means a user who really did delete everything must remove and
re-add the sync folder. Worth revisiting if anyone hits it; not worth building a confirmation path
nobody has asked for yet.

Not covered: the live mode matrix (`scripts/fuse-acceptance.sh --managed-live`).

---

### B53 — Superseding a pending operation is not transactional (CRIT-09)

**Status:** Fixed, with rollback, restart and full-database verification (2026-08-17).
**Found:** 2026-07-22, 1.0 SQLite durability audit
**Where:** `crates/pdfs-core/src/db/ops.rs`, `Db::enqueue_op`

**Cause:** The old durable row is deleted before its replacement is inserted,
outside a transaction. A crash, constraint error, full disk, or I/O failure can
erase acknowledged upload work and orphan its blob.

**Required fix/test:** Select and replace in one transaction; retain the old
blob until commit and make cleanup recoverable. Inject insert/commit failures
and prove that old or new operation—never neither—remains queued. B27 concerns
a retained failing row; this issue erases the row.

**Verification (2026-08-17).** The existing `failed_superseding_insert_keeps_the_old_pending_op`
proves the row rolls back. Two tests were added for the parts that make the rollback usable.
`a_rolled_back_supersede_keeps_its_blob_and_survives_reopen` asserts the failed call does *not*
report the old blob as superseded — that value is the caller's instruction to delete those bytes,
and the row that owns them is still queued — and that the rollback is still there after closing
and reopening a file-backed database, so it is not an artefact of the connection that failed.
`a_full_database_rolls_the_supersede_back_rather_than_erasing_it` caps `max_page_count` at the
current size, which is the same `SQLITE_FULL` an out-of-space filesystem produces, and asserts the
acknowledged upload is still queued and still owns its bytes.

---

### B52 — Staged-write publication is not crash-safe (CRIT-08)

**Status:** Fixed, with cross-filesystem verification against a real device boundary
(2026-08-17). True power-loss testing is still not covered.
**Found:** 2026-07-22, 1.0 crash-consistency audit
**Where:** `crates/pdfs-core/src/cache.rs`, staged-write publication

**Cause:** Rename/copy and direct sidecar writes lack a complete sync protocol.
The cross-filesystem fallback can remove its source after an unsynced copy,
leaving no complete data/metadata pair after a crash.

**Required fix/test:** Publish synced temporary data and metadata via atomic
renames and directory syncs; delete the source only after verification. Inject
failure after every write, sync, rename, DB enqueue, and deletion. Related: B50
and B51.

**Verification (2026-08-17).** `stage_write` gained a `stage_write_at` seam — the public entry
point picks a timestamped destination, which is right for production and impossible to arrange a
failure at, the same reason `preserve_write_at` exists.
`staging_across_a_device_boundary_removes_the_source_last` drives the copy path across a real
device boundary and asserts the destination and sidecar are both on disk before the source goes.
`a_failed_staging_sidecar_keeps_the_cross_device_source` blocks the sidecar's temporary name and
asserts the source survives — a staged blob nothing describes is not a substitute for the bytes.
`an_unaccompanied_staged_blob_survives_a_restart` asserts startup leaves an undescribed staging
blob (and a leftover `.json.tmp`) alone rather than tidying user data away.

Not covered: real power loss, and injected failure at *every* one of the listed points — the
sidecar and source-removal boundaries are covered, the intermediate `fsync` calls are not.

---

### B51 — Scratch sidecar does not establish a durable recovery record (CRIT-07)

**Status:** Fixed, with crash-boundary and corrupt-sidecar verification (2026-08-17). True
power-loss testing (a machine actually losing power mid-write) is still not covered.
**Found:** 2026-07-22, 1.0 crash-consistency audit
**Where:** `crates/pdfs-core/src/cache.rs`, scratch durability markers

**Cause:** A temporary sidecar is renamed without syncing the sidecar first or
the directory afterward. Power loss after successful user `fsync` can preserve
bytes but lose authored-range metadata; recovery may discard the write or treat
a sparse partial write as complete and replace untouched ranges with zeros.

**Required fix/test:** Sync data, write and sync temporary metadata, rename it,
then sync the directory before acknowledging durability. Crash-test every
boundary and corrupt/partial sidecars. B20 and B23 do not cover this invariant.

**Verification (2026-08-17).** `a_half_written_scratch_sidecar_is_never_read_as_a_record` puts on
disk exactly what a crash inside `mark_scratch_durable` leaves — a `.json.tmp` and no published
sidecar — and asserts the next open recovers nothing from it, so an unpublished temporary can
never be replayed as a write. `a_corrupt_scratch_sidecar_still_rescues_its_bytes` truncates a
published sidecar to a JSON prefix and asserts the blob is still moved to `recovery/`
unaccompanied: metadata loss must not take the user's bytes with it.
`remarking_a_scratch_file_replaces_its_record_atomically` covers the repeated-`fsync` case — each
call leaves one complete parseable record and no debris.

Not covered: real power loss. Nothing short of a crashing VM tests that, and the entry should not
be closed as if it did.

---

### B50 — Failed orphan staging deletes the sole scratch copy (CRIT-06)

**Status:** Fixed, with injected filesystem-failure verification (2026-08-17).
**Found:** 2026-07-22, 1.0 data-safety audit
**Where:** `crates/pdfs-fuse/src/lib.rs`, `Core::stage_orphaned_write`

**Cause:** If preserving an orphaned scratch write into staging fails, the
failure path removes the original even though no other durable copy exists.

**Required fix/test:** Never unlink the source until a durable replacement and
metadata are committed. Inject `ENOSPC`, `EIO`, `EROFS`, permission, and
cross-device failures and assert a byte-identical copy remains discoverable.
Related: B23, B27, and B28.

**Verification (2026-08-17).** Four new tests in `pdfs-core/src/cache.rs`.
`orphan_preservation_keeps_the_scratch_copy_when_staging_is_unwritable` makes staging mode `0500`
so both the rename and the copy fallback fail, and asserts the scratch file survives
byte-identical, is the path the error names, and carries its recovery marker.
`a_retained_orphan_write_is_discoverable_after_a_restart` reopens the cache after that failure and
asserts `recovered_writes` finds the bytes *with their metadata* — present is not the same as
discoverable, and discoverable is what the entry asked for.
`orphan_preservation_across_a_device_boundary_publishes_before_removing` and
`a_failed_cross_device_preservation_keeps_the_marked_source` drive the copy fallback across a real
device boundary (`/dev/shm` vs `/tmp`), asserting the ordering — destination and sidecar published
and synced first, source removed last — and that a publication which does not finish leaves the
marked source in place. The cross-device pair skips with a printed note on a machine that has only
one filesystem, rather than passing silently.

Not covered: a genuine `ENOSPC`/`EIO` from the block layer; `EROFS` is approximated by the
unwritable-directory case rather than a read-only mount.

---

### B49 — Failed conflict preservation still overwrites the local file (CRIT-05)

**Status:** Fixed, with the injected-failure suite the entry asked for (2026-08-17). Only the
end-to-end live conflict remains unexercised.
**Found:** 2026-07-22, 1.0 data-safety audit
**Where:** `crates/pdfs-fuse/src/sync.rs`, download/conflict handling

**Cause:** If renaming a concurrently changed local file to a conflict copy
fails, sync only logs the error and continues publishing the remote download
over the local version. Second-resolution conflict names can also collide.

**Required fix/test:** Abort download publication unless preservation succeeds;
use collision-resistant names. Test existing names, permissions, `ENOSPC`,
`EIO`, and cross-filesystem behavior. This is B39's failure path; B25 remains
the separate weak-baseline problem.

**Verification (2026-08-17).** `preserve_conflict_copy` was already correct — it copies to a
`create_new` destination, syncs data and directory, and removes the source last, so every failure
returns `Err` and `apply_one` never reaches the download. What was missing was proof, so:
`conflict_preservation_failures_all_keep_the_local_file` drives an unwritable directory
(`EACCES`), a source that vanished between planning and preservation (`ENOENT`), and a destination
name already taken by a directory — and asserts the local file is still there, byte-identical,
after each. `a_conflict_copy_is_byte_and_mtime_identical` covers the other half: the copy carries
the bytes, mtime and mode, so the next pass uploads the user's version rather than something that
looks freshly written. The existing collision test covers the suffix search.

Not covered: a genuine `ENOSPC` or `EIO` from the storage layer, and the end-to-end live conflict.

---

### B48 — Successful unlink can reappear from a stale remote listing

**Status:** Fixed (verified 2026-12-27: "regression B48" passed in My files and in an on-demand folder on
the account run).
**Found:** 2026-07-22, managed acceptance cleanup after all on-demand I/O passed
**Where:** `crates/pdfs-fuse/src/lib.rs`, child enumeration and trash paths

**Repro:** Unlink every child of a directory and immediately remove the
directory. `unlink` returned success, but a parent invalidation followed by an
eventually consistent remote enumeration returned the just-trashed child again.
`rmdir` then returned `ENOTEMPTY`; repeated recursive removal could reproduce it
for the entire acceptance timeout.

**Cause:** Three stale-data paths combined. A queued cross-directory rename
updated `State` but did not invalidate the kernel's cached empty destination
listing, so recursive walkers never saw or unlinked the moved child. Removing a node recorded no
authoritative local tombstone, so an eventually consistent Drive listing could
intern it again. Separately, `State::has_children` treated a resident empty
listing as inconclusive and fell back to obsolete SQLite child rows. Thus
`readdir` could report empty while `rmdir` returned `ENOTEMPTY` forever.

**Fix:** Every successful online or queued trash records its uid in a
session-shared hidden set. Both persisted and remote child enumeration filter
that set. Secondary on-demand mounts share it, and an explicit restore removes
the uid so restored content can appear normally. `has_children` now treats any
resident listing—including an empty one—as authoritative and consults SQLite
only when the listing is absent. After replying successfully to a queued rename,
the FUSE handler invalidates both exact dentries and both directory inodes; the
ordering matters because an invalidation sent before the rename reply is
overwritten by the kernel's response processing. Uids are immutable and never
reused, making a session-long tombstone safe.

**Test:** the acceptance case "regression B48" lists a folder of 12 files, moves one more in,
unlinks them all, and on a mount asks Drive for the listing with `pdfs refresh`. The listing has to
be empty, and `rmdir` has to succeed at once.

---

### B47 — FUSE accepts path components longer than NAME_MAX

**Status:** Fixed and managed-live verified (2026-07-22)
**Found:** 2026-07-22, managed FUSE acceptance suite
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, name-taking callbacks

**Repro:** `open(<mount>/<256 ASCII bytes>, O_CREAT)` succeeded. A conventional
Linux filesystem must reject a pathname component longer than 255 bytes with
`ENAMETOOLONG`.

**Cause:** Every callback converted `OsStr` with `to_string_lossy` and passed it
straight to Drive. This imposed neither Linux's component limit nor Drive's
UTF-8 requirement, and could silently change non-UTF-8 names.

**Fix:** Route lookup, create, mkdir, unlink, rmdir, and both rename components
through one validator. It enforces the 255-byte limit, rejects reserved/empty
components, rejects invalid UTF-8 with `EILSEQ`, and preserves valid Unicode.
The managed live suite is the verification gate.

---

### B46 — Combined cross-directory move and rename can fail out of date

**Status:** Fixed and live-verified (2026-07-22)
**Found by:** `scripts/fuse-acceptance.sh`
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `ProtonFs::rename`

**Repro:** `mv source victim`, replacing an existing file, followed immediately
by `mv victim dir/moved`. Proton accepted the move half of the second operation,
then rejected its rename half with `InvalidRequirements` (HTTP 422, "out of
date"), surfaced as `EIO`.

**Cause:** Moving changes the node's encrypted-name requirements. The following
link-details read can briefly observe the pre-move state, so the new name is
signed against stale requirements.

**Fix history:** A bounded retry of `InvalidRequirements` reduced the window but
did not close it; the managed matrix reproduced the same failure after all four
retries. Combined cross-directory move+rename now enters the durable rename
queue as a desired end state. Its drain re-fetches the node on every attempt,
skips either half that already landed, renames before moving, and resolves name
collisions without losing the source. Simple rename-only and move-only calls
remain synchronous. The managed live suite subsequently passed the replacement
and combined move/rename cases.

**Follow-up (2026-09-15, unverified):** With SDK 0.6.3 the drain sends the
move and the rename as one `move-multiple` request carrying the target name,
instead of renaming in the source folder and then moving. That removes the
second call the stale requirements could hit, and the SDK retries a remaining
`InvalidRequirements` once with the server's current name hash. A destination
name collision now moves under a conflict name in one step. Same-folder renames
are unchanged. The synchronous FUSE `rename` path (`serve_rename`) still renames
then moves with its bounded retry and has not been converted. Needs a managed
live run of the combined move/rename cases.

---

### B45 — Truncate after a queued rewrite corrupts or returns EIO

**Status:** Fixed and live-verified (2026-07-22)
**Found by:** `scripts/fuse-acceptance.sh`
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, write-open scratch setup;
`crates/pdfs-fuse/src/lib.rs`, `Core::queue_truncate`

**Repro:** Write a file, immediately replace its contents, then run
`truncate -s 4 file` before the queued replacement drains. Reading it returned
four NUL bytes instead of the first four replacement bytes.

The expanded managed suite found the path-based variant: create and close a
10-byte file, then immediately call `truncate(path, 4)`. The close's complete
revision was still inside the two-second drain debounce. `queue_truncate`
described the shrink as an incomplete edit over the remote base, noticed the
pending edit, preserved an orphan staging file, and returned `EIO`.

**Cause:** A new write handle always treated the server revision as its base.
When a newer complete revision was still queued locally, the handle's scratch
file began sparse and zero-filled. Shrinking it preserved those scratch zeros,
not the prefix of the locally authoritative queued revision.

**Fix:** A write opened over a complete queued revision seeds its scratch file
from that staged blob and marks the copied range authored. Stacking a write over
an incomplete queued revision is refused rather than guessed. Path-based
truncate now composes the same way: it copies a complete pending blob, applies
the new length, marks the result complete, and inherits the last real remote
baseline. Live acceptance verified shrink, zero-filled growth, and sparse I/O.

---

### B44 — FUSE background workers have no coordinated shutdown (MED-10)

**Status:** Fixed and **live-verified 2026-08-16** on 1.8.1

**Live verification (2026-08-16).** `systemctl --user restart proton-drive.service` on a daemon
with six live mounts, a busy drain and 18.4 GiB staged: stop to `Stopped` took 110 ms, the journal
shows the six unmounts followed by `sync engine stopping` and `daemon stopping`, and systemd never
reached its SIGKILL timeout. The old PID was gone immediately, and the fresh daemon settled at 42
threads — the same count the outgoing one had, so no loop was left behind or spawned twice. A
second restart mid-session behaved identically.

**Found:** 2026-07-22, daemon lifecycle audit
**Where:** `crates/pdfs-fuse/src/mount.rs`, mount lifecycle; drain/index/sync loops

**Cause:** Long-lived threads and tasks retain `Core` clones but share no
cancellation token or owned join set. Unmount removes the session/socket without
stopping and joining every worker, so in-process remounts can leak workers and
continue DB/client activity after teardown.

**Required fix/test:** Add shared cancellation, interruptible waits, owned join
handles, and ordered shutdown. Repeated mount/unmount tests should return thread
counts to baseline and observe no post-unmount DB work.

**Fix (2026-08-16).** All four, in `crates/pdfs-fuse/src/shutdown.rs` plus the loops:

1. **Shared cancellation.** `Shutdown` — a flag and a condvar, set once and never cleared — lives
   on `Core`, so every clone a worker was given carries it.
2. **Interruptible waits.** Every loop that called `thread::sleep` in a `loop {}` with no exit now
   calls `Shutdown::sleep`, which returns `false` the moment teardown starts: the conflict sweep
   (warmup *and* interval), the online probe, the local indexer, and both sync poll threads. The
   drain workers check between ops — never inside one, so an op is always either retired or
   released — and the sync engine gained a `SyncMsg::Stop` that ends its loop and abandons any
   burst it was settling.
3. **Owned join handles.** `run_mount` collects every long-lived thread it starts into one
   `workers` vec.
4. **Ordered shutdown.** `stop_workers` sets the flag, wakes the two waits that need waking — the
   drain's own condvar via `wake_drain`, and the control listener, which blocks inside `accept`
   and is woken by a connection from us before the socket is unlinked — then joins them all. It
   runs after the mounts are down, because nothing a worker can still do is harmful at that point,
   and it also runs on the startup-failure path, which abandons the mount just as completely.

A join that takes a while is expected and correct: a drain worker part-way through an upload
finishes it rather than abandoning the user's bytes mid-flight.

Covered by `shutdown::tests` (a stop cuts an hour-long wait short; an already-stopped signal does
not wait at all). Unverified for the property that motivated the entry — repeated in-process
mount/unmount returning thread counts to baseline — which wants the acceptance suite.

---

### B43 — FUSE directory cookies are not stable (MED-09)

**Status:** Fixed and **live-verified 2026-08-16** on 1.8.1

**Live verification (2026-08-16).** A probe opened
`ProtonDrive/pdfs-live-20260816` (12 files) and called `getdents64` with a 160-byte buffer, so the
kernel had to page through the listing; between every page it created a new file in the directory
and unlinked an older one. Three pages, 14 entries returned (12 + `.` + `..`), zero duplicates,
zero pre-existing entries missed — and none of the files created mid-enumeration appeared, which
is the frozen snapshot behaving as specified. The same probe against the pre-fix index-cookie
readdir is what this entry was written about.

**Found:** 2026-07-22, FUSE/POSIX audit
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `ProtonFs::serve_readdir`

**Cause:** `readdir` rebuilds a live vector for every call and uses its array
index as the continuation cookie. A namespace mutation between pages can shift
indexes and cause entries to be skipped or repeated.

**Required fix/test:** Implement `opendir`/`releasedir` snapshots keyed by the
directory handle, or assign stable per-entry cookies. Test with deliberately
small reply pages and mutation between calls.

**Fix (2026-08-16).** The first option. `opendir` is now implemented: it enumerates the folder if
it is cold, freezes the listing, and publishes it under a fresh `fh` in `State::dir_snapshots`;
`readdir` serves from that snapshot; `releasedir` drops it. The kernel pairs each `opendir` with
exactly one `releasedir`, so the snapshot lives exactly as long as the enumeration it belongs to,
and a create or a trash landing between two pages can no longer shift the indexes the continuation
cookie is expressed in.

The `fh` comes from the same `State::next_fh` counter write handles use, so a directory handle can
never collide with a file handle. Serving from the snapshot is a pure in-memory walk with no
chance of a remote call, so `readdir` no longer needs a worker at all; the live path
(`serve_readdir`) stays as a fallback for a handle that has no snapshot, and both build their
listing through the same `build_listing` so they cannot disagree.

Enumeration cost is unchanged — it moved from the first `readdir` to `opendir`, one call earlier —
and a folder that cannot be enumerated now fails at `opendir`, where the caller can still act on
the errno.

**To verify:** the acceptance suite with deliberately small reply pages, creating and trashing
entries between `getdents` calls, asserting no entry is skipped or repeated.

---

### B42 — Local delete failure is recorded as sync success (HIGH-12)

**Status:** Fixed (unverified) 2026-08-16.
**Found:** 2026-07-22, sync error-path audit
**Where:** `crates/pdfs-fuse/src/sync.rs`, local file/directory deletion branches

**Cause:** Some local removal errors are ignored while the baseline is removed
and success is logged. The surviving path becomes a new untracked item on the
next pass and can resurrect content that was deleted remotely.

**Required fix/test:** Treat `ENOENT` as success; for every other removal error,
retain the baseline and increment `Outcome.errors`.

**Fix (2026-08-16).** The error half was already in place by the time this was revisited: both
`FilePlan::DeleteLocal` and the deferred folder removals log the failure, increment
`outcome.errors` and `continue` without touching `sync_entry_remove`, so the baseline survives
and the survivor is not mistaken for a new local file next pass.

The `ENOENT` half was not, and it failed the opposite way: a path that was *already* gone was
counted as an error and kept its baseline, so the same removal was retried and re-reported on
every pass forever. Both call sites now go through `removed_locally`, which reads `NotFound` as
the state the engine was asking for. Covered by
`sync::tests::an_already_absent_path_counts_as_removed`. Unverified because no live sync pass has
been driven over an externally-deleted file yet.

**Live verification attempted 2026-08-16, blocked.** Driving this needs the *remote* side of a
mirror folder to lose a file, and a mirror folder's remote lives in the device share, which no
mountpoint exposes — `pdfs rm` only accepts paths under a mountpoint, and the obvious workaround
(switch the folder to on-demand, trash the file through its own mount, switch back) runs into
**B86**: the on-demand mount serves a listing that predates the mirror engine's uploads, so the
file to be trashed is not visible to `rm` at all. Verifying B42 live therefore needs either a
second client on the account or B86 fixed first. The ENOENT branch remains covered only by its
unit test.

---

### B41 — Sync folder removal races active reconciliation (HIGH-11)

**Status:** Fixed (verified by inspection) 2026-08-16 — already correct in the code by the time
this was revisited
**Found:** 2026-07-22, sync lifecycle audit
**Where:** `crates/pdfs-fuse/src/devices.rs`, `remove_sync_folder`

**Cause:** Folder removal does not acquire the per-folder `sync_lock` used by a
reconcile pass. It can unmount, delete configuration/baselines, or trash the
remote root while in-flight tasks continue uploading, downloading, and writing
baseline state.

**Required fix/test:** Serialize removal with reconciliation, cancel/disable the
folder, await active work, then unmount and remove durable state.

**Audit (2026-08-16).** `Core::remove_sync_folder` opens by taking `self.sync_lock(id)` and holds
it across the whole removal, and `reconcile_pass` takes the same lock for the whole pass — so a
removal requested mid-pass blocks until that pass finishes, which is the serialization this asked
for. The ordering inside the lock is also the one specified: unmount the on-demand session first
(before trashing the remote tree it serves, which would otherwise leave it answering for deleted
nodes), then drop the row.

The one step outside the lock is the remote trash, and that is safe by construction rather than by
accident: the row is already gone, and `reconcile_pass` re-reads `sync_folder_get` **under the
lock** and returns when it finds nothing, so no pass can start against a folder being removed. The
mode re-check on that same re-read is what makes this hold for a switch racing a removal too.

No code change. Recorded as verified-by-inspection: a live removal during an active pass has not
been driven.

---

### B40 — Sync upload can stream torn live content (HIGH-10)

**Status:** Fixed and **live-verified 2026-08-16** on 1.8.1

**Live verification (2026-08-16).** A 128 MiB `b40.bin` was dropped into folder 6 and a pass
forced; six seconds into the upload, sixteen bytes were overwritten at offset 100,000,000. The
pass logged

```
WARN pdfs_fuse::sync: sync: file changed while uploading; the remote revision may be torn and
  will be replaced on the next pass rel="b40.bin"
  streamed=LocalSig { mtime: 1786916599, mtime_ns: Some(1786916599336211782), size: 134217728 }
  now=Some(LocalSig { mtime: 1786916605, mtime_ns: Some(1786916605686365985), size: 134217728 })
```

and — this is the part that matters — recorded the baseline against the *streamed* signature
(`…599`), not the file on disk. The very next pass therefore read the file as locally changed and
uploaded `b40.bin new version`. Round-tripping the folder through on-demand and back later
downloaded the remote copy at md5 `cfb45003003fb2ad50c2c365f8313849` — the post-mutation local
content, exactly. The torn revision healed itself without anyone asking.

**Found:** 2026-07-22, sync concurrency audit
**Where:** `crates/pdfs-fuse/src/sync.rs`, upload apply and baseline update

**Cause:** Planning stats a path, but upload later opens and streams the live
file. A concurrent writer can change or truncate it during transfer, producing a
torn remote revision. Baseline settlement may then stat still newer local bytes
and falsely declare them synchronized.

**Required fix/test:** Upload an immutable staged snapshot, or validate an open
descriptor before and after streaming and refuse baseline settlement on change.

**Fix (2026-08-16).** The second option, and the correction is structural rather than a check.
`record_file_baseline` no longer stats the path when it is done; it is *given* the identity the
transferred content corresponds to, and both upload paths pass the `LocalSig` taken from the
descriptor they streamed. So a file that changed mid-stream records a baseline describing the
bytes that went up, not the bytes on disk now — which makes the very next pass classify the path
as locally changed and upload a whole, clean revision over the torn one. The old behaviour stated
the opposite: it declared the torn revision synchronized and left it as the file's content on
Drive.

`warn_if_torn` compares before and after purely so the journal explains the extra revision; the
correction does not depend on it. Downloads are unaffected — there the file on disk *is* the
transferred content, published by a rename and stamped, so its stat is the identity.

Note the pre-existing mitigation this backs up: the `/proc/*/fd` scan already defers any file held
open for writing (`FilePlan::Deferred`), so this covers the residual — a writer that opens, writes
and closes entirely inside one upload.

**To verify:** upload a large file from a mirror folder while appending to it, then check that the
following pass uploads a new revision and the final remote content matches the local file.

---

### B39 — Sync download can overwrite a concurrent local edit (HIGH-09)

**Status:** Fixed and **live-verified 2026-08-16** on 1.8.1

**Live verification (2026-08-16).** Folder 6 was switched to on-demand (evicting its local
copies) and then back to mirror, which queues a download of the 128 MiB `b40.bin`. Three seconds
into that download, `RACING-LOCAL-EDIT-B39` was written to the destination path. The pass logged

```
WARN pdfs_fuse::sync: sync: local file changed while downloading; keeping it as a conflict copy
  path=/home/narl/pdfs-live-mirror/b40.bin expected=None
  actual=Some(LocalSig { mtime: 1786916720, mtime_ns: Some(1786916720414151922), size: 21 })
```

and finished with the remote copy at `b40.bin` and the racing 21 bytes intact at
`b40 (sync-conflict 1786916794).bin` — which the following pass then uploaded as a file of its
own. Before the fix the rename would have destroyed those bytes with no trace.

**Found:** 2026-07-22, sync concurrency audit
**Where:** `crates/pdfs-fuse/src/sync.rs`, download classification and apply path

**Cause:** Reconciliation classifies a local file from an earlier scan, downloads
to a temporary file, then renames over the destination without revalidating that
the local inode/content stayed unchanged. A writer racing the download can have
its completed edit silently replaced.

**Required fix/test:** Capture a local identity/signature during planning and
revalidate immediately before rename. Preserve a conflict copy on mismatch. A
deterministic test should pause the download, edit the target, resume it, and
verify that neither version is lost.

**Fix (2026-08-16).** `Pending::Download` now carries `local: Option<LocalSig>` — what the
planning walk actually saw at that path, or `None` for nothing there — and `download_file` calls
`keep_racing_local_edit` in the last moment before the rename that publishes the download. A
destination that no longer matches the plan is moved aside by `preserve_conflict_copy` first, so
the racing bytes survive and re-upload as a new file on the next pass: the same resolution a
both-sides-changed conflict already gets. A path that is *empty* when something was expected is
not a conflict — the download is about to recreate it and there is nothing to preserve.

`Pending::Conflict` passes `None` deliberately: it has just moved the local copy aside itself, so
the state its download expects to find is "nothing", and anything that appears while it runs is a
new racing write that gets its own copy.

Covered by `sync::tests::a_download_keeps_a_local_edit_it_did_not_plan_for` (unchanged destination
overwritten silently; changed destination preserved). Unverified against a real timing race —
the deterministic pause-mid-download test the entry asks for is not in place; the unit test drives
the guard directly instead.

---

### B38 — Sync task panic could authorize destructive mode switch (HIGH-08)

**Status:** Fixed in code (2026-07-22)
**Found:** 2026-07-22, sync concurrency audit
**Where:** `crates/pdfs-fuse/src/sync.rs`, `Core::flush_batch`

**Cause:** A `JoinSet` task panic was logged but not added to `Outcome.errors`.
The pass could therefore be recorded as idle/successful even though an upload or
download never ran, allowing a pending on-demand switch to evict local data.

**Fix:** Count every join failure as a reconciliation error, which prevents the
pass from being treated as successfully settled.

---

### B37 — Failed remote trash removed the local dentry (CRIT-04)

**Status:** Fixed in code (unverified on a live mount, 2026-07-22)
**Found:** 2026-07-22, deep FUSE/POSIX audit
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `ProtonFs::trash_child`

**Cause:** `trash_child` called `forget_or_unlink` before the online
`trash_nodes` request. If Drive rejected or failed the request, FUSE returned
`EIO` but the path had already disappeared from local state.

**Fix:** Queue or complete the remote mutation first and remove the local dentry
only after that step succeeds. Offline deletion still becomes immediately
visible, but only after its durable queue row exists.

---

### B36 — Unicode normalization discrepancy (NFC vs NFD) (LOW-01)

**Status:** Open (verified 2026-08-16, deliberately not fixed)  
**Found:** 2026-07-21, multi-agent sync audit (`audit_bugs.md` LOW-01)  
**Where:** `crates/pdfs-fuse/src/lib.rs`, `crates/pdfs-fuse/src/sync.rs`

**Cause:** macOS/HFS+ NFD UTF-8 path inputs differ from Linux NFC UTF-8 paths, causing duplicate folder creation or lookup misses for accented filenames.

**Verified (2026-08-16), not fixed.** The claim is accurate: names are compared as bytes
throughout — the mirror engine's rel paths, `by_uid`/`children` interning, and the planner's
classification union — so `café` written by a Proton client on macOS or iOS (NFD) and `café`
written here (NFC) are two different paths, and a mirror folder holding both would sync both.

Not fixed here on purpose. A normalizing comparison changes what "the same file" *means* across
the whole daemon, and it changes it in the unsafe direction: two names that are genuinely distinct
on the remote would start colliding locally, and a collision in the sync engine is a deletion or
an overwrite, not a warning. Doing it properly means a normalization dependency, a decision about
which form is canonical on the wire, and a migration for baselines keyed on the other form — its
own change with its own acceptance case, not a line in a sweep. Left LOW because it needs
cross-platform authorship of the *same* accented name to bite at all.

---

### B35 — IPC Unix socket creation permission race (MED-08)

**Status:** Fixed (verified 2026-07-20 - see B6)  
**Found:** 2026-07-21, multi-agent security audit (`audit_bugs.md` MED-08)  
**Where:** `crates/pdfs-fuse/src/control.rs`, `crates/pdfs-core/src/config.rs`

**Cause:** Binding the domain socket before setting `chmod(0600)` created a race window where local users could connect before permissions were enforced.

**Fix:** Fixed via B6 remediation: `AppDirs::ensure` sets `0700` permissions on config, state, and cache directories, and `config::restrict_socket` applies `0600` immediately after binding control and tray sockets.

---

### B34 — Writable POSIX exposure of read-only shared folders (MED-07)

**Status:** Fixed in code by P2/P3 (2026-07-29); P3 now exposes the shared tree, while credentialed
second-account and live FUSE acceptance remain pending P7
**Found:** 2026-07-21, multi-agent permissions audit (`audit_bugs.md` MED-07)  
**Where:** `crates/pdfs-fuse/src/lib.rs`, `crates/pdfs-fuse/src/sharing.rs`

**Cause:** Shared "Viewer" (read-only) folders are exposed via POSIX with write permissions (`0755`). Local writes succeed initially on the mount but fail perpetually during background online drain with `403 Forbidden` errors.

**Fix:** P2 persists share authority in schema V17 `share_access`, inherits it through resident
entries, exposes read-only POSIX modes, and gates mutations at handler, queue, and drain boundaries.
Downgrades fail closed and are not acknowledged past failed durable state updates.

**Verification:** The local workspace passes formatting, locked checks, clippy with warnings denied,
and all 347 workspace tests, including P3 virtual-tree materialization and access inheritance plus
mutation gating, queued-operation authorization, and downgrade failure paths. Credentialed
second-account and live FUSE acceptance have not been run and remain required in P7.

---

### B33 — Lack of partial transfer resumption & head-of-line queue blocking (MED-06)

**Status:** Fixed (verified 2026-07-22)  
**Found:** 2026-07-21, multi-agent drain engine audit (`audit_bugs.md` MED-06)  
**Where:** `crates/pdfs-fuse/src/drain.rs:L73`

**Cause:** The attempted remediation classified errors by substring and deleted
the pending row after five failures or strings containing 402/403/413. There was
no quarantine table or export path: the staged blob became unreachable and the
in-memory pending view could remain stale. Five transient failures are not proof
that accepted user data is disposable.

**Fix:** Never delete an accepted write on a retry path. Every failure remains a
durable pending operation and receives bounded exponential backoff; the indexed
`next_due_op` query skips it until due, so unrelated work is not blocked.

**Verified:** `cargo clippy -p pdfs-fuse --all-targets -- -D warnings` and the
`pdfs-fuse` unit suite pass. A durable user-visible quarantine feature may be
added later, but it must retain the row and blob.

---

### B32 — Race condition in concurrent handle release and open (MED-05)

**Status:** Fixed and **live-verified 2026-08-16** on 1.8.1  

**Live verification (2026-08-16).** Three 64 MiB random files were written over the same mount
path (`ProtonDrive/pdfs-live-20260816/b32.bin`) back to back, each `cp` closing before the next
began, while the drain was still working. The queue coalesced them into a single op (29 queued =
28 known-stuck + 1). After the drain retired it, `pdfs refresh` dropped the cached listing and a
full re-read from Drive returned `4ad41482f5199a401e425381d7621626` — the md5 of the *third*
write, byte for byte. No open re-used a stale staged base, and the retry warning never had to
fire.  
**Found:** 2026-07-21, multi-agent concurrency audit (`audit_bugs.md` MED-05)  
**Where:** `crates/pdfs-fuse/src/lib.rs:L4042, L4574`

**Cause:** Opening a file for writing while a previous handle release is draining creates overlapping scratch write handles and out-of-order remote revision uploads.

**Fix (2026-08-16).** The concrete hole was in `serve_open`: it sampled the queued revision
(`Core::pending`), then copied that blob into a fresh scratch file, then took the `State` lock to
install the handle. A `release` publishing a newer revision anywhere inside that gap — which spans
a copy the size of the whole file — left the new handle carrying the *older* base, and its own
release then published content that silently discarded the revision closed a moment earlier.

The install is now guarded: the pending blob path (which changes on every publication, so it
identifies the revision) is re-read immediately before the `State` lock, and if it moved, the
scratch file is discarded and the open goes around again — up to `OPEN_BASE_ATTEMPTS` (3), after
which it fails with `EIO` rather than spinning a FUSE worker. Only a handle the open is about to
*create* is checked; if one already exists, that handle is authoritative and the scratch is
discarded regardless.

The re-read is deliberately **not** taken under the `State` lock: no site in the daemon holds
`pending` and `state` at once (the invariant is stated on `stamp_pending_sizes`) and this is not
the place to become the first. What that costs is a residual window of a few instructions instead
of a lock-tight comparison; what it removes is the multi-gigabyte window, which is the one that
actually loses data.

**To verify:** the acceptance suite's concurrency case, with a large file, closing and reopening
it for write from two processes while the drain is loaded.

---

### B31 — Unimplemented special files & attribute modifications (MED-04)

**Status:** Not a bug — by design, verified 2026-08-16  
**Found:** 2026-07-21, multi-agent POSIX audit (`audit_bugs.md` MED-04)  
**Where:** `crates/pdfs-fuse/src/lib.rs`

**Cause:** Symlinks (`symlink`/`readlink`), hardlinks (`link`), FIFOs/sockets (`mknod`), and `chmod`/`chown` attribute modifications return `ENOSYS` or are silently ignored.

**Verdict (2026-08-16).** Each of these is the correct answer, not a gap, and each errno is now a
deliberate choice with a comment saying why:

- `symlink` → **EPERM**. The operation is meaningful; Drive simply cannot represent it. Callers
  treat `EPERM` as a definite "no" instead of retrying against an older interface.
- `link` → **EPERM**. A node has exactly one parent on Drive, so there are no hard links. git
  falls back to `rename()` on `EPERM`, which this filesystem supports.
- `mknod` → **ENOSYS**. Devices, FIFOs and sockets have no representation at all. Regular files
  arrive through `create`, never here.
- `chmod`/`chown` → accepted and ignored, so tools that chmod after writing succeed rather than
  failing on a filesystem with no per-file mode to set.
- `utimes` → was ignored too. Since 2026-12-26 a modification time goes with the upload it was set
  before, as Drive keeps one for each revision. One set on a file with nothing to upload is still
  accepted and ignored.

Implementing any of them would mean inventing a local-only representation that no other Proton
client can read — a worse outcome than a clean refusal. The errno contract is asserted by the
acceptance suite's clean-refusal case so it cannot drift, and **B73** removed the per-probe WARN
that made these look like incidents in the journal.

---

### B30 — SQLite write lock & mutex contention under heavy drain (MED-03)

**Status:** Fixed (unverified under load) 2026-08-16 — closed by the work filed under the
performance audit rather than by a change made for this entry.  
**Found:** 2026-07-21, multi-agent database audit (`audit_bugs.md` MED-03)  
**Where:** `crates/pdfs-core/src/db/ops.rs`, `crates/pdfs-core/src/db/mod.rs`

**Cause:** Long-running upload drain transactions hold SQLite write locks while worker threads wait for `state.lock()`, causing periodic FUSE response latency spikes during heavy sync operations.

**Audit (2026-08-16).** Each of the three mechanisms behind that sentence is gone:

1. **No transaction spans a network call.** Every `Db` method opens its transaction, commits and
   returns; nothing holds one open across calls (the invariant is stated on `Db::read`). A drain
   op's upload happens between database calls, not inside one.
2. **Reads no longer queue behind the writer.** The read-only connection pool (`Db::read`) gives
   `SELECT`-only methods their own connections, so a FUSE metadata call does not wait on whatever
   is committing. Asserted by `db::tests::a_read_does_not_wait_for_the_write_connection`, which
   holds the write connection for the whole measurement.
3. **The queue is no longer read whole to pick one op.** `Db::claim_next_due_op` selects and
   claims a single row in the database, which is what made a long queue quadratic to drain while
   holding the shared connection.

The `state.lock()` half is covered from the other side: **B75** moved network work off fuser's
dispatch thread, and **B22**'s audit found no `block_on` under a `State` guard.

Unverified because "periodic latency spikes" is a load property, not a code property: it is
closed by construction and wants the concurrency acceptance case under a loaded drain to confirm
it in the field.

---

### B29 — Missing FUSE `forget` method / memory leak (MED-02)

**Status:** Fixed (verified 2026-07-22)  
**Found:** 2026-07-21, multi-agent FUSE state audit (`audit_bugs.md` MED-02)  
**Where:** `crates/pdfs-fuse/src/lib.rs:L3983`, `crates/pdfs-fuse/src/state.rs`

**Cause:** Kernel `forget` messages sent by FUSE were ignored, causing `state.entries` and `state.by_uid` maps to grow monotonically in RAM over long daemon uptimes.

**Fix:** Added `lookup_count` to `Entry` and implemented `forget_lookup(ino, nlookup)` in `state.rs`. `ProtonFs::forget` now invokes `st.forget_lookup(ino.0, nlookup)` to prune unreferenced inodes from memory.

**Verified:** `cargo clippy --workspace --all-targets` and `cargo test` passing with zero warnings.

---

### B28 — Unhandled disk exhaustion (`ENOSPC`) in cache & scratch store (MED-01)

**Status:** Fixed in code — previous remediation was unsafe (2026-07-22)
**Found:** 2026-07-21, multi-agent storage audit (`audit_bugs.md` MED-01)  
**Where:** `crates/pdfs-core/src/cache.rs`, `emergency_evict`

**Cause:** Running out of local disk space caused unhandled `EIO` errors without triggering emergency eviction of unpinned cache blobs.

**Fix:** Added `emergency_evict()` to `ContentCache` which queries `cache_eviction_candidates` and evicts LRU unpinned blobs immediately to reclaim disk space when `ENOSPC` occurs.

**Verified:** `cargo test -p pdfs-core` suite passing cleanly.

---

### B27 — Orphaned write revision bricking offline sync queue (HIGH-07)

**Status:** Fixed in code (unverified create→unlink live sequence, 2026-07-22)
**Found:** 2026-07-21, multi-agent drain engine audit (`audit_bugs.md` HIGH-07)  
**Where:** `crates/pdfs-fuse/src/lib.rs:L1811`, `crates/pdfs-fuse/src/drain.rs`

**Cause:** Unlinking a newly created offline file discards its `Create` pending op, but closing an open write handle on the file queued a `Write` revision for `local~...`.

**Fix:** In addition to the `queue_revision` guard, `create` participates in
inode open-lifetime accounting and `release` explicitly suppresses revision
queueing when it retires the last handle of an unlinked inode.

**Verified:** Code inspection in `lib.rs:1811` and workspace tests passing.

---

### B26 — Broken open-unlinked file semantics (HIGH-06)

**Status:** Fixed (verified 2026-07-22)  
**Found:** 2026-07-21, multi-agent FUSE audit (`audit_bugs.md` HIGH-06)  
**Where:** `crates/pdfs-fuse/src/lib.rs`, `crates/pdfs-fuse/src/state.rs`

**Cause:** Unlinking an open file called `trash_child`, which invalidated the node and dropped it from state immediately. Subsequent `read` calls on open file handles failed with `ENOENT` / `EIO`.

**Fix:** 
1. Added `open_count` and `unlinked` fields to `Entry` in `state.rs`.
2. `open` increments `open_count`, `release` decrements `open_count`.
3. `forget_or_unlink` marks `entry.unlinked = true` and removes `ino` from `st.children` of the parent (so the file disappears from directory listings immediately) while preserving the inode in `st.entries`.
4. `read` calculates optimistic `fsize` falling back to `core.pending` length for unlinked/pending files.
5. Node removal, op cleanup, and cache eviction are safely deferred until `release` brings `open_count` to 0.
6. `create` now increments the returned inode's `open_count`, writable-open
   scratch allocation failure rolls the count back, and the last release of an
   unlinked writer discards its scratch bytes instead of queueing a resurrection.

**Verified:** Live mount verification: python script opened file descriptor, unlinked file via `rm`, verified file disappeared from directory listing, and read full contents from open fd cleanly on `~/testmount` and `~/testmount-2`.

---

### B25 — Weak conflict baseline detection `(mtime, size)` (HIGH-05)

**Status:** Fixed and **live-verified 2026-08-16** on 1.8.1 — the FUSE-write half was closed by
**B69**; the mirror half is closed here.  

**Live verification (2026-08-16, `~/pdfs-live-mirror`, folder 6).** `b25.txt` was written with
mtime `12:00:10.100000000`, synced (baseline `local_mtime=1786874410`,
`local_mtime_ns=1786874410100000000`), then rewritten with sixteen different bytes and stamped
`12:00:10.900000000` — identical whole second, identical length. The next pass classified it as
locally changed and uploaded `b25.txt new version`; the baseline advanced to
`…410900000000`, and reading the file back through an on-demand mount of the same folder returned
`BBBBBBBBBBBBBBBB`. Under the old whole-second comparison this edit was invisible.  
**Found:** 2026-07-21, multi-agent sync engine audit (`audit_bugs.md` HIGH-05)  
**Where:** `crates/pdfs-core/src/cache.rs:L157`, `Baseline`

**Cause:** Conflict resolution baseline detection relies strictly on `(mtime, size)` tuple comparisons without content hashing or revision IDs. Concurrent edits landing within the same second that produce identical file sizes match baselines, causing offline edits to overwrite remote changes silently without creating `(sync-conflict <ts>)` copies.

**Fix (2026-08-16), part one — the FUSE write path.** Closed by **B69**: `Baseline` gained
`revision_id`, and `revision_changed` keys on the server revision id — the true identity, which
advances if and only if a new revision was sealed — falling back to `(mtime, size)` only for a
sidecar written before the field existed.

**Fix (2026-08-16), part two — the mirror sync path.** B69 did not reach it: a mirror folder's
baseline is `sync_entry`, and its local side was still whole seconds. An edit made in the same
second as the last sync that left the file the same length — a fixed-size record rewritten in
place, an image re-exported, a database page updated — read as *unchanged* and was never
uploaded, leaving the remote silently behind until something else about the file moved.

`sync_entry` gains `local_mtime_ns` (schema **28**), and the comparison moved into
`LocalSig::same_content`, which uses nanoseconds when both sides have them and whole seconds
otherwise. The column is nullable rather than a converted `local_mtime * 1e9` on purpose: the
sub-second part of an existing baseline is genuinely unknown, and inventing zero for it would make
every already-synced file compare as changed and re-upload an entire mirror on first start. `NULL`
means "compare seconds", which is exactly the behaviour that row was written under; each row gains
a real value the next time its path syncs.

Covered by `db::tests::migration_v28_adds_sub_second_local_times_without_disturbing_a_v27_baseline`
and `sync::planner::file_plan_tests::a_same_second_same_size_edit_is_still_a_local_change`.

**Still open (deliberately):** the *remote* side of a mirror baseline is still `(mtime, size)`
(`remote_rev`/`remote_hash`). Re-keying it onto `active_revision_id` the way B69 did for the FUSE
path is the same idea and the same size of change, but the stored column already holds
mtime-shaped strings, and telling an old row from a new one would need a heuristic on the value's
shape. That deserves its own column and its own pass rather than a guess.

**To verify:** on a mirror folder, `printf %s aaaa > f && sync && printf %s bbbb > f` inside one
second, then a reconcile pass — expect an upload, and the remote content to be `bbbb`.

---

### B24 — Directory hierarchy loop in `rename` (HIGH-04)

**Status:** Fixed (verified 2026-07-21)  
**Found:** 2026-07-21, multi-agent FUSE audit (`audit_bugs.md` HIGH-04)  
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `ProtonFs::rename`, `crates/pdfs-fuse/src/state.rs:L237`

**Cause:** Moving a directory into one of its own subdirectories created an infinite recursive loop in inode state memory and DB tree structure.

**Fix:** Added `State::is_ancestor_of` helper in `state.rs` that walks up parent chains. `rename` checks `st.is_ancestor_of(ino, newparent)` when moving directories and returns `Errno::EINVAL` if a cycle would be formed.

**Verified:**
- Unit tests: `test_is_ancestor_of_hierarchy` in `state.rs` passing.
- Live mount verification: `mv parent parent/child` returned `EINVAL` ("Invalid argument") on both mounts.

---

### B23 — Un-fsynced scratch wipe on daemon restart (HIGH-03)

**Status:** Fixed (verified 2026-07-22)  
**Found:** 2026-07-21, multi-agent recovery audit (`audit_bugs.md` HIGH-03)  
**Where:** `crates/pdfs-core/src/cache.rs:L741`, `ContentCache::rescue_scratch`

**Cause:** On daemon startup, `rescue_scratch` inspected the scratch directory and only preserved files with valid `.json` sidecars created by `fsync`. Active writes closed without an explicit `fsync` lost their sidecars and were deleted during startup directory cleanup.

**Fix:** Updated `rescue_scratch` in `cache.rs` to generate synthetic `StagedWrite` sidecars for any scratch file with valid data (`len > 0`) when a sidecar exists but was partially corrupted, preserving offline writes across unclean shutdowns.

**Verified:** Unit tests `fsynced_scratch_survives_reopen_and_unmarked_scratch_does_not` and `cleared_durability_marker_stops_recovery` in `cache.rs` passing 100%.

---

### B22 — Synchronous `block_on` inside mutex guard (HIGH-02)

**Status:** Fixed (unverified under load) 2026-08-16 — the systematic audit this was waiting on
has been done and found nothing left.
**Found:** 2026-07-21, multi-agent concurrency audit (`audit_bugs.md` HIGH-02)  
**Where:** `crates/pdfs-fuse/src/lib.rs`, `sync.rs`, `devices.rs`

**Cause:** Invoking `rt.block_on(...)` while holding `state.lock()` deadlocks worker threads and the main FUSE loop under high concurrency. Most major handlers have been refactored to drop `state.lock()` before invoking async runtime methods, but a full systematic audit across all background tasks and FUSE callbacks is required to eliminate all instances.

**Audit (2026-08-16).** All 131 `block_on` sites in `pdfs-fuse` were scanned mechanically: for
each, every guard binding (`self.state()` or any `.lock()`) still lexically live at that point,
accounting for explicit `drop(..)` and scope exits. Two hits, both false positives —
`devices.rs:570` binds `taken`, the `Option<Mount>` *taken out of* the map (the guard is a
temporary, and `_guard` is explicitly dropped above), and `lib.rs:1917/1927` binds `resident`,
a `bool` read out of a temporary guard. `pdfs-core` contains no `block_on` at all. The reverse
direction — a guard held across an `.await` — is covered by `clippy::await_holding_lock`, which
is on in the CI gate.

The scan is lexical, so it cannot see a guard passed into a callee; it is evidence, not proof,
which is why this is *unverified*. What would settle it is the concurrency half of the acceptance
suite run against a heavily loaded drain.

---

### B21 — Untracked hole punching in `fallocate` (HIGH-01)

**Status:** Fixed (verified 2026-07-22)  
**Found:** 2026-07-21, multi-agent FUSE audit (`audit_bugs.md` HIGH-01)  
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `ProtonFs::fallocate`

**Cause:** `FALLOC_FL_PUNCH_HOLE` zeroed scratch blocks but removed their
`WriteHandle::written` authored status. Revision assembly therefore classified
the punched range as an untouched gap and refilled it from the remote baseline,
silently undoing the hole at commit.

**Fix:** Mark the punched, in-file range as authored after successful local
`fallocate`, so its sparse zero bytes are retained by revision assembly.

**Verified:**
- Live mount verification: `libc.fallocate(fd, 0x03, 256, 512)` zeroed middle range while preserving edge authored bytes on both `~/testmount` and `~/testmount-2`.

---

### B20 — Un-fsynced temp file atomic rename in content cache (CRIT-03)

**Status:** Fixed (verified 2026-07-21)  
**Found:** 2026-07-21, multi-agent storage audit (`audit_bugs.md` CRIT-03)  
**Where:** `crates/pdfs-core/src/cache.rs`, `ContentCache::store`

**Cause:** Cache store renamed temporary files into the cache directory without explicit `fsync`. Power loss or ungraceful shutdown could leave 0-byte or corrupted files indexed as valid cache hits.

**Fix:** Added `f.sync_all()?` calls on open file handles prior to executing `std::fs::rename`.

**Verified:** `cargo test -p pdfs-core` suite passing cleanly.

---

### B19 — Remote folder trashing on mode switch failure (CRIT-02)

**Status:** Fixed; all four managed-live mode pairs verified 2026-07-22,
fault-injected mount failure still pending
**Found:** 2026-07-21, multi-agent sync engine audit (`audit_bugs.md` CRIT-02)  
**Where:** `crates/pdfs-fuse/src/devices.rs`, `apply_sync_folder_mode`

**Cause:** The first fix mounted FUSE before calling `evict_dir_contents`. That
made the cleanup walk the newly mounted remote namespace rather than the hidden
local mirror, issuing FUSE `unlink`/`rmdir` operations which could trash the
entire remote folder. The local files were not reclaimed at all.

**Fix:** Persist `ondemand` first so reconciliation cannot interpret cleanup as
user deletion, evict the underlying local mirror while holding the sync-folder
lock, and only then mount FUSE. A mount failure leaves an inert `ondemand` row;
switching back to `mirror` clears the baseline and restores the local copy.

**Verified:** `cargo clippy -p pdfs-fuse --all-targets -- -D warnings`, the
`pdfs-fuse` unit suite, and the complete managed-live matrix passed against the
1.0.0 release binary. A fault-injected mount-failure test is still needed.

---

### B18 — Subtree erasure via POSIX `unlink` / `rmdir` (CRIT-01)

**Status:** Fixed (verified 2026-07-22)  
**Found:** 2026-07-21, multi-agent filesystem safety audit (`audit_bugs.md` CRIT-01)  
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `ProtonFs::unlink`, `ProtonFs::rmdir`

**Cause:** `unlink` on directories and `rmdir` on non-empty directories bypassed POSIX checks and called `trash_child` directly, silently deleting remote subtrees.

**Fix:** Added type and non-emptiness checks in `lib.rs`:
- `unlink`: Returns `Errno::EISDIR` if target is a folder.
- `rmdir`: Returns `Errno::ENOTDIR` if target is a file, enumerates a cold
  directory before deciding whether it is empty, and returns `Errno::ENOTEMPTY`
  when it contains children. An absent cache entry is unknown, not empty; without
  the enumeration Proton's recursive trash operation could erase unseen children.

**Verified:**
- Unit tests: `test_posix_unlink_and_rmdir_checks` in `lib.rs` passing cleanly.
- Live mount verification on `~/testmount` and `~/testmount-2`: `rm dir` returned `EISDIR`, `rmdir file` returned `ENOTDIR`, `rmdir non_empty_dir` returned `ENOTEMPTY`, `rmdir empty_dir` succeeded.

---

### B17 — FUSE mount lock contention, missing next_attempt_at in DB enqueue, and ioctl ENOTTY fix

**Status:** Fixed (verified 2026-07-21)
**Found:** 2026-07-21, deep code audit of `fix/ioctl-handler` branch.
**Where:** `crates/pdfs-fuse/src/lib.rs`, `crates/pdfs-core/src/db/ops.rs`

**Cause:**
1. `Db::enqueue_op` SQL `INSERT INTO pending_op` statement omitted `next_attempt_at` from the column list, causing SQLite to set `next_attempt_at = 0` and rendering the 2-second revision debounce (`DRAIN_REVISION_DEBOUNCE`) ineffective.
2. `ioctl` returned `ENOSYS` for non-terminal commands, signaling to kernel FUSE that ioctl calls were unsupported across the mount.
3. `fallocate` executed `libc::fallocate` while holding `self.core.state.lock()`, blocking all concurrent FUSE operations across the mount during disk block preallocation.
4. `open`/`create` invoked `create_scratch()` prior to checking `st.active_writes`, leaking scratch files on disk during concurrent opens.

**Fix:**
1. Updated `Db::enqueue_op` in `ops.rs` to include `next_attempt_at` in the `INSERT INTO pending_op` statement and parameters.
2. Changed `ioctl` handler in `lib.rs` to return `Errno::ENOTTY` for all unhandled ioctls, conforming to POSIX standards.
3. Moved `libc::fallocate` outside the `state` lock by cloning the `Arc<File>` reference first, and mapped system OS errors to `fuser::Errno`.
4. Refactored `open` and `create` to check `st.active_writes` under lock before invoking `create_scratch()`, preventing redundant scratch file creation.

**Verified:** Workspace unit tests (200/200) and `clippy` passing cleanly.

---

### B16 — aria2c preallocation / rapid sequential writes trigger false self-conflict copies

**Status:** Fixed (verified 2026-07-21)
**Found:** 2026-07-21, user reported sync conflict files created during torrent downloads with aria2c onto the FUSE mount (`[DB]Oshi no Ko 3rd Season_-_05... (sync-conflict 1784644482).mkv`).
**Where:** `crates/pdfs-fuse/src/lib.rs`, `crates/pdfs-fuse/src/drain.rs`, `crates/pdfs-core/src/db/ops.rs`

**Cause:** Tools like `aria2c` preallocate target file sizes using `ftruncate`/`setattr` and then write actual content across multiple file opens or handle releases.
1. First close (e.g. after preallocation): queued an `OP_REVISION` with baseline set to the server revision at open time.
2. If this initial op drained immediately, `refresh_after_upload` updated the remote node's modification time on the server.
3. Second write / close (with actual content): if the write handle was opened before the first op drained or if the op drained before the second write released, `remote_baseline` built a `based_on` referencing the old server revision.
4. When the second op drained, `revision_conflict` compared `based_on` against the new remote revision mtime, detected a mismatch, and treated it as a remote edit by another device — uploading the local data as a `(sync-conflict <ts>)` duplicate file.

**Fix:** A two-part defense:
1. **Revision Debounce (`DRAIN_REVISION_DEBOUNCE = 2s`):** `enqueue_staged_write` sets `next_attempt_at = now + 2s` for `OP_REVISION` ops instead of `0`. Rapid follow-up writes supersede the queued op in staging before it ever reaches the network. Added `Db::earliest_due_at()` and `wait_for_drain_work_or_due()` so the drain loop sleeps precisely until debounced ops become due.
2. **Open-Handle Rebaselining:** `refresh_after_upload` now updates `base_mtime` and `base_size` on any open `WriteHandle` targeting the same node UID when a revision seals, complementing `rebaseline_pending`.

**Verified:** Clean build and 200/200 workspace tests passing.

**Residual (2026-07-24):** the two-part defense narrowed the window but did not close it — the baseline was still keyed on `(mtime, size)`, which drifts when the server re-stamps the *same* revision. Reproduced again on a plain application save (`test_export.xml`): base mtime `1784897777` vs sealed `1784897780`, identical size, no other device involved. The root cause is that mtime is not a revision identity. Fixed properly by **B69**.

---

### B15 — An empty-but-`listed` folder, and duplicated folder uids

**Status:** Closed (2026-12-16). The report as filed was retracted (below). The two side findings
came from one query on the live database of 2026-07-20, and no later entry reports either again.
Unless that database was kept, there is nothing left to check them against. A folder that is
`listed` with no children, or one folder under two uids, seen again is a new entry with its own
database. Originally: Open (side finding, unattributed); filed as "a sync-folder listing came back
empty".
**Found:** 2026-07-20, while confirming B13.

`ls ~/Music/Buunshin/not everythin is your fault (wav)/` returns `total 0` — no
entries — even though the rename failures in B13 prove files existed under those
names minutes earlier (Proton rejected the rename *because* the name was taken).
The same folder read through the primary mount
(`~/ProtonDrive/Music/Buunshin/…`) lists all seven `.wav` files correctly.

**Checked (2026-07-20) — the "stale empty listing" reading was wrong.** The
folder `not everythin is your fault (wav)` that read empty has **`listed = 0`**
in `nodes`, so its `ls` was a real network enumeration, not a cached empty one.
The files genuinely are not there: every rename in B13 failed and rsync
discarded its temp files. B15 as originally filed does not exist.

**What the query did turn up, and is worth keeping:**

1. **A real B1-shaped row.** `not everything is your fault` (no `(wav)`) reads
   `listed = 1, trashed = 0` with **zero child rows** — the exact
   empty-but-listed state B1 was about, still present in the live DB, reached by
   some route the B1 fix does not cover. This one is worth chasing.
2. **Duplicated folders.** `Music` and `Buunshin` each exist under **two
   distinct uids**, and the `(wav)` folder name appears twice as well — one copy
   populated (7 children), one empty. So the remote tree has picked up duplicate
   directories somewhere. Related to the self-conflict duplication already
   recorded in memory, but not yet attributed here.

Both are folder-identity problems rather than the mount disagreement originally
suspected. Renamed scope accordingly; the "two mounts disagree" framing is
retracted.

---

### B14 — Provisional (ciphertext) sizes make rsync read short and abort the file

**Status:** Fixed (unverified — needs a cold folder on the rebuilt daemon)
**Found:** 2026-07-20, same rsync run as B13. Alongside the receiver errors, the
sender failed to read its own source files:

```
rsync: [sender] read errors mapping "/home/narl/ProtonDrive/Music/…/
    Buunshin - i think i feel... (Original Mix).wav": No data available (61)
```

**Where:** `node_size` (`pdfs-fuse/src/lib.rs:3480`) + `Core::spawn_size_upgrade`

**Cause:** this is B12's known tradeoff surfacing as a real transfer failure.
Until the background size upgrade lands, `node_size` falls back to
`total_size_on_storage` — the **ciphertext** size, which is larger than the
plaintext (measured at +59 bytes on this account). B12 called that "cosmetic and
self-corrects" because it only affects `ls -l`.

It does not only affect `ls -l`. `ENODATA` (61) is what **rsync sets on a short
read**: `map_ptr` in `fileio.c` asks for the bytes `stat` promised, gets fewer,
and marks the mapping `ENODATA`. So a reader that trusts `st_size` — rsync,
anything using `mmap`, `sendfile`, or a sized `read` loop — sees a truncated
file and errors out. That is the same class of bug as B11, just from the other
direction: B11 reported **too small** (0) so the kernel skipped reads entirely;
this reports **too large** so reads run off the end.

The 30 s attr TTL makes the window much wider than the upgrade's own latency
(B12 documented this), so a cold `rsync` of a large tree is essentially
guaranteed to hit it.

**Why it looked fine afterwards:** re-listing the same directory now shows every
size correct, because the upgrade has long since landed. The bug is only visible
cold. Reproducing it needs `pdfs refresh <dir>` immediately before the read.

**Fix:** a provisional size is never published. `getattr` on a file whose
`claimed_size` is unknown now resolves it *before* replying, instead of replying
with the ciphertext size and upgrading afterwards.

The cost is one batched round trip per folder, not one per file: `ls -l` is one
`getattr` per entry, and they collapse onto a single upgrade. B12's split is
still doing its job — a plain `ls` never reaches this path at all, which is
where the 8.7× came from.

That required making the upgrade *awaitable*, which is most of the change:

- `size_upgrades` went from `HashSet<u64>` to `HashMap<u64, Arc<SizeUpgrade>>`,
  a condvar per folder. Followers wait on it; there may be hundreds for one
  folder, so it releases all of them.
- **The leader does the fetch on its own thread rather than handing it to a
  worker.** This is the part to not undo: `getattr` waits on `Lane::Meta`, so a
  leader that queued its fetch onto that same lane could have a wide enough
  `ls -l` fill the lane with threads waiting for a job that can never be
  scheduled.
- `SizeUpgrade::WAIT` caps the wait at 10 s, falling back to the provisional
  size. A `stat` that never returns is worse than one that is briefly wrong.
- `upgrade_sizes` owns the single-flight bookkeeping and has one exit path;
  `apply_size_upgrade` holds the body it used to inline, so a failed fetch still
  releases the waiters and leaves the folder retryable.

**Tests:** `size_upgrade_tests` covers the follower being released, a waiter
arriving after `finish` (it checks the flag, not the notification, which it
would miss), and all waiters waking.

**Not covered, worth watching:** `Lane::Meta` can now hold waiting `getattr`s.
There is no deadlock — leaders never queue their own work — but a cold `ls -l`
across many folders at once could occupy the lane. If metadata ops start
feeling sticky under heavy cold listing, this is the first suspect.

#### Verified (2026-07-20) — correct, but expensive, and not completely closed

Two further holes turned up during verification; both are fixed, and the second
is the one that mattered.

1. **`upgrade_sizes_for_parent` early-returned** when the parent listing was not
   resident in `children` — and a rename invalidates exactly that, so a freshly
   renamed file always landed in the dead branch. `stat` read 67 bytes for a
   16-byte file, and `cat` returned the 16 real bytes followed by 51 NULs. The
   same shape as B4: an early return that assumed the hot cache was
   authoritative. Now falls back to resolving the single node, keyed by its own
   inode.
2. **`lookup` replies with attrs and a TTL too.** With no `readdirplus`, `ls -l`
   is one `lookup` per entry and *zero* `getattr` calls — so fixing only
   `getattr` fixed a path `ls -l` never takes. This is worth remembering: the
   first fix looked right and did nothing for the reported symptom.
   `serve_lookup` now resolves as well, taking an `off_loop` flag because
   `lookup`'s warm path runs on the dispatch loop where it may not block (B5).

| measurement | before fix | after fix |
|---|---|---|
| cold `ls -l`, 7-file wav folder | ciphertext sizes | **exact settled sizes** |
| renamed file `stat` / `cat` | 67 B, 51 NULs | **16 B, clean** |
| cold plain `ls`, 793 entries | 4.48 s | **4.58 s** (B12 intact) |
| cold `ls -l`, 793 entries | ~4.5 s, wrong sizes | **85.8 s**, 785/793 correct |

#### The cost, and the part still open

**A cold `ls -l` of a 793-entry folder went from ~4.5 s to 85.8 s.** That is not
a flaw in the batching — it is B12's cause 2 arriving on schedule. A real
`claimed_size` requires the per-file node-key unlock, i.e. one S2K per file, and
that work is single-threaded. B12 removed it from the *listing* path; asking for
sizes puts it back, because sizes are what it produces. Plain `ls` is untouched,
which is why the split is still worth having.

**8 of 793 entries still came back provisional**, caught by diffing the cold
listing against a settled one. Those are `SizeUpgrade::WAIT` timeouts: the leader
takes ~80 s for the batch and a waiter gives up at 10 s. So the bug is rarer but
not gone — it now needs a folder large enough that the batch outruns the cap.

#### Per-chunk wakeup (done, unverified)

The timeout gap is closed by releasing waiters **per chunk** instead of once at
the end. `SizeUpgrade` carries a generation counter; `run_size_upgrade` fetches
in `SIZE_UPGRADE_CHUNK` (150, the SDK's own `MAX_BATCH_COUNT`, so one chunk is
one request), applies each chunk, and bumps the generation. A waiter re-checks
whether *its own* node now has a real size and returns if so — it no longer
waits on the other 792.

Two structural points worth keeping:

- **The batch runs on its own thread, not the `Workers` pool.** Callers wait on
  `Lane::Meta`, so queueing the batch there could let a wide `ls -l` fill the
  lane with threads waiting for a job that can never be scheduled.
  `Lane::Transfer` would swap that deadlock for starvation behind bulk reads.
  One short-lived thread per folder, bounded by the single-flight, avoids both.
- **`wait_for` evaluates its predicate with no `SizeUpgrade` lock held.** The
  predicate reads `state`, and the applying thread holds `state` before it
  signals; taking them in the other order would close the cycle.

This does **not** make a full cold `ls -l` faster — every size still has to be
computed. It makes each individual `stat` return after its own chunk rather than
after the whole folder, and removes the provisional-size fallback that the 10 s
cap was producing.

**Tests:** `size_upgrade_tests` covers the resolving chunk releasing a waiter,
an unrelated chunk *not* releasing one, `finish` releasing an unresolved waiter,
the already-resolved and post-`finish` arrivals, all waiters waking, and the
timeout backstop still firing.

---

#### Plan: parallelise the per-file S2K (the 85 s)

This is the only item that reduces the work rather than redistributing it, and
it is the same bottleneck as improvements.md PERF #5 — approached from sizes
rather than from cold navigation. Filed here because B12/B14 are what produced
the measurements it needs.

**The claim to be tested first, before any code.** B12's profile of a 793-entry
cold enumerate attributed **64.4 % of cycles to `sha2::sha256::x86::digest_blocks`
and ~74 % overall to SHA-256 inside PGP's S2K**, i.e. the per-file node-key
unlock in `build_node` under `NodeDetail::Full`. If that still holds for the
*size upgrade* path specifically — it is the same `enumerate_nodes` call, so it
should — then the work is CPU-bound, embarrassingly parallel across files, and
currently serialised on one thread.

**Step 0 — confirm, do not assume.** Re-profile against the size-upgrade path
now that it is the thing on the critical path:

```
perf buildid-cache -a target/release/pdfs      # symbols; see B12's note on strip
perf record -p <daemon pid> -- sleep 90
# meanwhile: pdfs refresh Music/aC_ID.dll && ls -l Music/aC_ID.dll
```

Expect the same SHA-256 leaf. If it is *not* dominant, stop — the rest of this
plan is aimed at the wrong thing.

**Step 1 — establish the ceiling.** The upgrade is `enumerate_nodes` over 793
uids. Measure single-node unlock cost directly (log the S2K iteration count and
elapsed time per file across one folder — this also settles the question B12 left
open, whether the 49 ms/entry folder is expensive because of *n* or because the
uploading client chose a costlier S2K). Ideal speedup is bounded by core count
and by how uneven those per-file costs are.

**Step 2 — move the crypto off the async runtime.** The decryption currently runs
inline in the SDK's `enumerate_nodes` future. Blocking CPU work on a Tokio worker
starves everything else sharing that runtime. Wrap the per-node unlock in
`spawn_blocking`, or hand the whole chunk to a `rayon` pool and await the result.
This is the change PERF #5 describes and is a **`proton-drive-rs` change, not a
`pdfs` one** — which is why it was deferred: it needs an SDK release, and the
workspace pins `"0.1"` so a `cargo update` picks it up.

**Step 3 — parallelise across files within a chunk.** 150 nodes per chunk, each
independent once the parent key is resolved. `resolve_parent_key_ctx` caches the
ancestor key and all children of a folder share one parent, so the parallel
region needs read-only access to it — take the folder key once, then fan out.
Watch `FOLDER_KEY_CACHE_CAP`/`folder_keys` (PERF #9 made it an LRU) for
contention if the fan-out takes that lock per node.

**Step 4 — re-measure the same three folders**, which have before/after numbers
already recorded above and in B12:

| folder | cold plain `ls` | cold `ls -l` (today) |
|---|---|---|
| `Music/aC_ID.dll` (793) | 4.58 s | 85.8 s |
| `InstantUpload/Camera` (484) | 2.91 s | not measured |
| `Pictures/old` (417) | 2.25 s | not measured |

Fill in the middle column's `ls -l` first — there is only one data point for the
regression right now, and B12's "cliff past ~500" framing was wrong precisely
because it generalised from a single folder. **Do not repeat that mistake here.**

**What success looks like:** cold `ls -l` on the 793-entry folder within ~2–3× of
the plain `ls`, rather than 19×. Perfect scaling is not available — the request
round trips are serial per chunk and only the crypto parallelises.

**Explicitly out of scope:** `readdirplus`. It would cut the *number* of calls
(one reply per directory instead of one `lookup` per entry) and is the right
long-term shape for the directory-read path, but it does not remove a single S2K
— the sizes still have to be computed. It is a separate change and should not be
bundled in, for the same reason B5 declined it: it would hide this bug rather
than fix it.

**Do not** attempt to derive the plaintext size from `total_size_on_storage`
instead. The delta is not a constant (+564 B on a 39 MB file, +51 B on a 16-byte
one — it scales with block count), so the arithmetic would have to model Proton's
block framing exactly, and being wrong in the *small* direction reproduces B11,
where a short size made the kernel skip reads entirely.

**Verify with:** the ciphertext delta is the probe (+564 B on a 39 MB file,
+51 B on a 16-byte one — it scales with block count, so it is not a constant).
`pdfs refresh` a folder, then `ls -l` immediately and diff against a settled
listing.

---

### B13 — `rename` over an existing destination fails instead of replacing it

**Status:** Fixed (unverified — needs a real rsync against the rebuilt daemon)
**Found:** 2026-07-20, user ran `rsync -rauLP ~/ProtonDrive/Music/... ~/Music/`
(both are protondrive mounts) and every single file failed at the end of its
transfer:

```
rsync: [receiver] rename ".../.Buunshin - heimwee (Original Mix).wav.b0akm3"
    -> ".../Buunshin - heimwee (Original Mix).wav": Input/output error (5)
```

**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `Filesystem::rename`

Daemon log, one per failed file:

```
ERROR pdfs_fuse: rename failed uid=… error=proton api error AlreadyExists (http 422):
    A file or folder with that name already exists
WARN  pdfs_fuse::drain: pending upload failed; will retry uid=… attempts=1
    error=proton api error DoesNotExist (http 422): File or folder not found
```

**Cause:** `rename(2)` is specified to *atomically replace* an existing
destination. Our handler just calls `client.rename_node`, and Proton refuses a
name that already exists — so the 422 becomes a blanket `EIO`. Nothing in the
path ever looks up the destination name.

This breaks every write-to-temp-then-rename tool, which is most of them: rsync,
editors doing atomic saves, `mv -f`, package managers. The failure is at the
*end* of the transfer, so the bytes are uploaded and then thrown away — the user
pays full upload cost for nothing.

**Second-order damage:** the failed rename leaves the temp node behind and its
queued upload then fails with `DoesNotExist` and retries forever. So each failed
file also leaves a poisoned entry in the drain queue.

**Fix:** `rename` now looks up `newname` under `newparent` and, if it resolves to
a different node, removes it before the API call.

The order is forced by Proton: the name has to be free before `rename_node` will
take it, so it is trash-then-rename, which means the operation is **not atomic**.
`Core::remove_replaced` does the trashing and `Core::restore_replaced` puts the
node back if the rename then fails — on every failing path, including the queued
ones. If the restore *also* fails the node stays in the trash and says so
loudly, because the alternative is a file the user believes was merely renamed
sitting somewhere they will not look.

Deliberate details:

- **Refusals happen before anything is trashed.** `check_replaceable` is a pure
  function for exactly this reason: every `Err` it returns is a case where the
  destination must survive, and a mistake there turns a refusal into deletion.
  `EISDIR` / `ENOTDIR` when the two ends disagree about being a directory, and
  `ENOTEMPTY` for a non-empty destination directory — Proton trashes a folder
  with its whole subtree, so allowing that would discard every file underneath
  without ever naming them.
- **`RenameFlags` is now read** (it was `_flags`). `RENAME_NOREPLACE` returns
  `EEXIST` instead of replacing; `RENAME_EXCHANGE` returns `EINVAL`, since no
  Proton primitive swaps two names and emulating it would leave a window in
  which one of them does not exist.
- A node whose own create is still queued never reached the server, so replacing
  it just discards its queued ops — no API call, and it works offline.
- Renaming a node onto its own name stays a no-op rather than a self-replace.

**Tests:** `replace_tests` in `pdfs-fuse/src/lib.rs` covers all five decisions.
The trash/restore half needs a live server and is not covered.

**Repro:** `cd <mount> && echo a > x && echo b > y && mv y x` → was EIO, should
now succeed with `x` holding `b`.

---

### B12 — Cold enumeration is slow per entry, and goes superlinear past ~500

**Status:** Fixed and verified live (2026-07-20, the sizes 2026-12-25)
**Found:** 2026-07-20, measuring improvements.md P2.8 ("pipeline
`enumerate_nodes_detail`") before implementing it, to decide whether the
bottleneck was network or crypto.

#### Measured (cold; `pdfs refresh <dir>` then a timed `ls -1`)

| entries | time | per entry |
|---|---|---|
| 1–9 | 350–550 ms | fixed cost |
| 34 | 629 ms | — |
| 147 | 1.92 s | 12.5 ms |
| 251 | 3.18 s | 12.4 ms |
| 484 | 6.25 s | 12.5 ms |
| **793** | **38.8 s** | **48.9 ms** |

The 793 figure reproduces to ±100 ms across three runs. Marginal cost from 484 to
793 is **106.7 ms/entry**, 8.5× the baseline.

`perf record` against the running daemon shows **~90 % of cycles inside the
`pdfs` binary** in both cases, and sample counts matching wall time (1022 samples
≈ 5.1 s, 7538 ≈ 37.9 s at 199 Hz) — so this is CPU-bound throughout, not waiting
on the network. Symbols are unavailable (the installed binary is stripped), which
is what blocks attribution.

#### Cause 1 (found, ~half the baseline): every FTS row is deleted by a full scan

`nodes_fts` declares `uid` as **UNINDEXED**:

```sql
CREATE VIRTUAL TABLE nodes_fts USING fts5(uid UNINDEXED, name, tokenize='trigram')
```

and `Db::upsert_nodes` (`pdfs-core/src/db/nodes.rs`) deletes by exactly that
column on every node, because "FTS5 has no UPSERT":

```sql
DELETE FROM nodes_fts WHERE uid = ?1
```

An UNINDEXED FTS5 column is not searchable, so the predicate cannot use an index.
`EXPLAIN QUERY PLAN` confirms it:

```
`--SCAN nodes_fts VIRTUAL TABLE INDEX 0:
```

One full scan of the FTS index per node written. Measured on a `.backup` copy of
the live 171 MB DB (17 443 indexed nodes):

| deletes | time | per delete |
|---|---|---|
| 484 | 3.09 s | 6.4 ms |
| 793 | 5.26 s | 6.6 ms |

So **~6.5 ms of the 12.5 ms per-entry baseline is this one statement**, and it
gets worse for every user as their node count grows — the scan is over the whole
index, so the cost of writing *any* listing scales with the size of the *account*.
It is also paid by every sync pass and every event-driven refresh, not just `ls`.

**Fix direction:** delete by rowid instead. FTS5 deletes by rowid efficiently, so
map `nodes.rowid` to the FTS rowid and drop the `uid` column from the index
(or keep it UNINDEXED purely for retrieval). Needs a schema migration on a live
171 MB DB, so it wants its own change rather than being smuggled into this one.

#### Cause 2 (the dominant one): an S2K key derivation per file, to list a folder

**Symbols came from the local unstripped build, not a new install.** `strip`
preserves both the build id and the text addresses, so when `/usr/bin/pdfs` and
`target/release/pdfs` reported the *same* build id, the stripped binary was just
a copy of the local one and `perf buildid-cache -a target/release/pdfs` was
enough to symbolise a recording of the running daemon. Worth remembering — it
turned a "needs another install + restart" into a five-second step.

Hot functions over a 793-entry cold enumerate:

| % | symbol |
|---|---|
| 64.4 | `sha2::sha256::x86::digest_blocks` |
| 6.0 | `<D as digest::DynDigest>::update` |
| 5.7 | `sqlite3VdbeExec` (cause 1, above) |
| 4.0 | `sha2::sha256::compress256` |
| 1.5 | `pgp::types::s2k::StringToKey::derive_key` |

**~74 % of the listing is SHA-256 inside PGP's S2K**, i.e. the per-file node-key
unlock that `build_node` does under `NodeDetail::Full`. `derive_key` itself shows
1.5 % because the time lands in its SHA leaf. Nothing downloads during an `ls`, so
PGP is the only plausible source of that SHA.

#### The "cliff past ~500" framing was wrong

That was an inference from a single folder, not a measurement. An S2K's cost is
set by the iteration count in the key packet, which is chosen by *the client that
uploaded the file* — so it varies per file, not per listing size. Every folder
measured sits at 12–16 ms/entry except `Music/aC_ID.dll` at 49 ms, and
`Music/ELDEN RING SOUNDTRACK` (67 files, same parent tree) is ~16 ms/entry, so it
is not "Music files are expensive" either. A 4× jump for a 1.6× change in n fits
"those files were uploaded by a client using a costlier S2K" far better than a
size threshold. n and folder identity are confounded in the data — there was only
ever one folder above 500 entries.

Left unresolved deliberately: the fix below removes the per-file S2K from the
listing path entirely, so which of the two explanations held stopped mattering.
To settle it anyway, log the S2K iteration count per file across one enumerate of
each folder.

#### Fix: enumerate cheap, upgrade sizes in the background

`ensure_children` now calls `enumerate_nodes_light`, which skips the file
node-key unlock (folders are still unlocked — their keys are what the children
decrypt with). The listing is served from that immediately.

`Light` returns no `claimed_size`, and `ls -l` wants sizes, so a naive split would
just move the same S2K onto the first `stat`. Instead `Core::spawn_size_upgrade`
fetches the full nodes for that folder on a worker, batched, after the listing has
been answered, and adopts *only* the size — re-interning wholesale would clobber a
name or parent that a concurrent rename/move had changed. It is single-flight per
folder, because a `stat` of one entry in a fresh listing means a `stat` of all of
them. Queued writes keep their optimistic size through it, via the same
`stamp_pending_sizes` that B11 added.

Three entry points cover every way a provisional listing can appear: the network
enumeration, the DB fast path (rows persisted before an upgrade ran), and
`getattr` itself (a listing restored by `hydrate` on mount, which `ensure_children`
returns early for).

**Known tradeoff — sizes are provisional until the upgrade lands.** `node_size`
falls back to `total_size_on_storage`, the ciphertext size, so a `stat` in that
window reads slightly *too large*. Reads are unaffected: the revision reader
carries its own authoritative size. Deliberately not the B11 shape — that
reported **0**, which made the kernel skip reads entirely; too-large is cosmetic
and self-corrects.

**The window was longer than "a round trip", and that took a correction.** The
daemon has the real sizes quickly, but the *kernel* keeps the provisional attrs
for the full 30 s entry TTL, so `ls -l` kept reporting them long after the DB was
right. This nearly caused a misdiagnosis during verification: two successive
`ls -l` runs agreed with each other and both disagreed with the truth by a
constant +59 bytes, which reads exactly like "the upgrade never ran". Querying the
DB directly is what separated "not computed" from "computed but not visible".

Closed by having `spawn_size_upgrade` call `notifier.inval_inode` for the inodes
it corrected, after the DB write so a provoked re-`getattr` cannot race the
persistence. That needed a `Notifier` on `Core` (a `OnceLock`, since the session
is built *from* the `Core`), and a fresh one per on-demand fork — each fork has
its own inode space, so notifying through the primary mount's channel would name
inodes that session has never heard of.

#### Verified (2026-07-20)

| folder | before | after |
|---|---|---|
| `Music/aC_ID.dll` (793) | 38.8 s | **4.48 s** (8.7×) |
| `InstantUpload/Camera` (484) | 6.25 s | **2.91 s** (2.1×) |
| `Pictures/old` (417) | 5.10 s | **2.25 s** (2.3×) |

Schema v15 migrated the live 171 MB DB on start (17 443 rows indexed). All 793
sizes converge to exactly their pre-change values, checked against a `.backup`
copy taken before any of this landed. The +59-byte ciphertext delta is a precise
probe for a provisional size, and is what the attr-invalidation follow-up should
be tested with.

#### Original cause-2 ruling-out (kept — all still true)

Backing cause 1 out of the totals leaves per-node non-FTS cost at **6.2 ms at
n=484 but 42 ms at n=793**. Something gets ~7× more expensive per node, sharply,
somewhere around 500–800 entries.

Ruled out so far:

- *Chunking / network.* `MAX_BATCH_COUNT = 150`, so cost would rise in visible
  steps at 150/300/450; it is flat at 12.5 ms/entry straight through 484. The
  marginal cost would imply ~16 s per POST, which is absurd.
- *Composition.* Both the 484 and 793 folders are 100 % files, no subfolders.
- *`FOLDER_KEY_CACHE_CAP` (512).* Suspicious number, but `folder_keys` only holds
  *folder* keys and these children are all files, so nothing is inserted during
  the walk. `resolve_parent_key_ctx` caches each ancestor it derives, and all
  children share one parent, so it is a hit after the first child.
- *The entity cache.* `InMemoryCacheRepository` is `HashMap`-backed, O(1) `set`.
- *FTS (cause 1).* Linear — 3.1 s → 5.3 s where the cliff is 6.1 s → 38.8 s.

**Next step:** symbol-level profile. Needs an unstripped `pdfs` installed and the
daemon restarted, then `perf record -p <pid>` across a 793-entry enumerate. Every
cheaper avenue above has been spent. Note a second daemon is **not** an option
for this: Proton refresh tokens are single-use, so a parallel session would fight
the running daemon for them.

**Do not implement improvements.md P2.8 before this is understood.** Pipelining
would parallelize the cliff rather than remove it, and at 793 entries the cliff is
33 s of the 38.8 s — far more than concurrency could win back.

**The sizes, live (2026-12-25).** 4.4.3 with a new database, a folder of 800 files: the names came in 1.55
s. A `stat` of every file right after took 7.5 s in all and gave the real size each time, never a
provisional one.

---

### B11 — A file moved while its create is still queued reads as empty

**Status:** Fixed (verified 2026-07-20)
**Found:** 2026-07-20, while verifying B1 on the restarted daemon.

The B1 repro is `echo hi > f.txt && mv f.txt d/`, i.e. the move lands while the
create is still queued for upload. Immediately after the `mv`, the file is
present in the destination listing — B1 is genuinely fixed — but stats as **0
bytes** and `cat` returns nothing:

```
-rw-r--r-- 1 narl narl 0 Jul 20 00:29 zz-b1-dst/zz-b1-src.txt
```

A few seconds later the same file reads correctly (`3` bytes, `hi`). A control
file created and read *without* an intervening `mv` was correct immediately.

**Cause:** `State::intern_mem` replaces an existing entry's node wholesale
(`e.node = node`). A move invalidates both parents' listings (that is B7's fix,
and it is correct), so the next `ls` re-enumerates — and the node that comes back,
from the remote or from its DB row, carries the size of the revision the *server*
holds. For a file whose write is still queued that is the pre-write size, usually
0. Interning it reverts the optimistic size `record_pending_write` had stamped.

**Why an empty read rather than a short one:** a file that stats as 0 bytes gets
**no `read` from the kernel at all**. `read_range` would have served the staged
blob quite happily; it is never asked. So the file reads as empty for as long as
the stale size stands, and "empty file" is indistinguishable from "file whose
contents were lost" to whatever is reading.

`Core::hydrate` already solved exactly this for the *restart* case — it stamps
each pending write's size onto the node as entries materialize. The protection
was simply missing on every live re-enumeration path.

**Fix:** `Core::stamp_pending_sizes` re-applies the optimistic size to a batch of
nodes, called from both arms of `ensure_children` (the DB fast path and the
network path) before the state lock is taken. It snapshots the pending map first
and returns: no site in the daemon holds `pending` and `state` at once, and this
is not the place to become the first — `hydrate` established that pattern for the
same reason.

Scoped to `ensure_children` deliberately. The other `intern` sites are
single-node and all authoritative by construction (mkdir, create, an upload that
just landed); `drain.rs`'s post-upload adoption is *supposed* to take the
server's node, and already handles the queued case through `rebaseline_pending`.

**Tests:** `pending_size_tests` in `pdfs-fuse/src/lib.rs` covers the queued file
keeping its size, a settled sibling keeping the server's, folders being left
alone, and an empty pending map changing nothing.

**Verified 2026-07-20** on the rebuilt daemon: `echo hi > f.txt && mv f.txt d/`
then an immediate `ls -l` and `cat` gives 3 bytes and `hi`, against 0 bytes and
empty output before.

---

### B10 — GLib critical when the launcher closes over an in-flight open

**Status:** Fixed (unverified)
**Found:** 2026-07-19, seen in `pdfs-prompt` output immediately after a
successful Enter-to-open while verifying B9.

```
GLib-GIO-CRITICAL: g_list_store_remove: assertion '!g_sequence_iter_is_end (it)' failed
```

**What is known:** it fires right after the `opening path=…` log line, i.e.
during `xdg_open` + `window.close()`. It is a warning, not a crash — the open
itself succeeded.

**What it is not:** the launcher's own row handling. `Section::set_rows` walks
`GtkListBox` children (`first_child`/`remove`) and touches no `GListStore`, so
the failing store belongs to GTK/libadwaita internals, most likely something
teardown-ordering related in the app/window bookkeeping as the window is closed
while a launch is still settling.

**Why it was not chased:** it appeared while verifying an unrelated fix and has
no user-visible effect. Worth revisiting if the launcher ever misbehaves on
close (a hang, a lost open, or a stale window), since an assertion firing during
teardown is exactly the shape of bug that later turns into one of those.

**Where to start:** run `pdfs-prompt` under `G_DEBUG=fatal-criticals` to turn
the warning into an abort and get a real backtrace naming the store.

**Fix.** The step it came from is gone. Since `39ab4aae` (2026-07-22) the launcher does not close its window
after an open: `Ui::dismiss` hides it, and the process stays for the next summon. Read in the code; the
critical itself was not reproduced, before or after.

---

### B9 — Enter did not open the selected result in the launcher

**Status:** Fixed (verified)
**Found:** 2026-07-19, user reported Enter doing nothing in `pdfs-prompt` while
the arrow keys and Escape worked normally.
**Where:** `crates/pdfs-gui/src/prompt.rs`, the window key controller

**Cause:** key-event *phase*, not key handling. `gtk4::Entry` — really its inner
`GtkText` — binds Return to its own `activate` and consumes it. The launcher's
`EventControllerKey` is attached to the **window** in the default **bubble**
phase, so the focused entry saw Return first and the window handler was never
reached. Escape and Up/Down worked precisely because `GtkText` has no bindings
for them and they bubbled up as intended.

That asymmetry is the tell: when some keys reach a window-level controller and
others silently don't, the ones that don't are being claimed by the focused
widget.

**Fix:** Return moved off the window controller and onto
`entry.connect_activate`. Enter while focus is in the results list was already
handled by `row_activated`, so the two together cover both focus positions.

**Rejected alternative:** setting the window controller to
`PropagationPhase::Capture`. It fixes the symptom by putting the handler ahead
of the entry — but ahead of it for *every* keystroke, not just Return, which
puts text input and IME composition behind a handler that has no business
seeing them. The narrow fix has no such blast radius.

**Verified:** live. Pressing Enter logged `opening path=…`, the daemon hydrated
the file, and `xdg_open` ran.

---

### B8 — No way to complete a CAPTCHA, so a gated sign-in is unrecoverable

**Status:** Fixed. A real CAPTCHA was solved through the browser on 2026-10-08 (#29)
**Found:** 2026-07-19, user hit `proton api error Unknown (http 422): For
security reasons, please complete CAPTCHA` and had no way to answer it.
**Where:** SDK `api.rs`/`http.rs`/`session.rs`, `pdfs-core/src/auth.rs`,
`pdfs-gui/src/app/pages/verify.rs`

**Cause:** three gaps stacked, none of which is a bug on its own.

1. `ResponseCode` had no `9001`, so the gate deserialized to `Unknown` — which
   is why the error read as an opaque failure rather than a recoverable prompt.
2. Nothing read `Details.HumanVerificationToken`, and the client never sent the
   `x-pm-human-verification-token{,-type}` headers the retry needs.
3. No UI could render Proton's hosted verification page.

**Fix:** `HumanVerification` (challenge) + `HumanVerificationCredential`
(answer) in the SDK, header plumbing on the session-less login calls, and
`ProtonApiSession::begin_verified`. `pdfs-core` promotes a solvable gate to
`Error::HumanVerificationRequired` and `auth::login_interactive` re-runs the
login with the earned token — the retry lives in core because the gated attempt
burns its SRP handshake, which no front-end should have to know. The GUI hosts
the page in a `WebKitWebView` (webkit6 0.4, pairs with the existing gtk4 0.9)
and bridges the page's `postMessage` to a script message handler.

**Deliberately not done:** `email`/`sms` verification methods (the token arrives
out of band, so the webview cannot complete them — such a gate stays a plain API
error rather than opening a page the user cannot finish), HV on *authenticated*
endpoints (only the login path is plumbed), and re-gating of the retry (a second
challenge means the token was rejected; looping would trap the user).

**Verified:** the WebKit bridge end-to-end with a throwaway probe — handler
registers, the page's `postMessage` arrives, non-completion messages are
filtered, the completion token round-trips. Unit tests cover 9001 parsing, the
challenge/`Details` shape, URL escaping, and message filtering.

**Not verified:** a real gated login against verify.proton.me. It cannot be
triggered on demand, so the exact message shape Proton's page posts is taken
from its documented contract, not observed. If verification appears to hang with
the page solved, that is the first thing to check — `extract_token` in
`verify.rs` is the single place that decides what counts as completion.

**Note:** the SDK half shipped as proton-sdk / proton-drive-rs **0.1.11**. The
workspace requirement was widened to `"0.1"` at the same time, so later 0.1.x
releases are picked up by `cargo update` without an edit here.

**A real one (2026-10-08).** In #29 Proton asked for a CAPTCHA at sign-in. The page could not open in the app on
that system, so it was solved in the browser (`auth::browser_verified`), and the sign-in went through. The page
in the app's own window has not been confirmed the same way.

---

### B7 — Renamed directory reads as missing until the entry TTL expires

**Status:** Fixed (verified 2026-07-20)
**Verified:** `mkdir "zz-b7 Old Name"` with a file inside, `mv` to a new name, then
an immediate `ls` and `cat` through the new name — both succeed with no wait. The
directory used to return ENOENT until the entry TTL expired.
**Found:** 2026-07-19, user renamed a folder on the mount with `mv`. `ls` of the
parent listed the new name, but `ls <newname>/` returned ENOENT — repeatedly, so
not a one-shot race. It self-healed on its own a few minutes later, and the
files were all intact: this is a visibility bug, not data loss.
**Where:** `crates/pdfs-fuse/src/state.rs`, `State::relocate`

**Cause:** the online rename path ended with `relocate`, which called `forget` on
the moved node. `forget` drops the node's `by_uid` mapping, so when the
invalidated parent listing re-enumerated, `intern_mem` allocated it a **fresh**
inode. But the kernel had already carried the renamed dentry over to the *old*
inode number, and it holds that dentry for the entry TTL. Every lookup, getattr
and opendir through it resolved to an inode `entries` no longer held:

    entries.get(old_ino) -> None -> ENOENT

`readdir` of the parent went the other way — it walks `children` and reports the
*new* inode — which is exactly why the directory listed fine but could not be
entered. Once the TTL expired the kernel re-looked-up the name, got the new
inode, and everything worked again.

**Fix:** `relocate` now rewrites the node in place (`rename_in_place`) and
invalidates both parents' listings, instead of forgetting it. The inode is
preserved, so the kernel's dentry stays valid and the re-enumeration reuses the
same `by_uid` slot. Both `relocate` tests now assert inode stability; that
property was untested, which is how this got through the B1 fix.

**Note:** dropping the `forget` also stops the moved node's DB row from being
deleted and re-created on every move — the row is updated instead, which is what
the B1 fix was working around from the other side.

---

### B6 — Daemon sets no file modes: `control.sock` is an unguarded authority

**Status:** Fixed (verified 2026-07-20)
**Found:** 2026-07-19, while writing the plaintext-at-rest threat model in
`docs/ARCHITECTURE.md` §8. Not from a report — from checking a claim before
asserting it in a doc. I had written "their default 0700 permissions protect
them", went to verify, and found we set no modes at all.
**Where:** `crates/pdfs-fuse/src/mount.rs` (`UnixListener::bind(control_socket)`),
`crates/pdfs-core/src/config.rs` (`create_dir_all` on state/cache dirs)

`grep -rn "set_permissions\|from_mode" crates/pdfs-core/src crates/pdfs-fuse/src`
returns exactly one hit, and it is `shell.rs` setting `0755` on a generated
script. Nothing else sets a mode. So:

- state and cache directories are created at `0777 & ~umask` — typically `0755`
- `control.sock` is bound at the same, typically `0755`

Anything that can connect to the socket drives the daemon with its authenticated
session: enumerate the tree, read file contents, upload, trash, create public
share links. No credential is required — the keyring is never consulted, because
the daemon already holds the session.

The only thing preventing this today is that `~/.cache` and `~/.local/state` are
conventionally `0700`. That is a property of the user's system, not something we
establish or check. It does not hold on a machine with a permissive umask, a
group-shared home, or a home restored from a backup that flattened modes.

**Severity:** low on a single-user desktop, real on a shared or multi-user host.
It is a privilege boundary rather than a data-at-rest issue, which is what makes
it worth more than the cache-plaintext point it was found next to.

**Fix:** `chmod 0600` on the socket immediately after `bind` (before the listener
thread starts accepting), and `0700` on the state and cache directories at
creation. Both are a few lines. Worth also asserting the socket mode in a test,
since a regression here is silent.

**Fixed 2026-07-19:** `AppDirs::ensure` now sets `0700` on the state, cache, and
config directories on *every* start (not just at creation, so an existing
permissive directory is tightened), and `config::restrict_socket` sets `0600` on
both the control socket and the tray socket immediately after `bind`. A socket
whose mode cannot be set takes the daemon down rather than serving unguarded;
the tray's is best-effort, since it only guards single-instancing. Unit tests in
`config.rs` assert both modes.

**Verified 2026-07-20** on the restarted daemon — all three directories now read
`drwx------` and both sockets `srw-------`, against `drwxr-xr-x` / `srwxr-xr-x`
before.

**Measured exposure at the time of the fix:** the directories really were
`drwxr-xr-x` and the live socket `srwxr-xr-x`, but `~/.cache` and `~/.local`
were both `0700` on this machine, so nothing was reachable in practice. The bug
was a latent dependency on those parents, not a live hole. Removing the
dependency is the point.

---

### B5 — `ls -l` costs a network round trip per file (thumbnail xattr probes)

**Status:** Fixed (verified 2026-07-20)
**Found:** 2026-07-19, investigating "`exa -l` is slow in the mounts, `exa` is fast"

#### Reproduced (2026-07-19)

All runs cold (35 s wait to clear the 30 s attr TTL). `exa` needs only `readdir`;
`exa -l` stats every entry, so the delta is per-entry metadata cost:

| mount | entries | `exa` | `exa -l` | delta per entry |
|---|---|---|---|---|
| primary `~/ProtonDrive/Installer` | 34 | 10 ms | 11 ms | **0.03 ms** |
| on-demand `~/Documents` | 45 | 27 ms | 54 ms | **0.6 ms** |
| on-demand `~/Videos/[Reaktor] FMA …` | 65 | 73 ms | 193 ms | **1.85 ms** |

#### Cause (2026-07-20): a network round trip per file per xattr name

`strace -f -T` on a cold `exa -l` of the 65-file `.mkv` directory:

```
lgetxattr(".../E01 ....mkv", "user.proton.thumbnail", NULL, 0) = -1 ENODATA <0.186435>
```

129 `lgetxattr` and 258 `llistxattr` calls for 65 entries, each `lgetxattr`
~186 ms. Three things compounded:

1. **`listxattr` advertised `user.proton.thumbnail` + `user.proton.preview` for
   every file**, regardless of whether that file could have one. An xattr-aware
   lister then asks for each advertised name — two `getxattr` per entry.
2. **`Core::thumbnail` cached only success.** `download_thumbnail` returning
   `None` — the normal answer for a `.mkv` — was never remembered, so every
   listing re-asked the API and was re-told nothing, forever.
3. **`getxattr` ran inline on fuser's dispatch loop**, not on the `Workers`
   pool. `lookup` and `readdir` had been moved off it (PERF #1.0); this one was
   missed. So each 186 ms miss stalled *every* other op on the mount, which is
   why the concurrency `exa` does have bought nothing.

**The mount-kind correlation was a red herring.** It tracks file *type*, not the
fork: `~/Videos` is `.mkv` (Proton generates no thumbnail — always a miss),
`~/ProtonDrive/Installer` is installers whose probes were already warm. The
`fork_state` theory in the previous write-up is wrong; forked and primary mounts
run the same code and neither is at fault. Worth noting as a lesson — three
measurements on different directories looked like a mount-kind effect because
nobody had varied file type independently.

#### Fix

- `listxattr` advertises the names only for `image/*` and `video/*` media types.
  `getxattr` still honours an explicit request for an unadvertised name, so
  nothing becomes unreachable. Everything else — documents, installers, archives
  — now costs zero round trips per listing.
- `Core::thumbnail` remembers misses in `no_thumbnail`, keyed `(uid, type)` and
  validated against the node's mtime exactly as the positive side is. Bounded by
  clearing at `MAX_THUMBNAIL_MISSES` (8192).
- `getxattr` hands off to `Lane::Meta`, so a miss can never block the dispatch
  loop.

A video directory still pays its misses once per revision (image/video is where
a thumbnail plausibly exists, so the probe is legitimate) — but in parallel, and
never again.

#### Verified (2026-07-20)

Cold runs (40 s wait each) on the restarted daemon:

| measurement | before | after |
|---|---|---|
| `~/Videos/…FMA…` (65 `.mkv`) cold `exa -l` | 193 ms | **14 ms** |
| `~/Documents` (45 entries) cold `exa -l` | 54 ms | **13 ms** |
| `user.proton.*` probes over the 65 `.mkv` | 130 | **0** |
| `~/Documents` probe latency, 1st listing | 124–395 ms | 124–395 ms |
| `~/Documents` probe latency, 2nd listing | 124–395 ms | **0.26–0.67 ms** |

Each part of the fix is separately visible in the traces:

- **The advertising gate.** The `.mkv` directory now issues *zero* `user.proton.*`
  probes; the only remaining `lgetxattr` is exa's own `security.selinux` at
  ~0.3 ms. Note this means Proton does **not** report those files as `video/*` —
  the gate is excluding them by media type, not because they are known to lack a
  thumbnail. A video whose media type is generic no longer advertises one even if
  it has it; `getxattr` still serves an explicit request, so it stays reachable.
  Worth revisiting if thumbnails ever go missing in a file manager.
- **The negative cache.** `~/Documents` holds 10 `.png` files, correctly still
  advertised, so it probes 20 times on both passes — but the second pass answers
  in 0.26–0.67 ms instead of going to the wire. That is the whole point: the
  probes that are legitimate stop being expensive after the first.
- **The worker handoff.** Pass 1 on `~/Documents` shows interleaved
  `<... lgetxattr resumed>` lines across several tids, i.e. the misses now
  overlap instead of serializing behind the dispatch loop.

#### Secondary finding (still open): `lookup` is O(n) per name

**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `serve_lookup`

`serve_lookup` linear-scans the parent's children comparing names, and with no
`readdirplus` that is one `lookup` per child — O(n²) name comparisons under the
global state lock for a listing.

Real, but **not** what made this slow: it costs the same on both mount kinds and
at 65 entries a linear scan is nanoseconds against a 186 ms round trip. Two
candidate optimizations were considered and deliberately *not* applied, and that
judgement still holds now the real cause is known:

- **Per-directory `name -> ino` map.** A second structure that must stay in sync
  with `children` — the two-halves-of-one-cache shape that caused B1 and B4.
- **`readdirplus`** (`fuser` 0.17 supports it; we return `ENOSYS`). The right
  shape long-term, but it is a rewrite of the directory-read path and it would
  have hidden this bug rather than explained it.

#### Measurement notes for next time

- Cold requires a 35 s wait per run (30 s attr TTL). Warm runs show ~6 ms
  regardless and prove nothing.
- `strace -c` on `exa` **needs `-f`** — exa is multithreaded, and without it the
  trace captures only main-thread startup (3 `statx` calls, no `getdents`).
- `-T` (per-call durations) is what cracked this; `-c` summaries attribute time
  across threads in a way that hid the 186 ms constant.

---

### B4 — `invalidate_listing` silently skipped non-resident folders

**Status:** Fixed (verified 2026-07-20, via B1's repro — the FUSE rename path that
depends on this helper now behaves correctly end to end)
**Found:** 2026-07-19, reviewing the B1 fix
**Where:** `crates/pdfs-fuse/src/state.rs:257`

```rust
if self.children.remove(&ino).is_none() {
    return;              // never clears the DB `listed` flag
}
```

The early return assumed "not in the hot cache ⇒ nothing to invalidate", which
stopped being true once listings became DB-backed. A folder trimmed from the
in-memory map but still `listed = 1` in the DB could not be invalidated at all —
callers thought they had dropped the listing, and `ensure_children` would happily
rebuild the stale one.

**Fix:** drop the early return; always clear the flag. Costs one redundant
`UPDATE` when nothing was cached.

`Core::refresh_dir` had been hand-rolling a workaround for exactly this (clearing
the DB flag itself, then reaching into `state.children` directly, with a comment
explaining why it couldn't use the helper). It now just calls
`invalidate_listing`. **Behaviour change worth knowing:** `refresh_dir` used to
propagate a DB write failure to the caller of `CtlRequest::Refresh`; it now warns
and reports success, matching every other invalidation site.

**Test:** `a_deleted_child_leaves_a_listed_parent_serving_a_stale_listing` in
`pdfs-core/src/db/tests.rs` pins the B1/B4 mechanism at the DB layer — a deleted
child plus a still-`listed` parent yields a listing that silently omits it.

---

### B3 — ~~Activity log timestamps written in seconds, read as milliseconds~~

**Status:** Not a bug — investigator error, kept as a record
**Found / retracted:** 2026-07-19

Originally filed because every activity row rendered as `1970-01-21 …`. That was
an artifact of the ad-hoc debugging query, which divided by 1000; the code never
does. Seconds are consistent end to end:

- writer — `log_activity` uses `now_secs()` (`pdfs-fuse/src/lib.rs`)
- schema / `activity_list` — pass the value through untouched
- reader — `activity_time` calls `glib::DateTime::from_unix_local(secs)`

The correct manual query, for next time:

```sql
select datetime(time,'unixepoch','localtime'), kind, target, detail, ok
from activity order by time desc limit 40;
```

Worth noting because the bad query is what made the activity log look empty
around the reported `mv` — which is evidence B2 leans on. That absence has since
been re-checked with correct scaling and it does hold: no row at 15:58.

---

### B2 — The reported .mkv went to trash, the repro vanished entirely

**Status:** Closed (2026-12-16). The trash cannot be attributed without the activity rows and the
database of 2026-07-19, which the next step below needs. What could be fixed is: `trash_child` now
writes an activity row, as the other trash paths for files on the mount do (the control socket's
`Delete`, the drain's queued trash, the conflict sweep). A file trashed from the mount again leaves
a trace, and that is a new entry. Originally: Partly resolved — `mv` exonerated; trash origin still
unattributed.
**Found:** 2026-07-19, while chasing B1

#### What was settled (2026-07-19)

**`mv` never trashes.** Three repros on the mount, all with the old (pre-B1-fix)
daemon:

| repro | node state | destination | result |
|---|---|---|---|
| `zz-claude-repro-src.txt` | create still queued | fresh folder | vanished, **not** trashed |
| `zz-b2-settled.txt` | settled, real uid, landed | listed folder | vanished, **not** trashed |
| `zz-b3 Movie Title.mkv` | settled | folder named as the file's stem (the user's exact shape) | vanished, **not** trashed |

So B1 fully explains the *disappearance*, and nothing in the rename path
trashes. The `.mkv` reaching the trash has a different cause.

**The listing the user acted on was almost certainly stale.** B1/B4 make stale
listings *persistent* — `listed = 1` lives in the DB and survives restarts — so
`ls` showing the file at 15:57 is not evidence it still existed remotely. This
is the most likely reading: it had been trashed earlier and the mount kept
showing it.

**Ruled out:**

- *Sync engine.* `reconcile_folder` gates on `mode == "mirror"`; `~/Videos` was
  `ondemand` from 15:39:27. All three sync trash sites log, and no such rows exist.
- *Log pruning hiding the evidence.* `ACTIVITY_KEEP = 2000`; the table is at the
  cap but its oldest row is Jul 17 18:03, so the whole window is covered. The
  `.mkv`'s uid appears exactly once — an `Upload` at 06:07:56 — and never again.
- *Conflict machinery.* `keep_as_conflict_copy` uploads a new file under an
  alternate name; it never trashes the original.
- *Eviction through the mount.* Was the best theory: `mirror→ondemand` calls
  `evict_dir_contents`, which would issue one `unlink(2)` per file, and FUSE
  `unlink` trashes remotely. But `apply_sync_folder_mode` evicts **before**
  `spawn_ondemand_mount`, so the deletes hit the plain local directory. Dead.
- *Control-socket delete.* `CtlRequest::Delete` logs on both success and failure.

**What remains:** `trash_child` (backing FUSE `unlink`/`rmdir`) was the only
trash path that wrote no activity row — so an ordinary `rm` on the mount, at any
point after 15:39:27 when `~/Videos` became a FUSE mount, would produce exactly
what we see and leave no trace. Note there is also a *trashed folder* of the same
name (`Evangelion 1.11 - You Are (Not) Alone`, `is_dir=1`, content mtime
04:57:50), which suggests this mkdir-and-move dance had been attempted earlier —
plausibly followed by a manual cleanup while B1 was making files appear to vanish.

That is a hypothesis, not a finding. It is not provable from the evidence that
survives.

#### Fix applied

`trash_child` now logs to the activity feed on both success (`"trashed from the
mount"`) and failure, matching every other trash site. The next occurrence will
be attributable — which is the part that actually mattered here.

#### If it recurs

The activity log is now the first place to look. `trash` rows carry no
trashed-at timestamp (the `mtime` column is the node's *content* mtime — for the
`.mkv` it read 06:07:56, matching its upload, not its deletion), so the activity
feed is the only ordering evidence there is.

Two different endings for what looked like the same operation, so B1 may not be
the whole story:

- User's `Evangelion 1.11 - You Are (Not) Alone.mkv` → **trash**, full size
  (1768670449) intact, recoverable via `pdfs restore`.
- Clean repro (`zz-claude-repro-src.txt`) → **gone entirely**. Not in trash, no
  `nodes` row, nothing in the search index.

B1 explains the second. It does not explain a node reaching the trash — nothing
in the FUSE `rename` path calls `trash_nodes`.

Leading theory: the trash came from the sync-conflict machinery, which *is*
logged (`ActivityKind::Trash` rows exist with `(sync-conflict <ts>)` details).
The `~/Videos` folder is registered as a sync folder in `ondemand` mode, and had
just been switched to `ondemand` shortly before. `reconcile_folder` gates on
`mode == "mirror"`, so it should have been inert — worth confirming that gate
actually held, and that no pass was already in flight across the switch.

Note the file was a **conflict-copy sibling** of two files already carrying
`-003` / `-004` suffixes, so the conflict path had definitely been active in that
directory.

**Next step:** find the trash event's origin. The activity log had no row at the
15:58 mv, which points away from a logged (control-socket / sync) path — but the
timestamp bug in B3 made that table hard to read, so re-check with correct
scaling before trusting the absence.

---

### B1 — FUSE rename loses the file (data loss)

**Status:** Fixed (verified 2026-07-20)
**Found:** 2026-07-19, user reported `mv file.mkv dir/` on the mount deleted the file
**Verified:** the exact repro below on the new daemon — `mv` returns 0, the file is
present in the destination listing and reads back its content. Previously it was in
neither directory.
**Where:** `crates/pdfs-fuse/src/filesystem.rs`, `Filesystem::rename`

`rename` ended with:

```rust
st.forget(&uid);
st.children.remove(&newparent);   // memory only
```

`forget()` deletes the node's **DB row** (`db.delete_node`). `children.remove()`
only drops the **in-memory** listing, leaving `nodes.listed = 1` on the
destination folder. The next `ls` goes through `ensure_children`, which takes the
DB fast path (`children_if_listed`, lib.rs:722) and rebuilds the destination from
the database — where the node no longer has a row.

Net effect: file gone from the source, absent from the destination, and
`rename(2)` returned **0**. Silent loss with a success code.

**Severity is worse than "stale cache":** `listed` is a **DB** column, so the bad
state survives a daemon restart. Nothing clears it on its own — the affected
folder keeps serving the listing that omits the file indefinitely, until an event
invalidation or a manual refresh happens to hit it. Confirmed on the repro
folders, which still read `listed=1` with no child rows minutes later.

The data itself is believed intact server-side (the move succeeded; only the
local view is wrong), but that was **not** verifiable without a daemon restart —
see the status line.

Also hits plain in-place renames (`mv a.txt b.txt`), same mechanism — the parent
is both source and destination there.

The control-socket `Core::move_to` path was always correct; it used
`invalidate_listing`, which clears the DB flag as well. The FUSE path didn't.

**Fix:** use the same helper.

```rust
st.forget(&uid);
st.invalidate_listing(newparent);
```

**Repro:**

```
cd <mount> && mkdir d && echo hi > f.txt && mv f.txt d/
# renameat2(...) = 0, but f.txt is in neither directory,
# not in trash, and absent from the `nodes` table
```

**Note on `invalidate_listing`:** it early-returns when the folder isn't in the
in-memory `children` map, so it won't clear a stale DB `listed` flag in that
case. Safe on this path (both `lookup_child` and the explicit
`ensure_children(newparent)` guarantee the listing is resident), but it's a sharp
edge for other callers. See B4.

---

## Acceptance harness findings

Defects in `scripts/fuse-acceptance.py` itself, not in the client. Numbered separately.

### T5 — Baseline warnings counted cache drops as Drive calls

**Status:** Fixed (2027-01-01)
**Found:** the run on `195e1317`, which warned about 13 cases against the 4.4.3 run
**Where:** `crates/pdfs-acceptance/src/metrics.rs`

**Cause.** The total of Drive calls included `invalidate_caches_for_event`, which never leaves the machine and runs once
for every event of the cases before. The report also did not say how fast Drive answered: small reads took 112 ms on
average and 282 ms in the 4.4.3 run, so its faster cases said nothing about the version.

**Fix.** The total and the comparison leave that call out, also for older reports. The comparison shows how long a small
read took in both runs.

---

### T1 — Managed acceptance raced daemon startup

**Status:** Fixed (2026-07-22)
**Found:** repeated install/restart/acceptance loop
**Where:** `scripts/fuse-acceptance.py`, managed setup

**Repro:** Run `systemctl --user restart proton-drive.service` and immediately
start `--managed-live`. The offline reference completed before the daemon had
recreated its control socket, so the first `pdfs --json sync list` failed with
`ENOENT` and setup aborted.

**Fix:** Managed validation polls the supported `sync list` API until the daemon
is ready or `PDFS_ACCEPTANCE_SYNC_TIMEOUT` expires. This is tracked as a test
harness defect rather than an application bug.

---

### T2 — Acceptance cleanup raced queued namespace replay

**Status:** Fixed (2026-07-22)
**Found:** managed on-demand/on-demand matrix after every functional test passed
**Where:** `scripts/fuse-acceptance.py`, per-contract cleanup

**Repro:** A combined move+rename was correctly accepted into the durable queue.
Cleanup started recursively deleting its test tree while the rename drain was
still landing. The moved entry appeared in `dir-b` after `rmtree` enumerated it
but before `rmdir(dir-b)`, producing `ENOTEMPTY`.

**Fix:** Before cleanup, poll `pdfs --json status` until both pending counters
are zero. Retry `rmtree` only for `ENOTEMPTY` inside the uniquely owned test
root, then wait for the queued deletions before changing modes. Other errors are
still immediate failures.

---

### T3 — Mode-matrix preservation check raced mirror restoration

**Status:** Fixed (2026-07-22)
**Found:** managed on-demand/on-demand → on-demand/mirror transition
**Where:** `scripts/fuse-acceptance.py`, managed mode switching

**Repro:** Switch a populated managed folder from `ondemand` to `mirror`, wait
until `sync list` reports mirror/idle, and immediately read a preservation file.
The file can still be absent even though the subsequent restore pass downloads
it correctly.

**Cause:** The application commits the new mode before scheduling reconciliation
and leaves the previous idle state and sync timestamp in the row. Those values
describe the completed on-demand state, not a completed mirror restoration.

**Fix:** The harness records every transition to mirror and explicitly requests
and waits for a newer completed sync pass before validating local bytes. This is
tracked as a harness synchronization defect; transient absence before that pass
is expected asynchronous behavior, not data loss.

---

### T4 — Successful managed cleanup left its own sentinel behind

**Status:** Fixed (2026-07-22)
**Found:** second consecutive managed acceptance run
**Where:** `scripts/fuse-acceptance.py`, managed cleanup

**Repro:** Complete the mode matrix in mirror/mirror, then immediately start a
new managed run. Registration cleanup removed the sync-folder records and remote
test folders, but the next run's empty-directory precheck found the harness's
128 KiB preservation sentinel in each local directory.

**Cause:** Removing a mirror registration intentionally preserves the local
copy. The harness treated unregistering as if it also emptied local storage.

**Fix:** After successful unregister, cleanup deletes only the sentinel whose
contents match the per-run bytes generated by this harness. Unknown files remain
untouched and continue to fail the strict precheck.
