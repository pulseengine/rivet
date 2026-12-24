#!/usr/bin/env bash
# Test of cross-pins.sh, and that every target release.yml builds with cross
# has its container in Cross.toml.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail=0
sum="$(printf 'a%.0s' {1..64})"
t=aarch64-unknown-linux-musl
try() { # <name> <exit code> <Cross.toml text>
    local rc=0
    printf '%b' "$3" > "$tmp/Cross.toml"
    bash tools/release/cross-pins.sh "$t" "$tmp/Cross.toml" >/dev/null 2>&1 || rc=$?
    if [ "$rc" -eq "$2" ]; then echo "  PASS: $1"; else echo "  FAIL: $1: rc $rc, expected $2"; fail=1; fi
}
try "a checksum" 0 "[target.$t]\nimage = \"ghcr.io/cross-rs/$t@sha256:$sum\"\n"
try "no entry" 1 "[target.x86_64-unknown-linux-musl]\nimage = \"ghcr.io/cross-rs/$t@sha256:$sum\"\n"
try "a name with a tag" 1 "[target.$t]\nimage = \"ghcr.io/cross-rs/$t:main\"\n"
try "a short checksum" 1 "[target.$t]\nimage = \"ghcr.io/cross-rs/$t@sha256:${sum%a}\"\n"
try "the image of another target" 1 "[target.$t]\nimage = \"ghcr.io/cross-rs/x86_64-unknown-linux-musl@sha256:$sum\"\n"

targets="$(awk '/- target: / { t = $3 } /^ +cross: true/ { print t }' .github/workflows/release.yml)"
[ -n "$targets" ] || { echo "  FAIL: no target with 'cross: true' found in release.yml"; fail=1; }
for target in $targets; do
    if bash tools/release/cross-pins.sh "$target" >/dev/null; then echo "  PASS: $target"; else echo "  FAIL: $target"; fail=1; fi
done
exit $fail
