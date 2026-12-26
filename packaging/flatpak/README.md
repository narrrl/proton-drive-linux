# Flatpak

For distributions that have no package of the client. The manifest is
[`io.narl.proton-drive-linux.yml`](io.narl.proton-drive-linux.yml). To build it from a checkout:

```bash
scripts/fetch-basemap.sh
flatpak-builder --user --install --install-deps-from=flathub --force-clean build-flatpak \
  packaging/flatpak/io.narl.proton-drive-linux.yml
```

## The repository

Each release builds the Flatpak for x86_64 and aarch64 and puts both into one repository, signed with
the packages' key ([`build-repo.sh`](build-repo.sh)). GitHub Pages serves it. The user installs from the
`.flatpakref` once, and `flatpak update` or the software center brings each later release.
[`test.sh`](test.sh) checks that before a release publishes it.

Only the newest release is kept there, since a Pages site holds 1 GB.

**To turn it on**, once:

1. Settings → Pages → Source: **GitHub Actions**.
2. Settings → Environments → `github-pages` → allow the tag pattern `v*`.

Until then the workflow builds and checks the Flatpak and publishes nothing. No other package depends on it.

## How it differs from the other packages

- `fusermount3` here is a small script that runs the one of the host. A mount made inside the sandbox would
  be seen only there. So the host needs its own `fusermount3`.
- The service is run by the app's own supervisor, not by systemd, and starts at login from an autostart entry.
- The sandbox protects little: the client gets the home folder, `/dev/fuse` and the right to run commands on
  the host. Without them it could not show Drive as a folder or sync folders.
