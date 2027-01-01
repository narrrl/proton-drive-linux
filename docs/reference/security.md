# Security model

This page explains what protects your files and account when you use this client, what it keeps
on your computer, and what it does not protect against. [In detail](#in-detail) lists every
path that holds decrypted data. To report a vulnerability, see [SECURITY.md](../../SECURITY.md).

This is an unofficial hobby project, not a Proton product. It has had no independent security
audit. The source is open under the MIT license, so you can read and build all of it yourself.

## Encryption

Proton Drive is end-to-end encrypted, and this client does not change that:

- **Files are encrypted on this computer before they are uploaded,** and decrypted on this
  computer after they are downloaded. Proton never receives your keys or the content of your
  files.
- **The cryptography comes from the SDK, not from this client.** The client uses
  [`proton-sdk` and `proton-drive-rs`](https://github.com/narrrl/proton-sdk-rs), a Rust port of
  Proton's official C# and TypeScript Drive SDKs. OpenPGP is done by the
  [rPGP](https://github.com/rpgp/rpgp) library. The client itself does not implement any
  encryption.
- **Your password is not sent to Proton.** Sign-in uses Proton's SRP protocol, which proves that
  you know the password without sending it.

## What is kept on this computer

| What | Where | Protected by |
|---|---|---|
| Session tokens and the key passphrases | The system keyring (Secret Service: GNOME Keyring, KWallet, KeePassXC) | The keyring's own encryption and your login |
| Your password | Nowhere | — |
| Cached files, thumbnails and changes waiting to upload | `~/.cache/proton-drive-linux/content/` | File modes only: **not encrypted** |
| File and folder names, the folder tree, the activity log | `~/.local/state/proton-drive-linux/cache.db` | File modes only: **not encrypted** |
| The SDK's metadata cache | `~/.local/state/proton-drive-linux/sdk_cache.db` | Encrypted with a key derived from your mailbox password |
| Settings | `~/.config/proton-drive-linux/config.json` | No secrets are stored here |

The cache holds decrypted content so that files open fast and work offline. **The client assumes
that your disk is encrypted** (LUKS, or an encrypted home directory). On an unencrypted disk,
someone who has the powered-off computer can read the cached files and the names in your Drive.

Accounts with a separate mailbox password (two-password mode) are locked by default. Their key
passphrases are kept in the kernel keyring for your login session only, and you unlock again
after each login. Storing them in the system keyring is an opt-in.

## Who can use the client

- The state, cache and config directories must belong to you and have mode `0700`. The daemon
  checks this at every start and refuses to run otherwise.
- The control socket that the app, tray and `pdfs` use has mode `0600`. Only your user account
  can connect to it.
- Any program that runs as your user can read, change and delete files in `~/ProtonDrive`, the same
  as in any other folder you own. It is your Proton Drive, not a copy: a deleted file is moved to
  the Proton Drive trash, where you can restore it.

## Network connections

The client connects only to:

- **Proton**, for the Drive and account API, and for the CAPTCHA page when Proton asks for one.
- **OpenFreeMap**, for the street map of Places in Photos, only if you turn it on in Preferences. It is off by default, because the tile server learns which parts of the
  world you look at. The default map is drawn from data shipped with the app.
- **GitHub**, once a day, to ask for the latest release, only if you turn on **Check for updates**
  in Preferences. It is off by default, because GitHub learns your IP address and, from the user
  agent, which version you run. Packages updated by a package manager (COPR, apt, the AUR,
  Nix) and the AppImage do not offer the setting and never ask.

There is no telemetry and no analytics. The SDK can report timings of its own
operations, and the client only writes them to its local log.

## What this client does not protect against

- **Malware running as your user.** It can read the cache, connect to the control socket, and use
  your Drive through the mount, as it can with any data you have access to.
- **Swap.** Keys and decrypted data are in ordinary memory and can be written to swap. Use
  encrypted swap.
- **The kernel page cache.** File content read through the mount is cached by the kernel like any
  other file.

## Packages

- The `.rpm` on the release page is signed with GPG.
- The COPR packages are built by Fedora's COPR service from the tagged source and the vendored
  crates of the release, and are signed with the COPR project's own key.
- The `.deb` and the `.tar.gz` are built by GitHub Actions from the tagged source, and are not
  signed themselves. From the first release after 4.5.0, `SHA256SUMS` and GitHub's signed record of
  the build let you [check a download](../guide/install.md#check-a-download).
- The `.deb` adds an apt source for this project's releases, and the key that signs the list of
  packages there. apt installs an update only if that signature and the checksum are right. Whoever
  holds the key can publish an update, as with every apt source. Delete
  `/etc/apt/sources.list.d/proton-drive-linux.sources` to go without it.
- The AUR packages build from the tagged source or from `main`, or install the release binaries
  checked against their SHA-256 sums.
- The Nix flake builds from source. The binary cache on Cachix holds builds made by CI.

## In detail

The server never holds the keys to your content. That ends at this client: serving a file through a
filesystem means producing plaintext, and serving it quickly means keeping some of it.

### Decrypted content

Everything under `$XDG_CACHE_HOME/proton-drive-linux/content/` is plaintext:

| Path | Holds | Kept until |
|---|---|---|
| top level | Whole files: available offline, or opened whole | Evicted, or unpinned |
| `blocks/` | Blocks of partly read files | Evicted |
| `thumbs/` | Thumbnails and previews | Evicted |
| `scratch/` | Files open for writing | Released, or rescued at the next start |
| `staging/` | Released writes waiting to upload | **The upload lands** |
| `recovery/` | Fsynced writes rescued after an unclean stop | **Queued into `staging/`** |

`staging/` and `recovery/` are not copies of something Drive has. They hold content that may exist
nowhere else yet, so they are never cleared at start or by a cache purge. They are both the most
sensitive data on disk and the data that must not be deleted to free space.

### Decrypted metadata

`$XDG_STATE_HOME/proton-drive-linux/cache.db` is a plain SQLite database. It holds decrypted node
names, the folder tree, sizes, timestamps, a trigram index over names, the activity log, the
photos timeline and the queue. It is not evicted and not budgeted. Clearing the cache does not
touch it.

`sdk_cache.db` holds the SDK's decrypted node metadata, encrypted at rest with a key from the
mailbox password ([Architecture, section 12](../development/architecture.md#sdk-entity-cache)).

### What is not written in plaintext

Credentials. The session (access and refresh tokens and the key material needed to resume) is
stored only in the system keyring through the Secret Service (`auth.rs`). `config.json` holds
settings and uids, no secrets.

The control socket is a credential of another kind: anything that can connect to `control.sock`
can drive the daemon (list and read, upload, trash, create public links) without the keyring. See
[Ownership and file modes](#ownership-and-file-modes).

### Memory, swap and the page cache

Two exposures this client does not mitigate:

- **Swap.** Keys and decrypted buffers live in ordinary heap memory. Nothing calls `mlock(2)`, so
  they can be paged out. Use encrypted swap.
- **Kernel page cache.** Plaintext returned through FUSE is cached by the kernel like any file
  data, and can be swapped. Avoiding that would mean `direct_io` on every read and losing the
  kernel's read-ahead and caching. The client takes the performance.

### Ownership and file modes

At every start, `AppDirs::ensure` checks that the config, state and cache directories are real
directories owned by the user, refuses symlinks and other owners, and sets mode `0700`. The control
socket is set to `0600` right after it is bound (`restrict_socket`); if that fails, the daemon
does not serve.

| Artifact | Why it is restricted |
|---|---|
| `content/` | Another local user could read cached file content |
| `cache.db` | Another local user could read the names and structure of your Drive |
| `control.sock` | **Another local user could drive the daemon** with your session |

`config.json` is written to a restricted temporary file, synced, renamed into place, and the
directory synced. A config file that cannot be parsed is reported and left alone, never replaced
with defaults.

### What follows

- Treat the cache and state directories as being as sensitive as your Drive.
- Restored or copied state must stay owned by the user, or the daemon refuses to start.
- `pdfs cache clear` removes cached content, not `cache.db`, and never removes unsent `staging/`
  or `recovery/` content.

[Recovering on a new computer](../guide/recovery.md) covers what a lost machine means for this data and what to revoke.
