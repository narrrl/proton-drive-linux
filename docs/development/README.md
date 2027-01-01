# Development guide

How to build, run, debug and release the client from source. Read
[CONTRIBUTING.md](../../CONTRIBUTING.md) for the review rules and [Architecture](architecture.md)
for how the pieces fit together.

- [Setup](#setup)
- [Repository layout](#repository-layout)
- [Running from source](#running-from-source)
- [Quality gates](#quality-gates)
- [Debugging](#debugging)
- [Common changes](#common-changes)
- [Releasing](#releasing)

## Setup

You need Rust 1.99 or newer and the native development packages listed under
[Build dependencies](../guide/install.md#build-dependencies) for your distribution. Then:

```bash
git clone https://github.com/narrrl/proton-drive-linux.git
cd proton-drive-linux
cargo build --workspace
```

The GUI builds against libadwaita 1.5, the version in Ubuntu 24.04, and uses newer widgets at run
time when the installed library has them (`crates/pdfs-gui/src/compat.rs`).

## Repository layout

| Path | Contents |
|---|---|
| `crates/pdfs-core` | Shared library: authentication and keyring (`auth`), configuration (`config`), control protocol (`control`), search scoring, sync ignore rules, machine profile |
| `crates/pdfs-store` | SQLite schema and queries (`db/`), content cache (`cache`) |
| `crates/pdfs-drive` | The calls to Drive behind a trait (`DriveApi`), and the in-memory Drive of the simulations (`sim/`) |
| `crates/pdfs-vfs` | The mounted files without a kernel adapter: the tree, open files, reads, writes and the queue's rules |
| `crates/pdfs-sync` | The engine for mirrored folders: walks, planner, passes |
| `crates/pdfs-sched` | Admission of background work |
| `crates/pdfs-daemon` | Puts the daemon together: session, mount and restart loop |
| `crates/pdfs-fuse` | The daemon: FUSE handlers (`filesystem`), the tree (`state`), reads (`reads`), the queue and the drain (`queue`, `drain`, `upload`), link state (`link`), synced folders (`sync`), moves between locations (`relocate`), remote events (`background`), push events (`events`), control handlers (`control`), photos, devices, the supervisor, and the simulation tests (`sim/`) |
| `crates/pdfs-cli` | The `pdfs` binary |
| `crates/pdfs-gui` | `pdfs-app`, `pdfs-tray` and `pdfs-prompt`. Pages in `src/app/pages/`, shared widgets in `src/app/widgets/`, CSS and icons in `resources/` |
| `crates/pdfs-acceptance` | The [acceptance suite](testing.md#acceptance-suite) |
| `po/` | Translation template, catalogs and the scripts that maintain them |
| `packaging/` | systemd unit, desktop files, icon, PKGBUILD, RPM spec, and the AUR, COPR, apt, `.deb`, Nix, AppImage and tarball recipes |
| `scripts/` | FUSE acceptance suite, map-data generators, the wiki publisher |
| `docs/` | This documentation |

The GUI talks to the daemon only through the control socket. Anything a front end needs that the
daemon does not offer yet is a new request in `pdfs_core::control`, not a database read.

## Running from source

The packaged service and a daemon run from source cannot share the same state directory. Stop the
service before you run your own build:

```bash
systemctl --user stop proton-drive.service
RUST_LOG=pdfs_fuse=debug,info cargo run -p pdfs-cli -- daemon
```

In another terminal:

```bash
cargo run -p pdfs-cli -- status
po/build.sh target/locale                               # compile translations once
PDFS_LOCALEDIR=target/locale cargo run -p pdfs-gui --bin pdfs-app
cargo run -p pdfs-gui --bin pdfs-tray
cargo run -p pdfs-gui --bin pdfs-prompt -- --fzf
```

To keep the systemd unit but point it at your build, see
[Installation](../guide/install.md#using-a-binary-outside-usrbin).

> [!CAUTION]
> Develop against a test account. The acceptance suite and a buggy daemon can delete or rewrite
> files in Proton Drive.

> [!TIP]
> A daemon stopped in a debugger or deadlocked freezes every process that touches the mount,
> including your shell if its prompt reads the current directory. Keep your shell outside
> `~/ProtonDrive`, prefix commands that touch it with `timeout`, and unmount a dead mount with
> `fusermount3 -uz ~/ProtonDrive`.

## Quality gates

CI (`.github/workflows/ci.yml`) runs these on every push to `main` and every pull request. Run them before you
push:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
scripts/fuse-acceptance.sh --offline-only
```

For changes to the FUSE layer, the queue or the sync engine, also run the
[simulation runs](testing.md#simulation-runs), which CI also runs for every pull request, and the
[acceptance suite](testing.md#acceptance-suite) on a test account.

For changes to GUI strings, check that every catalog is complete:

```bash
for l in $(cat po/LINGUAS); do msgfmt --check --statistics -o /dev/null po/$l.po; done
```

## Debugging

| Tool | Use |
|---|---|
| `RUST_LOG` | Log filter for every binary, for example `RUST_LOG=pdfs_fuse::sync=trace,info` |
| `pdfs diagnose` | Static checks: directories, FUSE, keyring, socket, database integrity. Works without the daemon. When the daemon does not answer, also traces which account and address keys open (`pdfs_core::keycheck`) |
| `pdfs diagnostics` | Live state of a running daemon: each worker's current job and its age, queue depth, control requests in flight, memory |
| `pdfs cache inspect --deep` | Database size, row counts and SQLite `integrity_check` |
| `pdfs --json …` | Raw protocol payloads for query commands |
| `GTK_DEBUG=interactive` | The GTK inspector for `pdfs-app` |
| `PDFS_STAND_IN_WIDGETS=1` | Force the libadwaita 1.5 fallback widgets on a newer system |
| `G_DEBUG=fatal-criticals` | Turn GLib criticals into crashes to get a backtrace |

The databases are ordinary SQLite files. Open a copy, not the live file:

```bash
cp ~/.local/state/proton-drive-linux/cache.db /tmp/cache.db
sqlite3 /tmp/cache.db '.tables'
```

## Common changes

**A new control request.** Add the variant to `Request` (and a `Response` if it returns data) in
`crates/pdfs-core/src/control.rs`, handle it in `crates/pdfs-fuse/src/control.rs`, and list the
`Topic`s it changes in the same file so subscribed front ends refresh. A daemon from the previous
release may still be running when a new front end starts, so treat an error reply to a new
request as "not supported".

**A schema change.** Migrations are forward-only. Add a new step to
`crates/pdfs-store/src/db/migrations.rs` and bump `SCHEMA_VERSION`; never edit a shipped step. Add
a test in `crates/pdfs-store/src/db/tests.rs` that migrates from the previous version.

**A GUI string.** Wrap it in the helpers from `crates/pdfs-gui/src/i18n.rs`, add any new source
file to `po/POTFILES.in`, run `po/update.sh`, and translate the new entries in every catalog. See
[Translating](translating.md). The CLI and daemon messages stay in English.

**A setting.** Add the field to `AppConfig` in `crates/pdfs-core/src/config.rs` with
`#[serde(default)]`, so older files still load, and document it in
[Configuration](../reference/configuration.md).

**A bug fix.** Add or update the entry in [`docs/bugs/`](../bugs) and its row in
[BUGS.md](../BUGS.md#adding-an-entry), cover the fix with a
unit test, a simulation scenario or a `regression B<n>` acceptance case, and cite the entry in the
code as `docs/BUGS.md B<n>`. Do not cite planning notes that are not in the repository.

**A user-visible change.** Update the matching page (a page of the guide, the CLI reference,
configuration) and the `[Unreleased]` section of [CHANGELOG.md](../CHANGELOG.md). Link between pages
with relative links such as `[Conflicts](../guide/synced-folders.md#conflicts)`, and show screenshots from
`images/` with `../../images/<name>.png`. [`docs/README.md`](../README.md) lists every page.

**The wiki.** `docs/` is the source of the [GitHub wiki](https://github.com/narrrl/proton-drive-linux/wiki).
`scripts/publish-wiki.sh` turns each page listed in its `SECTIONS` into a wiki page, rewrites the
links, copies the images and writes the sidebar. `docs/README.md` becomes the wiki's Home.
`BUGS.md`, `CHANGELOG.md` and the folders `bugs/` and `changelog/` stay out of it; the wiki links to
them on GitHub.

- `scripts/publish-wiki.sh --check` checks every link and heading anchor in `docs/`, `README.md`,
  `CONTRIBUTING.md` and `SECURITY.md`. It fails on a page in `docs/` that is not in `SECTIONS`
  or `EXCLUDED`. `.github/workflows/wiki.yml` runs it for every change to the documentation.
- Each release publishes the wiki from the tag. Run the **Wiki** workflow from the Actions tab to
  publish `main` in between, for example after fixing a mistake.
- `scripts/publish-wiki.sh [WORKDIR]` builds and commits the wiki in a local clone without
  pushing, so you can look at the result first. `--push` pushes it.

Never edit the wiki in the browser: the next publish replaces every page.

**Screenshots.** The pictures in `images/` (except the cover) are taken by a script, from an
invented account, so they never show anyone's files:

```bash
scripts/screenshots.sh                                      # all of them, into images/
scripts/screenshots.sh --only photos,files                  # just these
scripts/screenshots.sh --debug --skip-build                  # reuse already-built debug binaries
scripts/screenshots.sh --light --size 560x900                 # the light theme, in a narrow window
scripts/screenshots.sh --website ../proton-drive-linux-website   # and copy them to the website
```

It builds the app and runs it against `crates/pdfs-core/examples/demo_daemon.rs`, a stand-in
daemon that answers the control socket with made-up files, photos, places, computers and history.
The app runs in a headless `cage` compositor with its own HOME, XDG directories, session bus and
keyring, so nothing touches your account, your keyring or a running service. It needs `cage`,
`grim`, `wlr-randr`, ImageMagick, `dbus-run-session` and `gnome-keyring-daemon`, plus `wtype` for
the launcher's query, and `fzf` and `alacritty` for its fzf variant. The demo photos come from
[picsum.photos](https://picsum.photos) (Unsplash licence) on the first run and are cached in
`~/.cache/pdfs-screenshots`. Dates are relative to the day you run it.

Retake them before a release, and look at each one before committing. A page that grew new data
needs a matching answer in the demo daemon; the requests it has no answer for are logged in
`demo_daemon.log` (keep it with `--keep`). The demo daemon is built with every `cargo test` and
`cargo clippy --all-targets`, so a change to the control protocol that breaks it fails CI.

## Releasing

### When

A release comes about every two weeks, not after each fix. Changes gather on `main` under
`[Unreleased]` in the changelog, and in the milestone of the next version.

1. **Plan.** The milestone holds what the next version is to have. What is not ready in time moves to the
   next one, and the release does not wait for it.
2. **Freeze.** Two days before the release, only fixes for what the tests find are merged.
3. **Test.** Work through [Before a release](testing.md#before-a-release) on the frozen `main`.
4. **Release.** Tag it, close the milestone and open the next one.

A release has a new minor version when it adds something, and a new patch version when it only fixes.

A fix is released on its own, between two releases, only when the released version

- loses or damages files,
- has a security hole that can be used,
- does not start, sign in or mount for many users, or
- cannot be installed or updated.

Such a release holds that fix and nothing else: branch from the last tag, and merge the branch back into
`main`. A fix for a rare case that needs several failures at once waits for the next release, also when
files are at stake.

### How

Releases are cut from `main` by pushing a `v*` tag. `.github/workflows/release.yml` then:

1. checks that the tag, the workspace version in `Cargo.toml`, `pkgver` in
   `packaging/PKGBUILD` and the default version in `packaging/proton-drive-linux.spec` agree;
2. runs the quality gates, with the check of `deny.toml` for known vulnerabilities and licenses;
3. builds the release binaries and packages a `.tar.gz`, a `.deb`, a GPG-signed `.rpm` and a
   `.tar.xz` of the vendored crates, and builds the Nix flake at the tag, which is what a flake
   input pinned to `vX.Y.Z` gets, and pushes it to the `proton-drive-linux` Cachix cache (secret
   `CACHIX_AUTH_TOKEN`);
4. adds an SBOM and `SHA256SUMS`, attests where the files were built, and publishes them as a GitHub
   release, with the version's section of `docs/CHANGELOG.md` as the notes;
5. downloads the published release, verifies every file and installs the `.deb` in a clean Ubuntu.
   The AUR and COPR packages wait for this;
6. calls `.github/workflows/aur.yml`, which updates and pushes the AUR recipes and commits them
   back to `main`;
7. calls `.github/workflows/copr.yml`, which builds the release in the
   [COPR repository](../../packaging/copr/README.md) (secret `COPR_CONFIG`);
8. calls `.github/workflows/wiki.yml`, which publishes `docs/` at the tag to the wiki;
9. publishes the Flatpak repository on GitHub Pages ([Flatpak](../../packaging/flatpak/README.md)), once an
   install from it has been updated in a test.

Steps 4 and 5 are shared by the apps of the suite and live in
[proton-rs](https://github.com/narrrl/proton-rs/tree/main/.github/actions). `release.yml` pins a commit
of them, and every other third-party action too. Dependabot proposes newer actions once a month.

The key in the secret `GPG_PRIVATE_KEY` signs the `.rpm`, the Flatpak and the apt repository, which the release also
holds. The `.deb` installs its public half, so an install that gets no newer `.deb` before the key
expires cannot update through apt any more. `packaging/apt/check-key.sh` therefore stops a release when
the key has less than a year left. Extend it with `gpg --quick-set-expire <fingerprint> 5y`, and put the
new `gpg --armor --export-secret-keys <fingerprint>` in the secret.

To prepare a release:

```bash
scripts/prepare-release.sh X.Y.Z
```

It puts the version in `Cargo.toml`, the lock file, `packaging/PKGBUILD`, `packaging/proton-drive-linux.spec`, `po/pdfs.pot`
and the pinned flake URL in `docs/guide/install.md`, and moves the [Unreleased] notes in `docs/CHANGELOG.md` under it. Then it prints
the commands that commit, tag and push.

The rest runs by itself, given what only the owner of the project can set up:

| For | Set up once |
|---|---|
| Fedora and openSUSE | The secret `COPR_CONFIG`, renewed every 180 days, and the chroots listed in the [COPR notes](../../packaging/copr/README.md#project-settings), for `x86_64` and `aarch64` |
| Debian and Ubuntu (apt), and the signed `.rpm` | The secrets `GPG_PRIVATE_KEY`, `GPG_PASSPHRASE` and `GPG_KEY_NAME` in the environment `rpm signing` |
| Arch Linux (AUR) | The secret `AUR_SSH_PRIVATE_KEY` |
| NixOS | The secret `CACHIX_AUTH_TOKEN` |
| Flatpak | GitHub Pages with GitHub Actions as its source, and the tag pattern `v*` in the environment `github-pages`. It is signed with the key of the `.rpm` |

Before a release, work through [Before a release](testing.md#before-a-release). Open
release-assurance items are listed in [Roadmap](roadmap.md#release-assurance).
