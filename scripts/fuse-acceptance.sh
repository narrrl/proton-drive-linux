#!/usr/bin/env bash
# The acceptance suite (crates/pdfs-acceptance), run on test accounts.
set -Eeuo pipefail

usage() {
    cat >&2 <<'EOF'
usage: scripts/fuse-acceptance.sh [OPTION ...]
       scripts/fuse-acceptance.sh --offline-only [OPTION ...]
       scripts/fuse-acceptance.sh --legacy [PYTHON RUNNER ARGS ...]

With no mode, everything runs on test account A, on an instance of its own
(PDFS_INSTANCE=acc-a) with its own daemon: My files, then two sync folders it
registers itself, through every pairing of on-demand and mirror, with moves
and copies between them, and a sync folder to recover. With a second test
account B, B shares folders with A and the share cases run too. Everything a
run creates is removed afterwards and permanently deleted from the trash; a
run that was killed is cleaned up by the next one. The user's own daemon,
session and mounts are never touched.

The accounts come from env files (username=, password=, PROTON_TOTP_SECRET=):
  --account-a ENV_FILE    or PDFS_ACCEPTANCE_ACCOUNT_A
  --account-b ENV_FILE    or PDFS_ACCEPTANCE_ACCOUNT_B (optional)

--offline-only runs only the local reference, which needs no account. It
always runs first; every target is diffed against its recorded behaviour.

The useful options:
  --list                  print every case and where it runs
  --only TEXT[,TEXT]      only cases whose name contains one of these
  --timeout SECONDS       per-case limit (default 180); a hung case dumps stacks
  --fail-fast             stop at the first failure instead of continuing
  --quick                 one on-demand/mirror pairing instead of all four
  --no-sync-folders       My files and shares only
  --report-json PATH      results, observations and per-case Drive calls
  --report-junit PATH     JUnit XML for CI
  --baseline PATH         an earlier --report-json to compare times with
  --budget SECONDS        list any case slower than this
  --journal-check         fail if a daemon logs errors during the run
  --durability            restart the daemon mid-suite and re-verify bytes

--legacy runs the old Python runner (scripts/fuse-acceptance.py) on the
signed-in account, with its own options (--live, --managed-live, ...). It goes
away once the Rust suite has run a release cycle; --live, --managed-live and
bare mountpoints still go there.
EOF
    exit 2
}

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd -- "$script_dir/.." && pwd)"

legacy() {
    command -v python3 >/dev/null || { echo "python3 is required for --legacy" >&2; exit 2; }
    exec python3 -u "$script_dir/fuse-acceptance.py" "$@"
}

# The reference run is what CI runs, on the debug build it already has; an
# account run measures throughput, so it gets an optimised build.
suite() {
    local profile=()
    [[ " $* " == *" --offline-only "* ]] || profile=(--release)
    cd "$repo"
    # The first build takes minutes; cargo's own progress shows that it runs.
    echo "building pdfs-acceptance${profile:+ (release)}..." >&2
    exec cargo run --locked "${profile[@]}" -p pdfs-acceptance -- "$@"
}

case "${1:-}" in
    -h|--help) usage ;;
    --legacy)
        shift
        legacy "$@"
        ;;
    --live|--managed-live|--account)
        echo "note: $1 is the Python runner's; running it (see --legacy)" >&2
        legacy "$@"
        ;;
    ""|-*)
        suite "$@"
        ;;
    *)
        # Bare mountpoints: the Python runner's compatibility form, with its
        # refusal of a path that is not a FUSE mount.
        mountpoints=()
        while (( $# > 0 )) && [[ "$1" != -* ]]; do
            mountpoints+=("$1")
            shift
        done
        command -v findmnt >/dev/null || { echo "findmnt is required for mountpoints" >&2; exit 2; }
        for mountpoint in "${mountpoints[@]}"; do
            [[ -d "$mountpoint" ]] || { echo "not a directory: $mountpoint" >&2; exit 2; }
        done
        fstype="$(findmnt -T "${mountpoints[0]}" -n -o FSTYPE | head -n 1)"
        [[ "$fstype" == fuse* ]] || {
            echo "refusing primary non-FUSE path ${mountpoints[0]} (type: ${fstype:-unknown})" >&2
            exit 2
        }
        legacy --live "${mountpoints[@]}" "$@"
        ;;
esac
