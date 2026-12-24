#!/usr/bin/env bash
# cross-pins.sh <target> [Cross.toml]
#
# Print the container that Cross.toml names for <target>, by checksum. Exit 1
# if it names none: cross would then take the newest image without a word.
set -euo pipefail
target="${1:?usage: cross-pins.sh <target> [Cross.toml]}"
file="${2:-$(dirname "${BASH_SOURCE[0]}")/../../Cross.toml}"
image="$(awk -v want="[target.${target}]" '
    /^\[/ { here = ($0 == want) }
    here && /^image = "/ { sub(/^image = "/, ""); sub(/".*/, ""); print }
' "$file")"
if ! [[ "$image" =~ ^ghcr\.io/cross-rs/${target}@sha256:[0-9a-f]{64}$ ]]; then
    echo "::error::Cross.toml names no container by checksum for $target" >&2
    exit 1
fi
echo "$image"
