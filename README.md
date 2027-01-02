<div align="center">

<a href="images/logo.svg"><img src="images/logo.svg" alt="Proton Drive for Linux icon" width="128" height="128"></a>

# Proton Drive for Linux

**An unofficial Proton Drive client for the Linux desktop.** Your files as a folder that downloads on demand, synced
local folders, Photos, sharing, and a native GTK4 app with tray and search launcher, plus a
scriptable CLI.

**[proton-drive.narl.io](https://proton-drive.narl.io)**

[![CI](https://github.com/narrrl/proton-drive-linux/actions/workflows/ci.yml/badge.svg)](https://github.com/narrrl/proton-drive-linux/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/narrrl/proton-drive-linux?sort=semver)](https://github.com/narrrl/proton-drive-linux/releases/latest)
[![AUR](https://img.shields.io/aur/version/proton-drive-for-linux)](https://aur.archlinux.org/packages/proton-drive-for-linux)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.99+](https://img.shields.io/badge/rust-1.99%2B-orange.svg)](https://www.rust-lang.org)
[![Buy me a coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/narl)

<img src="images/files.png" alt="My files in the Proton Drive app" width="820">

</div>

> [!IMPORTANT]
> This is an **unofficial**, community-built client. It is not affiliated with, endorsed by, or
> supported by Proton AG. "Proton" and "Proton Drive" are trademarks of Proton AG, used here only
> to describe what the software talks to. Try it with data you have another copy of first, and
> read [what survives a lost machine](docs/guide/recovery.md) before you rely on it.

## Features

**Files**

- **Your Drive as a folder.** `~/ProtonDrive` works with every program. Files download when they
  are opened, a block at a time, so a video starts playing and a large archive can be read
  without fetching all of it.
- **Available offline.** Keep chosen files and folders fully downloaded; everything else is
  cached within a size limit you set.
- **Synced folders.** Back up folders such as `~/Documents` under your computer in Proton Drive,
  as a full two-way copy or online only. Gitignore-style `.pdfsignore` rules, conflict copies
  instead of overwrites, pause and bandwidth limits.
- **Works at local speed.** Making, renaming and deleting files and folders returns at once, online
  or offline. Changes are staged on disk and queued before they are acknowledged, so they survive
  a lost connection, a crash or a reboot and reach Drive when they can.

**Desktop app**

- **Browse** My files, Shared with me, Shared by me, Computers and Trash, with thumbnails
  (including camera RAW), drag and drop, details and **version history**.
- **Photos.** Timeline with favorites, albums, and Places on a map; RAW+JPEG pairs shown as one
  photo; duplicate finder; slideshow; **import from Google Photos** (Takeout).
- **Sharing.** Invite people as viewer, editor or admin, create public links with password and
  expiry, accept invitations.
- **Sync overview.** What is uploading, what is waiting, what failed and why, and a history of
  what happened. A change Drive refuses (storage full, access taken away) shows at once, on the
  file too, and can be exported or discarded.
- **Tray icon** with status, pause and quick actions, and a **search launcher** (`pdfs-prompt`)
  that searches Proton Drive and your home folder together, as its own window, through fuzzel,
  rofi or wofi, or live in `fzf`.
- **Restore a computer.** Continue a backup on a new machine and bring its folders back in one
  step.
- **Sign-in** with two-factor authentication and CAPTCHA; the session is kept in the system
  keyring.
- Available in English, German, Spanish, French, Italian, Dutch, Polish and Brazilian
  Portuguese.

**Command line**

- More than 60 `pdfs` commands cover files, sync, sharing, Photos, Trash, versions and diagnostics.
  Query commands print JSON with `--json`.

## Install

| Distribution | Package |
|---|---|
| Fedora 44 or newer | [`narl-rs/proton-drive-linux`](https://copr.fedorainfracloud.org/coprs/narl-rs/proton-drive-linux/) in COPR, updated with `dnf upgrade` |
| Arch Linux | [`proton-drive-for-linux`](https://aur.archlinux.org/packages/proton-drive-for-linux) (also `-bin` and `-git`) in the AUR |
| Debian, Ubuntu 24.04 or newer | `.deb` from the [latest release](https://github.com/narrrl/proton-drive-linux/releases/latest), installed once and updated with `apt upgrade` |
| openSUSE Tumbleweed and Leap 16 | The same COPR repository: see [Installation → openSUSE](docs/guide/install.md#opensuse-tumbleweed-and-leap-16) |
| NixOS | The flake in this repository: see [Installation → NixOS](docs/guide/install.md#nixos-flake) |
| Fedora Atomic (Silverblue, Kinoite, Bazzite, Bluefin) | A home-directory tarball or a COPR package layered with `rpm-ostree`. See [Installation → Fedora Atomic](docs/guide/install.md#fedora-atomic-silverblue-kinoite-bazzite-bluefin) |
| Anything else, immutable ones included | `.tar.gz` from the [latest release](https://github.com/narrrl/proton-drive-linux/releases/latest), installed into your home folder by its `install.sh`: see [Installation → Other distributions](docs/guide/install.md#other-distributions), or [build from source](docs/guide/install.md#build-from-source) |

**Fedora**

```bash
sudo dnf copr enable narl-rs/proton-drive-linux
sudo dnf install proton-drive-linux
```

**Arch Linux**

```bash
paru -S proton-drive-for-linux
```

**Debian and Ubuntu:** download the `.deb` from the
[latest release](https://github.com/narrrl/proton-drive-linux/releases/latest), then:

```bash
sudo apt install ./proton-drive-linux_*_amd64.deb   # _arm64.deb on ARM
```

Release packages are for x86_64 and ARM64. There is also an
[AppImage](docs/guide/install.md#appimage).

Then open **Proton Drive** from your applications menu and sign in. The app starts the background
service, and your files appear in `~/ProtonDrive`.

Signing in from a terminal instead? `pdfs login` stores the session but does not start the
service. Enable it once:

```bash
pdfs login
systemctl --user enable --now proton-drive.service
pdfs status
```

New to the client? [Getting started](docs/guide/getting-started.md) walks through the first steps.
[Installation](docs/guide/install.md) has the optional extras (tray on GNOME, RAW and video
thumbnails), updating, headless use and uninstalling.

### The Axion build

The packages above are Proton apps and sign in to Proton only. To use the client with
[Axion](https://github.com/narrrl/axion/blob/main/docs/AXION.md), a self-hosted
server that speaks the Proton Drive API and is not affiliated with Proton, install
`axion-drive-linux` from [narrrl/axion-drive-linux](https://github.com/narrrl/axion-drive-linux):
its releases have a `.tar.gz`, `.deb`, `.rpm` and AppImage, and on Arch Linux there is
[`axion-drive-linux-bin`](https://aur.archlinux.org/packages/axion-drive-linux-bin). It installs the
same programs as the Proton packages, so a system has one or the other. Or build it here with the
`axion` feature:

```bash
cargo build --release --locked --features pdfs-cli/axion,pdfs-gui/axion
```

It adds **Advanced → Server address** to the login page and `pdfs login --server <url>`. Sessions
it makes on an Axion server are refused by the Proton build.

## Documentation

The documentation is in [`docs/`](docs/README.md) and on the
[wiki](https://github.com/narrrl/proton-drive-linux/wiki).

| | |
|---|---|
| [Getting started](docs/guide/getting-started.md) | From installing to your first synced folder |
| [Guide](docs/README.md#guide) | Files, synced folders, photos, sharing, computers, the launcher and tray |
| [FAQ](docs/guide/faq.md) | Short answers to common questions |
| [Command-line reference](docs/reference/cli.md) | Every `pdfs` command, Tab completion and scripting with `--json` |
| [Configuration](docs/reference/configuration.md) | `config.json`, file locations, environment variables, the service |
| [Troubleshooting](docs/guide/troubleshooting.md) | Diagnosing problems and fixing common ones |
| [Recovering on a new computer](docs/guide/recovery.md) | Getting your synced folders back after a reinstall or a lost machine |
| [Security model](docs/reference/security.md) | What protects your files, what stays on this computer, what the client connects to |
| [Changelog](docs/CHANGELOG.md) | What changed in each release |

For contributors: [development guide](docs/development/README.md), [architecture](docs/development/architecture.md),
[testing](docs/development/testing.md), [translating](docs/development/translating.md), [roadmap](docs/development/roadmap.md) and the
[bug ledger](docs/BUGS.md). The [documentation index](docs/README.md) lists everything.

## Screenshots

<table>
  <tr>
    <td align="center" width="50%"><img src="images/files.png" alt="My files" width="100%"><br><sub><b>My files</b></sub></td>
    <td align="center" width="50%"><img src="images/photos.png" alt="Photos timeline" width="100%"><br><sub><b>Photos</b></sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="images/photos_map.png" alt="Photos places map" width="100%"><br><sub><b>Places</b></sub></td>
    <td align="center" width="50%"><img src="images/computers.png" alt="Computers" width="100%"><br><sub><b>Computers</b></sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="images/sync.png" alt="Sync folders" width="100%"><br><sub><b>Sync</b></sub></td>
    <td align="center" width="50%"><img src="images/conflicts.png" alt="Sync history showing resolved conflicts" width="100%"><br><sub><b>Sync history</b></sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="images/prompt_gtk.png" alt="Search launcher" width="100%"><br><sub><b>Search launcher</b></sub></td>
    <td align="center" width="50%"><img src="images/prompt_fzf.png" alt="Search launcher in fzf" width="100%"><br><sub><b>Search launcher in fzf</b></sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="images/login.png" alt="Sign in" width="100%"><br><sub><b>Sign in</b></sub></td>
    <td></td>
  </tr>
</table>

## How it works

A background service (`proton-drive.service`, the `pdfs daemon` command) holds your session,
mounts `~/ProtonDrive` through FUSE, runs the upload queue and the sync engine, and follows
Proton's event stream for changes made elsewhere. The app, the tray, the launcher and the CLI are
clients of that service over a local socket. Everything is end-to-end encrypted with your Proton
keys before it leaves the machine, through a Rust implementation of Proton's Drive SDK.

Files you open are decrypted into a local cache so programs can read them. What that means for
the security of the machine is spelled out in the
[security model](docs/reference/security.md#what-is-kept-on-this-computer), and in full detail in
the [threat model](docs/reference/security.md#in-detail).

## Contributing

Bug reports, translations and patches are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the
workflow and the checks CI runs, and [SECURITY.md](SECURITY.md) to report a vulnerability
privately.

## Support

Proton Drive Linux is free and built in spare time. If it saves you a few headaches, you can
[buy me a coffee](https://buymeacoffee.com/narl).

<a href="https://buymeacoffee.com/narl"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?logo=buymeacoffee&logoColor=black" alt="Buy me a coffee"></a>

## License

Released under the [MIT License](LICENSE).

The Places map uses [GeoNames](https://www.geonames.org/) data (CC BY 4.0) and
[Natural Earth](https://www.naturalearthdata.com/) land, water and borders (public domain), drawn
through [proton-map-rs](https://github.com/narrrl/proton-rs). The optional street
map comes from [OpenFreeMap](https://openfreemap.org/), © [OpenStreetMap](https://www.openstreetmap.org/copyright)
contributors.

Proton Drive is a service of Proton AG. This project is an independent client and carries no
affiliation with or endorsement from Proton AG.
