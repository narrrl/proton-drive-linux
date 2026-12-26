#!/usr/bin/env bash
# Check the apt repository end to end, as a user meets it: install the release
# .deb by hand on Debian 13 and Ubuntu 24.04, and let `apt upgrade` bring the
# next release through the source it installed.
#
# usage: packaging/apt/test.sh <binary dir> <version>
#   e.g. packaging/apt/test.sh target/release 4.4.1
# Builds two .deb files from <binary dir>, <version> and the same plus
# ".1", with a throwaway signing key, publishes each as a release of a local
# server that redirects `releases/latest/download/` the way GitHub does, and
# runs the check in Docker containers. Needs docker, gpg, python3 and what
# packaging/deb/build.sh and build-repo.sh need.
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "usage: $0 <binary dir> <version>" >&2
  exit 2
fi
bin_dir="$(realpath "$1")"
old="$2"
new="$2.1"
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

work="$(mktemp -d)"
trap 'kill "${server:-}" 2>/dev/null || true; rm -rf "$work"' EXIT
export GNUPGHOME="$work/gnupg"
install -d -m700 "$GNUPGHOME"
gpg --batch --quiet --pinentry-mode loopback --passphrase "" --quick-gen-key "apt test <test@invalid>" ed25519 sign never
gpg --export > "$work/keyring.gpg"
unset GPG_PASSPHRASE

# Two releases, as GitHub serves them: releases/download/v<version>/<asset>.
for v in "$old" "$new"; do
  dir="$work/site/releases/download/v$v"
  mkdir -p "$dir"
  APT_KEYRING="$work/keyring.gpg" GITHUB_REPOSITORY=test/proton-drive-linux \
    "$repo/packaging/deb/build.sh" "$bin_dir" "$v" "$dir" >/dev/null
  "$repo/packaging/apt/build-repo.sh" "$dir" "$dir" "apt test"
done
cp "$work/site/releases/download/v$old/"proton-drive-linux_*.deb "$work/first.deb"

# releases/latest/download/<asset> answers 302 to the newest release's copy,
# as GitHub does; LATEST names it, so the check can publish the second.
cat > "$work/server.py" <<'PY'
import http.server, os, sys
root, port = sys.argv[1], int(sys.argv[2])
class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a, **k):
        super().__init__(*a, directory=root, **k)
    def do_GET(self):
        prefix = "/test/proton-drive-linux/releases/latest/download/"
        if self.path.startswith(prefix):
            latest = open(os.path.join(root, "LATEST")).read().strip()
            self.send_response(302)
            self.send_header("Location", "/releases/download/v%s/%s" % (latest, self.path[len(prefix):]))
            self.end_headers()
            return
        super().do_GET()
http.server.ThreadingHTTPServer(("0.0.0.0", port), Handler).serve_forever()
PY
echo "$old" > "$work/site/LATEST"
python3 "$work/server.py" "$work/site" 8765 &
server=$!
sleep 1

# Inside the container: install the first release by hand, check what the
# package set up, then publish the second and let apt upgrade to it.
cat > "$work/check.sh" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq ./first.deb >/dev/null
src=/etc/apt/sources.list.d/proton-drive-linux.sources
grep -qF 'URIs: https://github.com/test/proton-drive-linux/releases/latest/download/' "$src"
test -s /usr/share/keyrings/proton-drive-linux.gpg
test -e /usr/share/proton-drive-linux/managed-updates
# The test server stands in for github.com, over plain HTTP.
sed -i 's|https://github.com/|http://127.0.0.1:8765/|' "$src"
apt-get update -qq
test "$(dpkg-query -W -f '${Version}' proton-drive-linux)" = "$OLD"
echo "$NEW" > /site/LATEST
apt-get update -qq
apt-get upgrade -y -qq >/dev/null
test "$(dpkg-query -W -f '${Version}' proton-drive-linux)" = "$NEW"
# The edited source is a conffile: the upgrade kept the change.
grep -qF 'http://127.0.0.1:8765/' "$src"
echo "upgraded $OLD -> $NEW"
SH
chmod +x "$work/check.sh"
cp "$work/first.deb" "$work/check.sh" "$work/site/"

for image in debian:trixie ubuntu:24.04; do
  echo "== $image"
  echo "$old" > "$work/site/LATEST"
  docker run --rm --network host -v "$work/site:/site" -w /site \
    -e OLD="$old" -e NEW="$new" "$image" ./check.sh
done
