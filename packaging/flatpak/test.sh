#!/usr/bin/env bash
# Check the Flatpak repository as a user meets it: install from the
# .flatpakref, and let `flatpak update` bring the next release. A commit that
# is not signed with the project's key has to be refused.
#
# usage: packaging/flatpak/test.sh <repo>...
#   e.g. packaging/flatpak/test.sh repo-x86_64 repo-aarch64
# Each <repo> is what flatpak-builder --repo wrote; one has to be for this
# computer. Signs with a throwaway key, serves the site from localhost, and
# installs into a directory of its own without the runtime, so nothing is
# started. Needs what build-repo.sh needs, and python3.
set -euo pipefail
export LC_ALL=C.UTF-8

[ $# -gt 0 ] || { echo "usage: $0 <repo>..." >&2; exit 2; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
id=io.narl.proton-drive-linux
work="$(mktemp -d)"
trap 'kill "${server:-}" 2>/dev/null || true; gpgconf --kill gpg-agent || true; rm -rf "$work"' EXIT
export GNUPGHOME="$work/gnupg" FLATPAK_USER_DIR="$work/flatpak" GPG_PASSPHRASE="test passphrase"
install -d -m700 "$GNUPGHOME"
for name in release other; do
  gpg --batch --quiet --pinentry-mode loopback --passphrase "$GPG_PASSPHRASE" \
    --quick-gen-key "$name <$name@invalid>" ed25519 sign never
done

mkdir "$work/site"
python3 -m http.server 0 --bind 127.0.0.1 --directory "$work/site" > "$work/server.log" 2>&1 &
server=$!
port=""
for _ in $(seq 50); do
  port="$(ss -Hltnp | sed -n "s/.*127\.0\.0\.1:\([0-9]*\) .*pid=$server,.*/\1/p")"
  [ -z "$port" ] || break
  sleep 0.1
done
[ -n "$port" ] || { echo "error: the test server did not start" >&2; exit 1; }
url="http://127.0.0.1:$port"

# Publish a release: the same files under a new commit, signed by $1.
publish() {
  local from repos=()
  for from in "$release"/*; do
    repos+=("$from")
  done
  rm -rf "$work/next"
  "$here/build-repo.sh" "$work/next" "$url" "$1" "${repos[@]}" > /dev/null
  rm -rf "$work/site/repo"
  cp -a "$work/next/." "$work/site/"
}
# The next release of every build: a commit on top of the last one.
recommit() {
  local from ref
  for from in "$release"/*; do
    for ref in $(ostree refs --repo="$from" | grep "^app/$id/"); do
      ostree commit --repo="$from" --branch="$ref" --tree="ref=$ref" --subject="$1" \
        --keep-metadata=xa.metadata --keep-metadata=xa.ref --keep-metadata=xa.installed-size \
        --keep-metadata=xa.download-size > /dev/null
    done
    # Names the commit before, and ostree would pull that one.
    rm -f "$from"/summary*
  done
}
installed() { flatpak info --user --show-commit "$id"; }

release="$work/builds"
mkdir "$release"
for from in "$@"; do
  cp -a "$from" "$release/"
done

publish release
flatpak install --user --noninteractive --no-deps --from "$work/site/$id.flatpakref"
first="$(installed)"

recommit second
publish release
flatpak update --user --noninteractive --no-deps "$id"
second="$(installed)"
[ "$first" != "$second" ] || { echo "error: the update did not arrive" >&2; exit 1; }

recommit third
publish other
# Whether this fails or finds nothing to update depends on flatpak's version.
flatpak update --user --noninteractive --no-deps "$id" || true
if [ "$(installed)" != "$second" ]; then
  echo "error: an update signed with another key was installed" >&2
  exit 1
fi
echo "updated $first -> $second, and refused a release signed with another key"
