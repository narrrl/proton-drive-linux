# Getting started

From installing to your first synced folder in a few minutes.

> [!IMPORTANT]
> Proton Drive for Linux is an unofficial client, built by the community and not by Proton. Try it
> first with files you also have somewhere else.

## 1. Install

| Distribution | Command |
|---|---|
| Fedora 44 or newer | `sudo dnf copr enable narl-rs/proton-drive-linux`<br>`sudo dnf install proton-drive-linux` |
| Arch Linux | `paru -S proton-drive-for-linux` (or any other AUR helper) |
| Debian, Ubuntu 24.04 or newer | Download the `.deb` from the [latest release](https://github.com/narrrl/proton-drive-linux/releases/latest), then `sudo apt install ./proton-drive-linux_*_amd64.deb` (`_arm64.deb` on ARM) |
| openSUSE Tumbleweed and Leap 16 | See [Installation → openSUSE](install.md#opensuse-tumbleweed-and-leap-16) |
| NixOS | See [Installation → NixOS](install.md#nixos-flake) |

On GNOME, also install the
[AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) to see
the tray icon. [Installation](install.md) has every option, building from source, and the optional
extras.

## 2. Sign in

![The sign-in window](../../images/login.png)

1. Open **Proton Drive** from your applications menu.
2. Sign in with your Proton email and password, and the two-factor code if your account has one.
   If Proton asks you to prove you are human (common on a VPN), solve the challenge in the window
   that opens.
3. Wait a moment. Your Proton Drive appears as the folder `~/ProtonDrive`.

The app starts the Proton Drive service for you, and the service starts by itself whenever you
log in. Your session is kept in the system keyring (GNOME Keyring, KWallet or KeePassXC), so you
sign in only once.

## 3. Choose how files are kept

There are three ways to have your files on this computer. You can mix them freely.

| | Takes disk space | Works offline | Use it for |
|---|---|---|---|
| **Online only** (the default in `~/ProtonDrive`) | Only for files you opened recently | Only files still in the cache | Most of your Drive: archives, media, anything large |
| **Available offline** | Yes | Yes | Files and folders you need on the road |
| **Synced folder** | Yes, a full copy | Yes | Folders that live on this computer, such as `~/Documents`, backed up to Proton Drive |

- **Online only:** open `~/ProtonDrive` in your file manager. Files download when you open them.
- **Available offline:** select a file or folder in the app and turn on **Available offline**.
  [More about offline files](files.md#keep-files-available-offline).
- **Synced folder:** in the app, open **Computers** and choose **Add Folder to Sync**.
  [More about synced folders](synced-folders.md).

## 4. Know where to look

- **Tray icon:** shows whether everything is up to date, and pauses or resumes sync.
- **Sync → Overview** in the app: what is uploading, what is waiting, and anything that needs you.
- **Search launcher:** bind `pdfs-prompt` to a keyboard shortcut to find any file in Proton Drive
  or your home folder. See [Search launcher and tray](launcher-and-tray.md).

> [!WARNING]
> `~/ProtonDrive` is your Proton Drive, not a copy. Deleting a file there moves it to the Proton
> Drive Trash on every device. You can restore it from **Trash** in the app.

## How it works

A background service, `proton-drive.service`, runs `pdfs daemon`. It holds your session, talks to
Proton Drive, and shows your Drive as a folder. Everything else asks the service to do things:

| Program | What it is |
|---|---|
| `pdfs-app` | The desktop app: files, photos, sharing, sync, preferences |
| `pdfs-tray` | Tray icon with status, pause and quick actions |
| `pdfs-prompt` | A search launcher for a keyboard shortcut |
| `pdfs` | The command-line client, for everything above and for scripts |

Your files, file names and photos are end-to-end encrypted by Proton. To show them to you, the
service decrypts them on this computer and keeps a cache, which is not encrypted. Use full-disk or
home-folder encryption. The [security model](../reference/security.md#what-is-kept-on-this-computer)
lists exactly what is stored.

## Words used in the app

The app uses these words, and so do these pages:

| Term | Meaning |
|---|---|
| **My files** | Everything in your Proton Drive, apart from Photos and computer backups |
| **Proton Drive folder** | Where My files appears on this computer, `~/ProtonDrive` by default |
| **Online only** | A file or folder that downloads when you open it |
| **Available offline** | A file, or a folder with everything in it, kept on this computer |
| **Synced folder** | A local folder with a full copy on this computer, backed up to Proton Drive |
| **Proton Drive service** | The background service (`proton-drive.service`) |

## Preferences

| Page | Settings |
|---|---|
| **General** | Start on login · Proton Drive folder location · upload and download limits · Proton theme, street map for Places, tray icon · language · check for updates |
| **Sync** | Files and folders every synced folder leaves out · what happens to identical conflict copies |
| **Apps** | Which program opens which kind of file · how the search launcher opens |
| **Storage** | Cache size limit · clear the cache · files kept available offline |

The account menu shows the storage you use and holds **Sign Out…**. Settings that are not in the
app are described in [Configuration](../reference/configuration.md).

## Next steps

- The rest of the guide: [files and offline access](files.md), [synced folders](synced-folders.md),
  [photos](photos.md), [sharing](sharing.md), [computers](computers.md) and the
  [search launcher and tray](launcher-and-tray.md).
- [FAQ](faq.md): short answers to common questions.
- [Troubleshooting](troubleshooting.md): when something does not work.
- [Recovering on a new computer](recovery.md): read this before you rely on the client for
  backups.
- Prefer a terminal? `pdfs status` shows the state of everything, and the
  [command-line reference](../reference/cli.md) lists every command.
