#!/usr/bin/env bash
#
# The two steps of release.yml that decide what the public sees.
#
#   release-form.sh tag
#       The run is for a tag vX.Y.Z that names this commit, and nothing is
#       published for it yet. First job of the release.
#   release-form.sh publish <folder> <text>
#       Upload the folder as a draft with the text, compare the draft with the
#       folder in both directions, by name and checksum, and only then publish.
#
# A published release is never touched: no file is added, replaced or deleted.
# A run that breaks off leaves at most a draft, and the next one replaces it as
# a whole. A draft that somebody else wrote stops the run.
#
# Reads GITHUB_REF, GITHUB_SHA and GITHUB_REPOSITORY, calls gh. Tested by
# release-form_test.sh with a stand-in for gh. After spar's script of this name.
set -euo pipefail

die() { echo "::error::$*" >&2; exit 1; }

: "${GITHUB_REPOSITORY:?}" "${GITHUB_REF:?}" "${GITHUB_SHA:?}"
[[ "$GITHUB_REF" =~ ^refs/tags/v[0-9]+\.[0-9]+\.[0-9]+$ ]] \
  || die "'$GITHUB_REF' is no version tag of the form refs/tags/vX.Y.Z"
TAG="${GITHUB_REF#refs/tags/}"
API="repos/${GITHUB_REPOSITORY}"
BOT='github-actions[bot]'
# shellcheck source=tools/release/release-note.sh
. "$(dirname "${BASH_SOURCE[0]}")/release-note.sh"

# Id, state and author of each release of this tag, one per line. A failing gh
# ends the script: "could not ask" is not "there is none".
releases() {
  gh api --paginate "${API}/releases?per_page=100" \
    --jq ".[] | select(.tag_name == \"${TAG}\") | \"\(.id) \(if .draft then \"draft\" else \"published\" end) \(.author.login)\""
}

refuse_published() {
  local found id state author
  found="$(releases)" || die "cannot read the releases of ${GITHUB_REPOSITORY}"
  DRAFTS=()
  while read -r id state author; do
    [ -n "$id" ] || continue
    [ "$state" = draft ] \
      || die "${TAG} is already published. A published release is never changed; use a new version."
    [ "$author" = "$BOT" ] \
      || die "release ${id} is a draft of ${TAG} written by ${author}; delete it by hand if it may go"
    DRAFTS+=("$id")
  done <<<"$found"
}

check_tag() {
  local commit
  commit="$(gh api "${API}/commits/refs/tags/${TAG}" --jq .sha)" || die "the tag ${TAG} does not exist"
  [ "$commit" = "$GITHUB_SHA" ] || die "the tag ${TAG} names ${commit}, but this run built ${GITHUB_SHA}"
}

# The checksum file names every file but itself and its own signature files,
# and each checksum is right.
check_sums() {
  local listed present
  [ -s SHA256SUMS.txt ] || die "no SHA256SUMS.txt"
  sha256sum --check --strict --quiet SHA256SUMS.txt || die "a checksum in SHA256SUMS.txt is wrong"
  listed="$(sed -E 's/^[0-9a-f]{64} [ *](\.\/)?//' SHA256SUMS.txt | LC_ALL=C sort)"
  present="$(find . -type f ! -name 'SHA256SUMS.txt*' | sed 's|^\./||' | LC_ALL=C sort)"
  [ "$listed" = "$present" ] || {
    diff <(echo "$listed") <(echo "$present") >&2 || true
    die "SHA256SUMS.txt (<) and the files (>) differ"
  }
}

publish() {
  local id found here there text="$2"
  body_carries_note "$(cat "$text")" || die "${text} does not start with the generated release note"
  text="$(cd "$(dirname "$text")" && pwd)/$(basename "$text")"
  cd "$1"
  check_sums
  check_tag
  refuse_published

  for id in ${DRAFTS[@]+"${DRAFTS[@]}"}; do
    # Asked again by id, right before it goes: only a draft of exactly this tag.
    [ "$(gh api "${API}/releases/${id}" --jq '"\(.draft) \(.tag_name)"')" = "true ${TAG}" ] \
      || die "release ${id} is not a draft of ${TAG}; nothing deleted"
    echo "delete the draft ${id} that an earlier run left"
    gh api --method DELETE "${API}/releases/${id}"
  done

  gh release create "$TAG" --repo "$GITHUB_REPOSITORY" --draft --verify-tag \
    --title "Rivet ${TAG}" --notes-file "$text" ./*

  found="$(releases)" || die "cannot read the draft back"
  [[ "$found" =~ ^([0-9]+)\ draft\ [^[:space:]]+$ ]] \
    || die "expected exactly one draft of ${TAG}, found: ${found:-none}"
  id="${BASH_REMATCH[1]}"

  here="$(sha256sum ./* | sed -E 's/^([0-9a-f]{64}) [ *]\.\/(.*)$/\2 sha256:\1/' | LC_ALL=C sort)"
  there="$(gh api --paginate "${API}/releases/${id}/assets?per_page=100" \
    --jq '.[] | "\(.name) \(.digest)"' | LC_ALL=C sort)" || die "cannot read the files of the draft"
  [ "$here" = "$there" ] || {
    diff <(echo "$here") <(echo "$there") >&2 || true
    die "the folder (<) and the draft (>) differ; ${TAG} stays a draft"
  }
  body_carries_note "$(gh api "${API}/releases/${id}" --jq .body)" \
    || die "the draft does not carry the generated release note; ${TAG} stays a draft"

  gh api --method PATCH "${API}/releases/${id}" -F draft=false --jq .html_url
}

case "${1:-}" in
  tag) check_tag; refuse_published; echo "${TAG} names this commit and is not published yet" ;;
  publish) publish "${2:?folder}" "${3:?text}" ;;
  *) die "usage: release-form.sh tag | publish <folder> <text>" ;;
esac
