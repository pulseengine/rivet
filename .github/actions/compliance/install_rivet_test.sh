#!/usr/bin/env bash
# Test of install_rivet.sh with planted releases and a planted cosign: what is
# not checked is not installed. The real signature is checked in release-pins.yml.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail=0

case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target="x86_64-unknown-linux-gnu" ;;
    Linux-aarch64) target="aarch64-unknown-linux-gnu" ;;
    Darwin-arm64) target="aarch64-apple-darwin" ;;
    *) echo "no released binary for this machine, so nothing can be tested here" >&2; exit 1 ;;
esac
sha() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

# A cosign that accepts a list signed as SIGNED, for the asked version only.
mkdir "$tmp/bin" "$tmp/nocosign"
cat > "$tmp/bin/cosign" <<'C'
#!/usr/bin/env bash
[ "$1" = verify-blob ] || exit 9
args="$*"
file="${*: -1}"
want="$(cat "$file.cosign.bundle")"
[ "$want" = "SIGNED $(cksum < "$file")" ] && [[ "$args" == *"@refs/tags/v1.2.3 "* ]]
C
chmod +x "$tmp/bin/cosign"
for tool in bash uname curl awk tar install mktemp rm mkdir cut shasum sha256sum perl env gzip; do
    path="$(command -v "$tool" || true)"
    [ -z "$path" ] || ln -s "$path" "$tmp/nocosign/$tool"
done

release() { # <case>: a whole and signed release v1.2.3
    dir="$tmp/$1/v1.2.3"
    mkdir -p "$dir" "$tmp/$1/in"
    printf '#!/bin/sh\necho rivet 1.2.3\n' > "$tmp/$1/in/rivet"
    chmod +x "$tmp/$1/in/rivet"
    archive="$dir/rivet-v1.2.3-$target.tar.gz"
    tar -czf "$archive" -C "$tmp/$1/in" .
    echo "$(sha "$archive")  ./rivet-v1.2.3-$target.tar.gz" > "$dir/SHA256SUMS.txt"
    sign
}
sign() { echo "SIGNED $(cksum < "$dir/SHA256SUMS.txt")" > "$dir/SHA256SUMS.txt.cosign.bundle"; }

expect() { # <name> <exit code> <text in the output> <case> [version] [PATH]
    local out rc=0 got=no
    out="$(PATH="${6:-$tmp/bin:$PATH}" RIVET_DOWNLOAD_BASE="file://$tmp/$4" \
        bash "$here/install_rivet.sh" "${5:-v1.2.3}" "$tmp/$4/to" 2>&1)" || rc=$?
    [ -e "$tmp/$4/to/rivet" ] && got=yes
    local want=no
    [ "$2" -ne 0 ] || want=yes
    if [ "$rc" -eq "$2" ] && [ "$got" = "$want" ] && [[ "$out" == *"$3"* ]]; then
        echo "  PASS: $1"
    else
        echo "  FAIL: $1: rc $rc (expected $2), installed $got (expected $want): $out"
        fail=1
    fi
}

release good
expect "a signed release is installed" 0 "signature and sha256 checked" good
[ "$("$tmp/good/to/rivet")" = "rivet 1.2.3" ] || { echo "  FAIL: not the binary of the archive"; fail=1; }
release digit
first="$(cut -c1 "$dir/SHA256SUMS.txt")"
other=0; [ "$first" != 0 ] || other=1
echo "$other$(cut -c2- "$dir/SHA256SUMS.txt")" > "$dir/SHA256SUMS.txt"
sign
expect "one digit of the checksum is another" 1 "but SHA256SUMS.txt says" digit
release swapped
echo more >> "$archive"
expect "another archive" 1 "but SHA256SUMS.txt says" swapped
release unsigned
echo "$(sha "$archive")  ./rivet-v1.2.3-$target.tar.gz " > "$dir/SHA256SUMS.txt"
expect "a list that was changed after signing" 1 "no valid signature" unsigned
release nobundle
rm "$dir/SHA256SUMS.txt.cosign.bundle"
expect "no signature" 1 "cannot download" nobundle
release unnamed
echo "$(sha "$archive")  ./other.tar.gz" > "$dir/SHA256SUMS.txt"
sign
expect "a list without the archive" 1 "does not name" unnamed
release twice
cat "$dir/SHA256SUMS.txt" "$dir/SHA256SUMS.txt" > "$tmp/list" && mv "$tmp/list" "$dir/SHA256SUMS.txt"
sign
expect "a list that names it twice" 1 "does not name" twice
release moved
mv "$tmp/moved/v1.2.3" "$tmp/moved/v1.2.4"
mv "$tmp/moved/v1.2.4/rivet-v1.2.3-$target.tar.gz" "$tmp/moved/v1.2.4/rivet-v1.2.4-$target.tar.gz"
expect "the release of another tag" 1 "no valid signature" moved v1.2.4
release nocosign
expect "no cosign on the runner" 2 "cosign is not on this runner" nocosign v1.2.3 "$tmp/nocosign"
release version
for version in main v1.2 v1.2.3-x ../v1.2.3; do
    expect "version '$version'" 2 "is not a release tag" version "$version"
done
exit $fail
