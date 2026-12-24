#!/usr/bin/env bash
# install_rivet.sh <version tag> <folder>
#
# Install a released rivet binary into <folder>, after two checks:
#   1. cosign: SHA256SUMS.txt was signed by rivet's release.yml for this tag;
#   2. sha256: the archive is the one that SHA256SUMS.txt names.
# Nothing is unpacked before both hold. There is no way to skip one: without
# cosign on the runner this stops.
#
# Exit: 0 installed; 1 a check failed or a file is missing; 2 usage, an
# unsupported platform, or no cosign.
#
# RIVET_DOWNLOAD_BASE replaces the address of the releases (for the test).
set -euo pipefail

if [ $# -ne 2 ]; then
    echo "usage: install_rivet.sh <version tag> <folder>" >&2
    exit 2
fi
version="$1" into="$2"
base="${RIVET_DOWNLOAD_BASE:-https://github.com/pulseengine/rivet/releases/download}"

if ! [[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "::error::rivet-version '$version' is not a release tag such as v0.44.1 (or 'source')" >&2
    exit 2
fi
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target="x86_64-unknown-linux-gnu" ;;
    Linux-aarch64) target="aarch64-unknown-linux-gnu" ;;
    Darwin-arm64) target="aarch64-apple-darwin" ;;
    Darwin-x86_64)
        echo "Unsupported platform: Intel macOS. rivet ships no x86_64-apple-darwin build; use an Apple Silicon or Linux runner, or rivet-version: source." >&2
        exit 2
        ;;
    *)
        echo "Unsupported platform: $(uname -s)-$(uname -m)" >&2
        exit 2
        ;;
esac
if ! command -v cosign >/dev/null 2>&1; then
    echo "::error::cosign is not on this runner, so the signature of rivet $version cannot be checked. Nothing was installed." >&2
    exit 2
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fetch() {
    # -f and the exit code are not enough: some curl versions return 0 for a
    # failed download with --retry. The checks below read the file itself.
    if ! curl -fsSL --retry 3 -o "$work/$1" "$base/$version/$1" || ! [ -s "$work/$1" ]; then
        echo "::error::cannot download $base/$version/$1" >&2
        exit 1
    fi
}

archive="rivet-${version}-${target}.tar.gz"
fetch SHA256SUMS.txt
fetch SHA256SUMS.txt.cosign.bundle
fetch "$archive"

if ! cosign verify-blob \
    --certificate-identity "https://github.com/pulseengine/rivet/.github/workflows/release.yml@refs/tags/${version}" \
    --certificate-oidc-issuer https://token.actions.githubusercontent.com \
    --bundle "$work/SHA256SUMS.txt.cosign.bundle" \
    "$work/SHA256SUMS.txt"; then
    echo "::error::SHA256SUMS.txt of rivet $version has no valid signature of rivet's release workflow. Nothing was installed." >&2
    exit 1
fi

# The list names files as `./name`, `*name` or `name`.
want="$(awk -v name="$archive" '{ file = $2; sub(/^[*]/, "", file); sub(/^[.]\//, "", file); if (file == name) print $1 }' "$work/SHA256SUMS.txt")"
if ! [[ "$want" =~ ^[0-9a-f]{64}$ ]]; then
    echo "::error::SHA256SUMS.txt of rivet $version does not name $archive exactly once. Nothing was installed." >&2
    exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
    have="$(sha256sum "$work/$archive")"
else
    have="$(shasum -a 256 "$work/$archive")"
fi
have="${have%% *}"
if [ "$have" != "$want" ]; then
    echo "::error::$archive has sha256 $have, but SHA256SUMS.txt says $want. Nothing was installed." >&2
    exit 1
fi

mkdir -p "$work/out" "$into"
tar -xzf "$work/$archive" -C "$work/out"
install -m 0755 "$work/out/rivet" "$into/rivet"
echo "rivet $version: signature and sha256 checked, installed in $into"
