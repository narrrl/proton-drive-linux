# Installation

Install Proton Drive for Linux from your distribution's package, sign in, and keep it up to date.
This page also covers building from source, running without a desktop, and removing the client
again.

- [Install a package](#install-a-package)
- [Check a download](#check-a-download)
- [Optional extras](#optional-extras)
- [Service managers](#service-managers)
- [First run](#first-run)
- [Updating](#updating)
- [Uninstalling](#uninstalling)
- [Headless and server use](#headless-and-server-use)
- [Build from source](#build-from-source)
- [What the packages install](#what-the-packages-install)

## Install a package

| Distribution | Package | Updates |
|---|---|---|
| [Fedora 44 or newer](#fedora-44-or-newer) | COPR repository `narl-rs/proton-drive-linux` | With `dnf upgrade` |
| [Arch Linux](#arch-linux-aur) | `proton-drive-for-linux` in the AUR | With your AUR helper |
| [Debian, Ubuntu 24.04 or newer](#debian-and-ubuntu-2404-or-newer) (Linux Mint, Pop!_OS, Zorin, elementary) | `.deb` from the release page | With `apt upgrade` and the system's updater |
| [openSUSE Tumbleweed and Leap 16](#opensuse-tumbleweed-and-leap-16) | COPR repository `narl-rs/proton-drive-linux` | With `zypper update` |
| [NixOS](#nixos-flake) | The flake in this repository | With `nix flake update` |
| [Fedora Atomic](#fedora-atomic-silverblue-kinoite-bazzite-bluefin) (Silverblue, Kinoite, Bazzite, Bluefin) | Home-directory tarball or COPR package layered with `rpm-ostree` | Rerun the tarball installer or use `rpm-ostree upgrade` |
| [Any distribution with Flatpak](#flatpak) | The project's Flatpak repository | With `flatpak update` or the software center |
| [Anything else](#other-distributions), immutable ones included | `.tar.gz` from the release page, installed into your home folder by its `install.sh`, or [build from source](#build-from-source) | Run the new release's `install.sh` |

Release packages are for x86_64 and ARM64 (aarch64). You also need a Secret Service provider,
such as GNOME Keyring, KWallet or KeePassXC, to keep your session. Most desktops have one already.

### Fedora (44 or newer)

Enable the [COPR repository](https://copr.fedorainfracloud.org/coprs/narl-rs/proton-drive-linux/)
and install the package:

```bash
sudo dnf copr enable narl-rs/proton-drive-linux
sudo dnf install proton-drive-linux
```

COPR builds every release for Fedora 44, 45 and Rawhide, so `sudo dnf upgrade` keeps the client
up to date along with the rest of your system.

You can also download the signed `.rpm` from the
[latest release](https://github.com/narrrl/proton-drive-linux/releases/latest). It installs the
same files, but you have to download each new version yourself:

```bash
sudo dnf install ./proton-drive-linux-*.x86_64.rpm   # .aarch64.rpm on ARM
```

To build an RPM from your own checkout, see [Build an RPM locally](#build-an-rpm-locally).

### Arch Linux (AUR)

Three packages cover the usual choices. They conflict with each other, so install one:

| Package | Contents |
|---|---|
| [`proton-drive-for-linux`](https://aur.archlinux.org/packages/proton-drive-for-linux) | Latest release, built from source |
| [`proton-drive-for-linux-bin`](https://aur.archlinux.org/packages/proton-drive-for-linux-bin) | Latest release, prebuilt binaries |
| [`proton-drive-for-linux-git`](https://aur.archlinux.org/packages/proton-drive-for-linux-git) | The newest code on `main`, built from git |

```bash
paru -S proton-drive-for-linux     # or yay, or any other AUR helper
```

The recipes are in [`packaging/aur/`](../../packaging/aur/README.md).

### Debian and Ubuntu (24.04 or newer)

Download the `.deb` from the [latest release](https://github.com/narrrl/proton-drive-linux/releases/latest)
and install it:

```bash
sudo apt install ./proton-drive-linux_*_amd64.deb   # _arm64.deb on ARM
```

You do this once. The package adds the project's apt source
(`/etc/apt/sources.list.d/proton-drive-linux.sources`) and the key its releases are signed with,
so `sudo apt upgrade`, and the system's own updater, bring each new release like any other
update. Delete that file to stop them; an upgrade does not bring it back.

### NixOS (flake)

The repository is a flake. Add it as an input and enable the module. The module installs the
package, starts the user service in every graphical session, and turns on the `fusermount3`
wrapper and GNOME Keyring for you:

```nix
{
  inputs.proton-drive-linux.url = "github:narrrl/proton-drive-linux";

  outputs = { nixpkgs, proton-drive-linux, ... }: {
    nixosConfigurations.<host> = nixpkgs.lib.nixosSystem {
      modules = [
        proton-drive-linux.nixosModules.default
        { services.proton-drive-linux.enable = true; }
      ];
    };
  };
}
```

That URL follows `main`. To stay on releases, pin the input to a release tag instead, and change
the tag to update:

```nix
inputs.proton-drive-linux.url = "github:narrrl/proton-drive-linux/v4.5.0";
```

Each release tag is built with Nix before the release is published.

#### Binary cache

CI uploads every build of `main` and of each release tag to a Cachix binary cache, so Nix can
download the client instead of compiling it. A system build does not read a flake input's cache
settings, so add the cache to your NixOS configuration once:

```nix
nix.settings = {
  substituters = [ "https://proton-drive-linux.cachix.org" ];
  trusted-public-keys = [
    "proton-drive-linux.cachix.org-1:w1+3pXVXyTlqkFGn3dWpUhlaJtyGhSm3X0mFwfa++AA="
  ];
};
```

The cache holds the build against the `nixpkgs` this flake locks. Setting
`inputs.proton-drive-linux.inputs.nixpkgs.follows = "nixpkgs"` builds against yours instead,
which the cache does not have, so Nix compiles it. `nix run` and `nix shell` ask whether to use
the cache the first time; answer yes, or run `cachix use proton-drive-linux`.

To try it without changing your system, run it straight from the flake:

```bash
nix run github:narrrl/proton-drive-linux#proton-drive-linux -- --help   # the CLI
nix shell github:narrrl/proton-drive-linux -c pdfs-app                   # the desktop app
```

The mount needs the setuid `fusermount3` from NixOS (`programs.fuse.enable`, on by default with
the module) and a Secret Service such as GNOME Keyring or KWallet. To leave out ffmpeg, and with
it video thumbnails, override the package with `withFfmpeg = false`. The recipe is in
[`packaging/nix/`](../../packaging/nix/).

### openSUSE (Tumbleweed and Leap 16)

Add the [COPR repository](https://copr.fedorainfracloud.org/coprs/narl-rs/proton-drive-linux/)
once, and install the package from it. On Tumbleweed:

```bash
sudo zypper addrepo --refresh https://copr.fedorainfracloud.org/coprs/narl-rs/proton-drive-linux/repo/opensuse-tumbleweed/narl-rs-proton-drive-linux-opensuse-tumbleweed.repo
sudo zypper install proton-drive-linux
```

On Leap 16.0, write `opensuse-leap-16.0` for both `opensuse-tumbleweed` in the address. zypper asks
you to trust the repository's key the first time. `sudo zypper update` then brings each release, and
on Tumbleweed `sudo zypper dup` does too.

### Flatpak

For distributions that have no package above, such as Void, Gentoo, Mageia, Solus and AlmaLinux:

```bash
flatpak install --user https://narrrl.github.io/proton-drive-linux/io.narl.proton-drive-linux.flatpakref
```

You do this once. `flatpak update`, and the software center, then bring each new release. The computer needs
`fusermount3`, which most distributions have in a package named `fuse3`.

If there is a package for your distribution, take that one: the Flatpak needs access to your home folder and
to programs outside its sandbox, so the sandbox protects little.

In a terminal, the commands in this documentation start with
`flatpak run --command=pdfs io.narl.proton-drive-linux` instead of `pdfs`.

### Fedora Atomic (Silverblue, Kinoite, Bazzite, Bluefin)

To install in your home folder, unpack the release tarball and run its
`install.sh --check` on the host desktop. See [Other distributions](#other-distributions).
For installation and updates through the system image, layer the COPR package:

```bash
sudo curl -o /etc/yum.repos.d/proton-drive-linux.repo \
  "https://copr.fedorainfracloud.org/coprs/narl-rs/proton-drive-linux/repo/fedora-$(rpm -E %fedora)/narl-rs-proton-drive-linux-fedora-$(rpm -E %fedora).repo"
rpm-ostree install proton-drive-linux
systemctl reboot
```

`rpm-ostree upgrade` brings new releases with the system's own updates.

### Other distributions

The `.tar.gz` from the [latest release](https://github.com/narrrl/proton-drive-linux/releases/latest)
installs into your home folder, without root, on hosts that provide its runtime dependencies. Check those before installing
(on ARM, the names end in `-aarch64`):

```bash
tar -xzf proton-drive-linux-*-x86_64.tar.gz
proton-drive-linux-*-x86_64/install.sh --check
proton-drive-linux-*-x86_64/install.sh
```

It puts the programs in `~/.local/bin`, the menu entry, icon, translations and shell completion in
`~/.local/share`, the service in `~/.config/systemd/user` and the tray's login entry in
`~/.config/autostart`, each pointing at `~/.local/bin`. Then open **Proton Drive for Linux** from
your applications menu. `--prefix DIR` installs somewhere else.

The system has to provide glibc 2.39 or newer (the binaries are built on Ubuntu 24.04), GTK 4.12,
libadwaita 1.5, WebKitGTK 6.0 and FUSE 3 with a setuid `fusermount3`; see
[Requirements](#requirements). `install.sh` checks the libraries first and names the packages to
install for each distribution. It refuses to install next to a package of this client, since the
two would run different versions of the service.

To update, download the new release and run its `install.sh`; a running service restarts on the new
version. Turn on **Preferences → General → Check for updates** to hear about new releases.

### AppImage

`proton-drive-linux-*-x86_64.AppImage` (`-aarch64` on ARM) from the latest release bundles GTK,
libadwaita and WebKitGTK, so it only needs glibc 2.41 or newer (Debian 13, Ubuntu 25.04, Fedora 42,
Arch) and FUSE 3 with a setuid `fusermount3`. Open it with
[Gear Lever](https://github.com/mijorus/gearlever) or [Haul](https://github.com/ilikehamradio/haul)
to add it to the applications menu; both update it from the release's `.zsync` file, through the
update information embedded in the AppImage.

The AppImage leaves out the OpenGL libraries, which have to match the host's graphics driver. A
desktop install has them; on a minimal one, install `libegl1` (Debian, Ubuntu), `libglvnd`
(Arch) or `libglvnd-egl` (Fedora) if the app does not start and complains about `libEGL.so.1`.

The AppImage runs the desktop app by default; name a program to run that one instead:

```bash
./proton-drive-linux-*-x86_64.AppImage pdfs status
./proton-drive-linux-*-x86_64.AppImage pdfs-tray
```

The background service runs `pdfs daemon` from the AppImage's current path, and the app and the
tray point it at the new path when an AppImage manager moves the file. See
[Service managers](#service-managers). The app also adds
`~/.config/autostart/io.narl.proton-drive-linux-tray.desktop`, so the tray comes back after a
reboot as it does with the packages; hide the icon from the app's preferences to keep it away.

WebKitGTK's sandbox is turned off inside the AppImage (`WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1`),
because its bubblewrap cannot reach WebKit's helper programs inside the AppImage's mount. The only
page WebKit shows is Proton's human verification (CAPTCHA) during sign-in; the packages keep the
sandbox on.

## Check a download

Each release after 4.5.0 comes with `SHA256SUMS`, and GitHub keeps a signed record of the workflow run
that built each file. To check a file, download `SHA256SUMS` into the same folder and run there:

```bash
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify proton-drive-linux_*_amd64.deb --repo narrrl/proton-drive-linux
```

The first command finds a damaged download. The second one, with the
[GitHub CLI](https://cli.github.com/), shows that the file was built by this repository and not
replaced later. `proton-drive-linux-<version>-sbom.cdx.json` lists every crate in the build, as a CycloneDX SBOM.

## Optional extras

The packages pull in what the client needs. These add features if you install them:

| Package | Adds |
|---|---|
| `exiftool` (`perl-image-exiftool`, `libimage-exiftool-perl`) | Thumbnails for camera RAW files |
| `ffmpeg` | Video thumbnails |
| `iso-codes` | Country names in your language on the Places map |
| `xdg-utils` | "Open Folder" in the tray, and the default file opener |
| `fzf` and a terminal (foot, kitty, alacritty, …) | `pdfs-prompt --fzf`, the search-as-you-type launcher |
| [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) (GNOME only) | The tray icon. KDE Plasma and most other desktops show it without help |

## Service managers

The daemon that keeps `~/ProtonDrive` mounted runs as a background service of your login session.
The app, the tray and `pdfs service` use whichever manager the session has, in this order:

| Manager | Service | Start on login |
|---|---|---|
| systemd | `proton-drive.service` (from the package, else written to `~/.config/systemd/user`) | `systemctl --user enable` |
| dinit (`dinit --user`, e.g. Artix with turnstile) | `~/.config/dinit.d/proton-drive` | a link in the `boot` service's `waits-for.d` directory; without one, add `waits-for = proton-drive` to `boot` yourself |
| runit (a `runsvdir` you run, or `$SVDIR`) | `<dir>/proton-drive` | no `down` file in that directory |
| s6 (an `s6-svscan` you run) | `<scandir>/proton-drive` | no `down` file in that directory |
| none of these (sysvinit, OpenRC, …) | `pdfs supervise`, which restarts the daemon when it exits | `~/.config/autostart/io.narl.proton-drive-linux-daemon.desktop` |

Set `PDFS_SERVICE_MANAGER` to `systemd`, `dinit`, `runit`, `s6` or `builtin` to choose one, and
`PDFS_SERVICE_DIR` to name the runit or s6 directory. Under every manager but systemd, the
daemon's output goes to `~/.local/state/proton-drive-linux/daemon.log`.

```bash
pdfs service status     # the manager in use, and whether the daemon runs
pdfs service enable     # start it on login
pdfs service start      # start it now; a running daemon is left alone
pdfs service restart    # restart it, or start it
pdfs service stop
```

A named instance (`PDFS_INSTANCE`) has no background service; run `pdfs daemon` for it by hand.

The autostart entry `pdfs supervise` uses only runs in a desktop session. On a machine without one,
start `pdfs supervise &` from your shell profile instead.

## First run

### With the desktop app

1. Open **Proton Drive** from your applications menu, or run `pdfs-app`.
2. Sign in with your Proton email and password, and your two-factor code if the account has one.
   If Proton asks for a CAPTCHA (common on a VPN or a new network), the app shows the challenge in
   a window and continues after you solve it.
3. The app enables and starts the background service ([Service managers](#service-managers)). Your Drive appears at `~/ProtonDrive`.

The service belongs to your desktop session. It starts after you log in and stops when you log
out. To put the folder somewhere else, change **Preferences → General → Location**.

[Getting started](getting-started.md) explains what to do next.

### With the command line

`pdfs login` stores the session but does not enable the service, so a setup that runs the service
another way stays untouched. Enable it yourself:

```bash
pdfs login                                        # email, password, 2FA code
pdfs service enable && pdfs service start          # or: systemctl --user enable --now proton-drive.service
pdfs status                                       # account, mount and queue state
```

`pdfs login` prints the address of the CAPTCHA page if Proton asks for one: open it in your
browser, solve it, then press Enter.

## Updating

| Installed from | Update with |
|---|---|
| COPR (Fedora) | `sudo dnf upgrade` |
| COPR (openSUSE) | `sudo zypper update` |
| AUR | `paru -Syu`, or your AUR helper's equivalent |
| Nix flake | `nix flake update proton-drive-linux`, or change the pinned tag, then rebuild |
| Fedora Atomic | `rpm-ostree upgrade`, then reboot |
| Flatpak | `flatpak update`, or the software center |
| `.deb` | `sudo apt update && sudo apt upgrade`, or the system's updater |
| Release `.rpm` | Download the new release and install it over the old one |
| `.tar.gz` | Download the new release and run its `install.sh` |
| AppImage | Gear Lever or Haul, or download the new release and replace the file |

The service switches to the new version the next time it starts. To switch at once:

```bash
systemctl --user restart proton-drive.service
```

With the release `.rpm` or the `.tar.gz`, nothing tells you about a new release.
Turn on **Preferences → General → Check for updates**: the app asks GitHub once a day and shows a
banner over the sidebar when a newer version is out. The app never installs updates itself.
Packages that a package manager updates, and the AppImage, do not offer the setting. A package marks
itself that way by installing the empty file `share/proton-drive-linux/managed-updates` under the prefix of its
`bin/` directory, for example `/usr/share/proton-drive-linux/managed-updates`.

Coming from 2.8.0 or older, re-enable the service once. Those releases started it before the
desktop session was ready, and on KDE that crashes `ksecretd` at every login. Signing in again or
toggling **Start on login** does this as well:

```bash
systemctl --user reenable proton-drive.service
```

Database upgrades run by themselves and only move forward. A newer release's database does not
open in an older release, so going back to an older version means clearing the local database
(see [Troubleshooting](troubleshooting.md#start-over-with-a-clean-local-state)).

## Uninstalling

> [!WARNING]
> Check that nothing is waiting to upload before you remove anything. `pdfs sync queue` must be
> empty. Changes that have not reached Proton Drive exist only on this computer.

1. Stop the service and sign out:

   ```bash
   pdfs sync queue                                   # must list nothing
   systemctl --user disable --now proton-drive.service
   pdfs logout                                       # removes the session from the keyring
   ```

2. Remove the package:

   | Installed from | Remove with |
   |---|---|
   | COPR (Fedora) | `sudo dnf remove proton-drive-linux`, then `sudo dnf copr remove narl-rs/proton-drive-linux` |
   | COPR (openSUSE) | `sudo zypper remove proton-drive-linux`, then `sudo zypper removerepo copr:copr.fedorainfracloud.org:narl-rs:proton-drive-linux` |
   | Release `.rpm` | `sudo dnf remove proton-drive-linux` |
   | `.deb` | `sudo apt purge proton-drive-linux` (`remove` keeps the apt source) |
   | AUR | `sudo pacman -R proton-drive-for-linux` (or the `-bin` or `-git` package) |
   | NixOS | Remove the module and the flake input, then rebuild |
   | Fedora Atomic | `rpm-ostree uninstall proton-drive-linux`, remove `/etc/yum.repos.d/proton-drive-linux.repo`, then reboot |
   | `.tar.gz` | `~/.local/share/proton-drive-linux/install.sh --uninstall` |
   | AppImage | Remove it in Gear Lever or Haul, or delete the file. Then delete `proton-drive.service` in `~/.config/systemd/user` and `io.narl.proton-drive-linux-tray.desktop` in `~/.config/autostart` |

   Removing the package also stops the service of every logged-in user, in case step 1 was
   skipped.

3. If you want no trace left, remove the local data:

   ```bash
   rm -rf ~/.config/proton-drive-linux ~/.local/state/proton-drive-linux ~/.cache/proton-drive-linux
   ```

4. Sign the device out in your Proton account settings. If you no longer want this computer's
   backups, remove it from **Computers** in the Proton Drive web app.

> [!CAUTION]
> Do not delete `~/ProtonDrive` while it is mounted. It is your Proton Drive, not a copy: every
> file deleted there is moved to the Proton Drive trash. Once the service is stopped, the folder
> is empty, and removing it is safe.

## Headless and server use

The packaged service starts with a desktop session. On a machine without one, run the service
directly or from your own systemd unit:

```bash
pdfs daemon                      # waits for a stored session, mounts, stays mounted
pdfs mount /srv/proton           # mounts once at a given path, blocks until unmounted
```

Both still need a Secret Service provider for the session. On a server, run
`gnome-keyring-daemon --unlock` or KeePassXC's Secret Service integration inside the user's D-Bus
session.

## Build from source

### Requirements

| | Minimum |
|---|---|
| Architecture | Any that Rust and GTK support. Release packages are x86_64 and aarch64 |
| Kernel | FUSE 3 (`fuse3` package, `/dev/fuse` available to your user) |
| GTK / libadwaita | GTK 4.12, libadwaita 1.5 (1.8 or newer gets the newest widgets) |
| WebKitGTK | 6.0, used only for the CAPTCHA page during sign-in |
| Secret Service | GNOME Keyring, KWallet, KeePassXC, or another provider of `org.freedesktop.secrets` |
| Rust | 1.99 |

The session is stored only in the Secret Service. Without a running provider, sign-in succeeds
but cannot be saved, and the service cannot start unattended.

### Build dependencies

**Debian / Ubuntu 24.04+**

```bash
sudo apt-get install -y pkg-config gettext libfuse3-dev libgtk-4-dev libadwaita-1-dev \
  libwebkitgtk-6.0-dev libsecret-1-dev libdbus-1-dev
```

**Fedora 44+**

```bash
sudo dnf install -y cargo rust gettext pkgconf-pkg-config fuse3-devel gtk4-devel \
  libadwaita-devel webkitgtk6.0-devel libsecret-devel dbus-devel glib2-devel
```

**Arch Linux**

```bash
sudo pacman -S --needed rust gettext pkgconf fuse3 gtk4 libadwaita webkitgtk-6.0 libsecret dbus
```

If your distribution ships a Rust older than 1.99, install a newer one with
[rustup](https://rustup.rs).

### Compile

```bash
git clone https://github.com/narrrl/proton-drive-linux.git
cd proton-drive-linux
cargo build --release --locked
po/build.sh target/locale        # optional: compile the translations
scripts/fetch-basemap.sh         # optional: the offline Places map, into data/
```

Install `data/basemap-v1.pmtiles` as `~/.local/share/proton-drive-linux/basemap-v1.pmtiles`, or
point `PDFS_BASEMAP` at it. Without it Places shows coarse outlines only.

The four programs are in `target/release/`: `pdfs`, `pdfs-app`, `pdfs-tray` and `pdfs-prompt`.

### Build a package from the working tree

**Arch Linux:**

```bash
cd packaging && makepkg -fi
```

<a id="build-an-rpm-locally"></a>**Fedora:**

```bash
sudo dnf install -y rpm-build
scripts/fetch-basemap.sh
rpmbuild -bb packaging/proton-drive-linux.spec \
  --define "git_dir $PWD" \
  --define "_rpmdir $PWD/packaging/out" \
  --define "_builddir $PWD/packaging/build" \
  --define "_sourcedir $PWD" \
  --define "_specdir $PWD/packaging" \
  --define "_srcrpmdir $PWD/packaging/out"
sudo dnf install packaging/out/x86_64/proton-drive-linux-*.rpm
```

### Using a binary outside `/usr/bin`

The release tarball's `install.sh` does all of this for you (see
[Other distributions](#other-distributions)). For programs you built yourself: the service unit
starts `/usr/bin/pdfs daemon`. If you installed the programs somewhere else, for example
`~/.local/bin`, install the unit for your user and point it at your binary:

```bash
mkdir -p ~/.config/systemd/user
cp packaging/proton-drive.service ~/.config/systemd/user/
sed -i "s|^ExecStart=.*|ExecStart=$HOME/.local/bin/pdfs daemon|" \
  ~/.config/systemd/user/proton-drive.service
systemctl --user daemon-reload
```

To start the tray at login, copy `packaging/io.narl.proton-drive-linux-tray.desktop` to
`~/.config/autostart/`. For the entry in your applications menu, copy
`packaging/io.narl.proton-drive-linux.desktop` to `~/.local/share/applications/` and the icon
`packaging/io.narl.proton-drive-linux.svg` to `~/.local/share/icons/hicolor/scalable/apps/`.

## What the packages install

Every package installs the same files:

| Path | Purpose |
|---|---|
| `/usr/bin/pdfs` | Command-line client and background service |
| `/usr/bin/pdfs-app` | Desktop app |
| `/usr/bin/pdfs-tray` | Tray icon |
| `/usr/bin/pdfs-prompt` | Search launcher |
| `/usr/lib/systemd/user/proton-drive.service` | User service that keeps the drive mounted |
| `/etc/xdg/autostart/io.narl.proton-drive-linux-tray.desktop` | Starts the tray at login |
| `/usr/share/applications/io.narl.proton-drive-linux-docs.desktop`, `/usr/share/mime/packages/io.narl.proton-drive-linux.xml` | Opens Proton Docs documents from the file manager |
| `/usr/share/applications/io.narl.proton-drive-linux.desktop`, `/usr/share/icons/hicolor/scalable/` | Menu entry, app icon and tray icons |
| `/usr/share/polkit-1/actions/io.narl.proton-drive-linux.policy` | Lets the app ask for your sign-in before it opens hidden albums |
| `/usr/share/proton-drive-linux/basemap-v1.pmtiles` | The offline map for Places |
| `/usr/share/{bash-completion/completions,zsh/site-functions,fish/vendor_completions.d}/` | Shell completion for `pdfs` |
| `/usr/share/locale/*/LC_MESSAGES/pdfs.mo` | Translations |

The release tarball's `install.sh` puts the same files under `~/.local` instead of `/usr`, the
service in `~/.config/systemd/user` and the tray's login entry in `~/.config/autostart`. It keeps a
list of them in `~/.local/share/proton-drive-linux/installed-files` for `--uninstall`.
