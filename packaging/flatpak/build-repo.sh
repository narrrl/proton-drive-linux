#!/usr/bin/env bash
# Put the Flatpak builds of each architecture into one signed repository, and
# write the file that installs from it. The release workflow publishes the
# result on GitHub Pages: installed once, every release then arrives with
# `flatpak update` and in the software center.
#
# usage: packaging/flatpak/build-repo.sh <output dir> <url> <gpg key> <repo>...
#   e.g. packaging/flatpak/build-repo.sh site https://owner.github.io/proton-drive-linux \
#          "$GPG_KEY_NAME" repo-x86_64 repo-aarch64
# <url> is where <output dir> will be served. <gpg key> is a key in the caller's
# keyring that can sign; GPG_PASSPHRASE is used when set. Each <repo> is what
# flatpak-builder --repo wrote. Needs flatpak, ostree and gpg.
set -euo pipefail

if [ $# -lt 4 ]; then
  echo "usage: $0 <output dir> <url> <gpg key> <repo>..." >&2
  exit 2
fi
out="$1"
url="${2%/}"
key="$3"
shift 3
id=io.narl.proton-drive-linux
# flatpak takes a fingerprint, not a name.
key="$(gpg --batch --with-colons --list-secret-keys "$key" | awk -F: '$1 == "fpr" { print $10; exit }')"
[ -n "$key" ] || { echo "error: no such signing key" >&2; exit 1; }

# flatpak signs through the agent, which cannot ask for a passphrase here.
if [ -n "${GPG_PASSPHRASE:-}" ]; then
  home="$(gpgconf --list-dirs homedir)"
  grep -qxs allow-preset-passphrase "$home/gpg-agent.conf" \
    || echo allow-preset-passphrase >> "$home/gpg-agent.conf"
  gpgconf --reload gpg-agent
  preset="$(gpgconf --list-dirs libexecdir)/gpg-preset-passphrase"
  gpg --batch --with-colons --with-keygrip --list-secret-keys "$key" \
    | awk -F: '$1 == "grp" { print $10 }' \
    | while read -r grip; do
      printf '%s' "$GPG_PASSPHRASE" | "$preset" --preset "$grip"
    done
fi

mkdir -p "$out"
repo="$out/repo"
ostree init --mode=archive --repo="$repo"
for from in "$@"; do
  # The app and its translations. The debug symbols stay out: they are larger
  # than the app, and GitHub Pages holds 1 GB.
  refs="$(ostree refs --repo="$from" | grep -E "^(app/$id|runtime/$id\.Locale)/")"
  # shellcheck disable=SC2086 # one ref per word
  ostree pull-local --repo="$repo" "$from" $refs
done
flatpak build-sign --gpg-sign="$key" "$repo"
flatpak build-update-repo --gpg-sign="$key" --title="Proton Drive for Linux (unofficial)" \
  --generate-static-deltas --prune "$repo"

cat > "$out/$id.flatpakref" <<EOF
[Flatpak Ref]
Name=$id
Branch=master
Title=Proton Drive for Linux (unofficial)
Url=$url/repo/
SuggestRemoteName=proton-drive-linux
IsRuntime=false
RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo
GPGKey=$(gpg --export "$key" | base64 -w0)
EOF
# GitHub Pages leaves out what Jekyll would, unless told not to use it.
touch "$out/.nojekyll"
