# Proton Drive for Linux documentation

Proton Drive for Linux is an unofficial Proton Drive client for the Linux desktop. Your Drive
appears as a folder that downloads files when you open them, local folders are backed up and kept
in sync, and a GTK app with a tray icon and a search launcher covers Photos, sharing and more. A
command-line client does all of it from a terminal.

**New here?** [Getting started](guide/getting-started.md). **Something not working?**
[Troubleshooting](guide/troubleshooting.md). **Lost or replaced your computer?**
[Recovering on a new computer](guide/recovery.md).

## Guide

| Page | What it covers |
|---|---|
| [Getting started](guide/getting-started.md) | From installing to your first synced folder, how the pieces fit together, the words the app uses, preferences |
| [Installation](guide/install.md) | Every distribution, updating, servers without a desktop, building from source |
| [Files and offline access](guide/files.md) | The `~/ProtonDrive` folder, keeping files available offline, the Trash, earlier versions |
| [Synced folders](guide/synced-folders.md) | Backing up local folders, excluding files, changes waiting to upload, conflicts, pausing |
| [Photos](guide/photos.md) | Timeline, albums, places, duplicates, importing from Google Photos |
| [Sharing](guide/sharing.md) | Invitations, public links, items shared with you |
| [Computers](guide/computers.md) | Other computers in your account, syncing several computers |
| [Search launcher and tray](guide/launcher-and-tray.md) | Finding files from a keyboard shortcut, the tray icon |
| [FAQ](guide/faq.md) | Short answers to common questions |
| [Troubleshooting](guide/troubleshooting.md) | `pdfs diagnose`, logs, and common problems one by one |
| [Recovering on a new computer](guide/recovery.md) | What survives a lost machine, and getting your synced folders back |

## Reference

| Page | What it covers |
|---|---|
| [Command-line reference](reference/cli.md) | Every `pdfs` command, grouped by task, and scripting with `--json` |
| [Configuration](reference/configuration.md) | `config.json`, environment variables, file locations, the systemd service |
| [Security model](reference/security.md) | What protects your files, what is kept on this computer and where, what the client connects to |
| [Changelog](CHANGELOG.md) | What changed in each release |

## Development

| Page | What it covers |
|---|---|
| [Development guide](development/README.md) | Building, running and debugging from source; common changes; releasing |
| [Architecture](development/architecture.md) | Crates, the local tree, read and write paths, the queue, synced folders, the control protocol, threads |
| [From one daemon to composed services](development/services.md) | How the daemon is being split up since 4.0, and what is left |
| [The sync engine](development/sync-engine.md) | The redesign of synced folders: what is built and what comes next |
| [Windows](development/windows.md) | The Cloud Files adapter and what the shared crates do for it |
| [Testing](development/testing.md) | Unit tests, simulation runs and the acceptance suite |
| [Translating](development/translating.md) | Adding and updating translations |
| [Roadmap](development/roadmap.md) | Planned work and verification still owed |
| [Bug ledger](BUGS.md) | Every tracked defect by status. The entries are in [`bugs/`](bugs) |

Also see [CONTRIBUTING.md](../CONTRIBUTING.md), and [SECURITY.md](../SECURITY.md) to report a
vulnerability privately.

The guide, the reference and the development pages are also published as the
[wiki](https://github.com/narrrl/proton-drive-linux/wiki). To change a page, edit it here.
