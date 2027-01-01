#!/usr/bin/env bash
# Prepare a release: put the new version in every file that names it, and move
# the [Unreleased] notes of the changelog under it. The release workflow
# refuses a tag that some of these files do not agree with, and publishes the
# changelog section as the release notes.
#
# Changes files only. It commits, tags and pushes nothing, and prints the
# commands that do.
#
# usage: scripts/prepare-release.sh X.Y.Z
set -euo pipefail

die() {
  echo "${0##*/}: $*" >&2
  exit 1
}

version="${1:-}"
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "usage: ${0##*/} X.Y.Z"
cd "$(dirname "$(readlink -f "$0")")/.."

old="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n1)"
[[ $version != "$old" && $(printf '%s\n' "$old" "$version" | sort -V | tail -n1) == "$version" ]] \
  || die "$version is not newer than $old"
[[ -z $(git status --porcelain --untracked-files=no) ]] || die "commit or stash your changes first"
grep -q "^## \[$version\]" docs/CHANGELOG.md && die "the changelog already has a section for $version"
awk '/^## \[Unreleased\]/ { on = 1; next } on && /^## / { exit } on && /^- / { found = 1 }
     END { exit !found }' docs/CHANGELOG.md || die "the changelog has no notes under [Unreleased]"

# replace FILE EXPRESSION EXPECTED: run sed on FILE, which must then hold the
# line EXPECTED. A file whose format changed stops the release here.
replace() {
  sed -i -e "$2" "$1"
  grep -qxF -- "$3" "$1" || die "$1: could not set the version"
}

replace Cargo.toml "0,/^version = \".*\"/s//version = \"$version\"/" "version = \"$version\""
replace packaging/PKGBUILD "s/^pkgver=.*/pkgver=$version/; s/^pkgrel=.*/pkgrel=1/" "pkgver=$version"
replace packaging/proton-drive-linux.spec \
  "s/^%{!?version: %global version .*}/%{!?version: %global version $version}/" \
  "%{!?version: %global version $version}"
pot="\"Project-Id-Version: proton-drive-linux"
replace po/pdfs.pot "s/^$pot .*/$pot $version\\\\n\"/" "$pot $version\\n\""
url="inputs.proton-drive-linux.url = \"github:narrrl/proton-drive-linux/"
replace docs/guide/install.md "s|^${url}v.*|${url}v$version\";|" "${url}v$version\";"
replace docs/CHANGELOG.md "s/^## \[Unreleased\]\$/&\n\n## [$version] — $(date +%F)/" \
  "## [$version] — $(date +%F)"

# Only the versions of the workspace's own crates change.
cargo update --workspace --quiet

git --no-pager diff --stat
cat <<EOF

Everything names $version now. Read the notes in docs/CHANGELOG.md, then:

  git commit -am "chore(release): $version"
  git tag v$version
  git push origin main v$version
EOF
