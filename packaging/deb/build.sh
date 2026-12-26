#!/usr/bin/env bash
# Build the release .deb from built binaries.
#
# usage: packaging/deb/build.sh <binary dir> <version> <output dir> [package]
#   e.g. packaging/deb/build.sh target/release 4.2.0 .
# <package> is proton-drive-linux (the default) or axion-drive-linux, the
# build with `--features pdfs-cli/axion,pdfs-gui/axion`. Both install the
# same files, so the Axion package conflicts with the Proton one. The Axion
# package is released from narrrl/axion-drive-linux.
# With APT_KEYRING set to a binary OpenPGP keyring (gpg --export), the package
# also installs the project's apt source and that key: apt then brings every
# release from the flat repository packaging/apt/build-repo.sh publishes with
# the GitHub release, like any other package update, and the app's own update
# check stays quiet. The source is a conffile, so removing it is kept.
# Writes <output dir>/<package>_<version>_amd64.deb and prints its path.
set -euo pipefail

if [ $# -lt 3 ] || [ $# -gt 4 ]; then
  echo "usage: $0 <binary dir> <version> <output dir> [package]" >&2
  exit 2
fi
bin_dir="$1"
version="$2"
out="$3"
package="${4:-proton-drive-linux}"
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

case "$package" in
  proton-drive-linux)
    homepage=https://proton-drive.narl.io
    relations=""
    description="Unofficial Proton Drive client for Linux
 Files-on-demand Proton Drive for the Linux desktop, unaffiliated with Proton AG:
 - FUSE virtual mount with block-level caching
 - Scriptable command-line interface (pdfs)
 - GTK4 desktop application, system tray, and search launcher"
    ;;
  axion-drive-linux)
    homepage=https://github.com/narrrl/axion
    relations="Conflicts: proton-drive-linux
"
    description="Drive client for Linux, Axion build, for self-hosted Axion servers
 The Axion build of proton-drive-linux, for Axion, a self-hosted server that
 speaks the Proton Drive API. Not affiliated with Proton AG; for Proton Drive,
 install proton-drive-linux instead.
 - FUSE virtual mount with block-level caching
 - Scriptable command-line interface (pdfs)
 - GTK4 desktop application, system tray, and search launcher"
    ;;
  *)
    echo "unknown package: $package" >&2
    exit 2
    ;;
esac

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
deb="$stage/deb"

mkdir -p "$deb/DEBIAN"
mkdir -p "$deb/usr/bin"
mkdir -p "$deb/usr/share/applications"
mkdir -p "$deb/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$deb/usr/share/licenses/proton-drive-linux"
mkdir -p "$deb/usr/lib/systemd/user"
mkdir -p "$deb/etc/xdg/autostart"

for exe in pdfs pdfs-tray pdfs-app pdfs-prompt; do
  cp "$bin_dir/$exe" "$deb/usr/bin/"
done

# Desktop integration
cp "$repo/packaging/io.narl.proton-drive-linux.desktop" "$deb/usr/share/applications/"
cp "$repo/packaging/io.narl.proton-drive-linux-docs.desktop" "$deb/usr/share/applications/"
install -Dm644 "$repo/packaging/io.narl.proton-drive-linux.mime.xml" \
  "$deb/usr/share/mime/packages/io.narl.proton-drive-linux.xml"
cp "$repo/packaging/io.narl.proton-drive-linux-tray.desktop" "$deb/etc/xdg/autostart/"
cp "$repo/packaging/io.narl.proton-drive-linux.svg" "$deb/usr/share/icons/hicolor/scalable/apps/"
install -Dm644 -t "$deb/usr/share/icons/hicolor/scalable/status" "$repo"/crates/pdfs-gui/resources/icons/tray/*.svg
install -Dm644 "$repo/packaging/io.narl.proton-drive-linux.policy" "$deb/usr/share/polkit-1/actions/io.narl.proton-drive-linux.policy"
cp "$repo/packaging/proton-drive.service" "$deb/usr/lib/systemd/user/"
cp "$repo/LICENSE" "$deb/usr/share/licenses/proton-drive-linux/"
# The offline Places basemap, fetched once into data/ and checked against its
# pinned SHA-256.
"$repo/scripts/fetch-basemap.sh"
install -Dm644 "$repo/data/basemap-v1.pmtiles" "$deb/usr/share/proton-drive-linux/basemap-v1.pmtiles"
"$repo/po/build.sh" "$deb/usr/share/locale"
"$repo/packaging/completions.sh" "$bin_dir/pdfs" "$deb/usr/share"

# Stops the running daemon before removal, so the mount stops mirroring deletes
install -m755 "$repo/packaging/deb/prerm" "$deb/DEBIAN/prerm"

# The apt source and the key its releases are signed with (see above).
if [ -n "${APT_KEYRING:-}" ]; then
  [ "$package" = proton-drive-linux ] || {
    echo "error: APT_KEYRING is only for the proton-drive-linux package" >&2
    exit 2
  }
  install -Dm644 "$APT_KEYRING" "$deb/usr/share/keyrings/proton-drive-linux.gpg"
  # The releases of the repository this runs in, so a fork's packages
  # update from the fork, as its AppImages do.
  gh_repo="${GITHUB_REPOSITORY:-narrrl/proton-drive-linux}"
  install -d "$deb/etc/apt/sources.list.d"
  sed "s|github.com/narrrl/proton-drive-linux/|github.com/$gh_repo/|" \
    "$repo/packaging/apt/proton-drive-linux.sources" \
    > "$deb/etc/apt/sources.list.d/proton-drive-linux.sources"
  echo /etc/apt/sources.list.d/proton-drive-linux.sources > "$deb/DEBIAN/conffiles"
  # apt brings new releases, so the app never checks for them itself.
  install -Dm644 /dev/null "$deb/usr/share/proton-drive-linux/managed-updates"
fi

installed_size=$(du -sk "$deb" | cut -f1)

cat <<EOF > "$deb/DEBIAN/control"
Package: $package
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Nils Pukropp <contact@narl.io>
Depends: polkitd, fuse3, libgtk-4-1 (>= 4.12.0), libadwaita-1-0 (>= 1.5.0), libsecret-1-0, libwebkitgtk-6.0-4, libimage-exiftool-perl
${relations}Installed-Size: ${installed_size}
Homepage: $homepage
Description: $description
EOF

mkdir -p "$out"
file="$(cd "$out" && pwd)/${package}_${version}_amd64.deb"
dpkg-deb --build "$deb" "$file" >&2
echo "$file"
