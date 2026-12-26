#!/usr/bin/env bash
# Index and sign a flat apt repository of the release .deb files, for the
# GitHub release: the files it writes are uploaded next to the packages, and
# the apt source the .deb installs (proton-drive-linux.sources) reads them from
# `releases/latest/download/`, which GitHub redirects to the newest release.
# apt follows the redirects, so every release is an update with no server of
# our own.
#
# usage: packaging/apt/build-repo.sh <dir with the .deb files> <output dir> <gpg key>
#   e.g. packaging/apt/build-repo.sh . apt-repo "$GPG_KEY_NAME"
# <gpg key> is a key in the caller's keyring that can sign; GPG_PASSPHRASE is
# used when set. Needs apt-ftparchive (apt-utils), gpg, gzip and xz.
# Writes Packages, Packages.gz, Packages.xz, Release, Release.gpg and InRelease
# to <output dir>.
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "usage: $0 <dir with the .deb files> <output dir> <gpg key>" >&2
  exit 2
fi
debs="$(realpath "$1")"
out="$(realpath -m "$2")"
key="$3"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
shopt -s nullglob
files=("$debs"/proton-drive-linux_*.deb)
[ ${#files[@]} -gt 0 ] || { echo "error: no proton-drive-linux .deb in $debs" >&2; exit 1; }
cp "${files[@]}" "$stage/"

# A flat repository: each Filename is the asset's name, which apt appends to
# the source's URI. apt-ftparchive writes them as ./name.
(cd "$stage" && apt-ftparchive packages .) | sed 's|^Filename: \./|Filename: |' > "$stage/Packages"
grep -q '^Filename: proton-drive-linux_' "$stage/Packages"
gzip -9nk "$stage/Packages"
xz -9k "$stage/Packages"
# The Release file lists the indexes only.
rm "$stage"/*.deb
(
  cd "$stage"
  apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=proton-drive-linux \
    -o APT::FTPArchive::Release::Label=proton-drive-linux \
    -o "APT::FTPArchive::Release::Description=Proton Drive for Linux (unofficial)" \
    release . > Release.new
  mv Release.new Release
)

sign=(gpg --batch --yes --pinentry-mode loopback --local-user "$key" --digest-algo SHA512)
if [ -n "${GPG_PASSPHRASE:-}" ]; then
  sign+=(--passphrase "$GPG_PASSPHRASE")
fi
"${sign[@]}" --clearsign -o "$stage/InRelease" "$stage/Release"
"${sign[@]}" --armor --detach-sign -o "$stage/Release.gpg" "$stage/Release"

mkdir -p "$out"
cp "$stage"/{Packages,Packages.gz,Packages.xz,Release,Release.gpg,InRelease} "$out/"
