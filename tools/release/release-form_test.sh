#!/usr/bin/env bash
# Tests of release-form.sh with a stand-in for gh. Each red case must stop, and
# must leave a published release as it was.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SCRIPT="${SCRIPT:-$HERE/release-form.sh}"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP:?}"' EXIT
pass=0; fail=0; n=0
SHA=1111111111111111111111111111111111111111

# The stand-in keeps each release in state/<id>/: tag, draft, author, body,
# files/. It answers through jq, so the filters in the script are run for real.
# A deleted release moves to state/gone/.
mkdir "${TMP}/bin"
cat > "${TMP}/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
S="$STATE"
json() { jq -n --argjson id "$1" --arg t "$(cat "$S/$1/tag")" --argjson d "$(cat "$S/$1/draft")" \
  --arg a "$(cat "$S/$1/author")" --arg b "$(cat "$S/$1/body")" \
  '{id: $id, tag_name: $t, draft: $d, author: {login: $a}, body: $b, html_url: ("page/" + $t)}'; }
filter=. method=GET path='' ; args=("$@")
for ((i = 1; i < ${#args[@]}; i++)); do
  case "${args[i]}" in
    --jq) filter="${args[++i]}" ;; --method) method="${args[++i]}" ;; -F) i=$((i + 1)) ;;
    --paginate) ;; *) [ -n "$path" ] || path="${args[i]}" ;;
  esac
done
if [ "$1 $2" = "release create" ]; then
  id=900; mkdir -p "$S/$id/files"; echo "$3" > "$S/$id/tag"; echo false > "$S/$id/draft"
  echo 'github-actions[bot]' > "$S/$id/author"; : > "$S/$id/body"
  while [ $# -gt 0 ]; do
    case "$1" in
      --draft) echo true > "$S/$id/draft" ;;
      --notes-file) [ -n "${NOBODY:-}" ] || cp "$2" "$S/$id/body"; shift ;;
      "./${LOSE:-}") ;;
      "./${SWAP:-}") echo other > "$S/$id/files/$1" ;;
      ./*) cp "$1" "$S/$id/files/" ;;
    esac
    shift
  done
  exit 0
fi
[ -z "${OFFLINE:-}" ] || exit 1
path="${path#repos/o/r/}"; path="${path%%\?*}"
[ -z "${NOLIST:-}" ] || [ "$path" != releases ] || exit 1
case "$method $path" in
  "GET commits/refs/tags/"*) [ -e "$S/tags/${path##*/}" ] || exit 1
    jq -n --arg s "$(cat "$S/tags/${path##*/}")" '{sha: $s}' | jq -r "$filter" ;;
  "GET releases") for d in "$S"/[0-9]*/; do if [ -d "$d" ]; then json "$(basename "$d")"; fi; done | jq -s . | jq -r "$filter" ;;
  "GET releases/"*/assets) id="${path#releases/}"; id="${id%/assets}"
    for f in "$S/$id/files"/*; do
      jq -n --arg n "$(basename "$f")" --arg h "sha256:$(sha256sum "$f" | cut -c1-64)" '{name: $n, digest: $h}'
    done | jq -s . | jq -r "$filter" ;;
  "GET releases/"*) json "${path##*/}" | jq -r "$filter" ;;
  "DELETE releases/"*) mkdir -p "$S/gone"; mv "$S/${path##*/}" "$S/gone/" ;;
  "PATCH releases/"*) echo false > "$S/${path##*/}/draft"; json "${path##*/}" | jq -r "$filter" ;;
  *) echo "stand-in: $method $path?" >&2; exit 9 ;;
esac
GH
chmod +x "${TMP}/bin/gh"

# A new state with the tag v1.2.3, and a folder with two files and their sums.
new() {
  n=$((n + 1)); STATE="${TMP}/s$n"; DIR="${TMP}/d$n"; TEXT="${TMP}/text$n"; export STATE
  mkdir -p "$STATE/tags" "$DIR"; echo "$SHA" > "$STATE/tags/v1.2.3"
  printf '# Release note v1.2.3\n\nwords\n' > "$TEXT"
  echo a > "$DIR/a.tar.gz"; echo b > "$DIR/b.vsix"
  (cd "$DIR" && sha256sum ./* > SHA256SUMS.txt && echo sig > SHA256SUMS.txt.sig)
}
# release <id> <tag> <draft> [author]
release() {
  mkdir -p "$STATE/$1/files"; echo "$2" > "$STATE/$1/tag"; echo "$3" > "$STATE/$1/draft"
  echo "${4:-github-actions[bot]}" > "$STATE/$1/author"; echo old > "$STATE/$1/body"
  echo old > "$STATE/$1/files/old.tar.gz"
}

# expect <ok|red> <name> <text in the output> <ref> <arguments of the script>
expect() {
  local want="$1" name="$2" text="$3" ref="$4" got=ok out; shift 4
  out="$(PATH="${TMP}/bin:$PATH" GITHUB_REPOSITORY=o/r GITHUB_REF="$ref" GITHUB_SHA="$SHA" bash "$SCRIPT" "$@" 2>&1)" || got=red
  if [ "$got" = "$want" ] && grep -qF -- "$text" <<<"$out"; then pass=$((pass + 1)); echo "  ok   $name"
  else fail=$((fail + 1)); echo "  FAIL $name: $got"; echo "$out"; fi
}
holds() { if "${@:2}"; then pass=$((pass + 1)); echo "  ok   $1"; else fail=$((fail + 1)); echo "  FAIL $1"; fi; }
T=refs/tags/v1.2.3

new; expect ok  "a new version tag" "not published yet" $T tag
new; expect red "a branch" "no version tag" refs/heads/main tag
new; expect red "a branch that looks like a version" "no version tag" refs/heads/v1.2.3 tag
new; expect red "a tag of another form" "no version tag" refs/tags/v1.2.3-rc1 tag
new; expect red "a tag that does not exist" "does not exist" refs/tags/v9.9.9 tag
new; echo 2222 > "$STATE/tags/v1.2.3"; expect red "the tag was moved" "but this run built" $T tag
new; release 5 v1.2.3 false; expect red "a published release" "already published" $T tag
new; release 5 v1.2.3 true;  expect ok  "only a draft" "not published yet" $T tag
new; release 5 v1.2.3 true somebody; expect red "a draft of somebody else" "written by somebody" $T tag
new; release 5 v1.2.2 false; expect ok  "another version is published" "not published yet" $T tag
new; OFFLINE=1 expect red "GitHub does not answer" "does not exist" $T tag
new; NOLIST=1 expect red "the releases cannot be read" "cannot read the releases" $T tag

new; expect ok "publish" "page/v1.2.3" $T publish "$DIR" "$TEXT"
holds "  it is public, with all files" test "$(cat "$STATE/900/draft") $(find "$STATE/900/files" -type f | wc -l | tr -d ' ')" = "false 4"
new; release 5 v1.2.3 false; expect red "publish over a published release" "already published" $T publish "$DIR" "$TEXT"
holds "  it has its old file only" test "$(ls "$STATE/5/files") $(cat "$STATE/5/draft")" = "old.tar.gz false"
holds "  nothing was created" test ! -e "$STATE/900"
new; release 5 v1.2.3 true; release 6 v1.2.2 true; expect ok "an old draft is replaced as a whole" "page/v1.2.3" $T publish "$DIR" "$TEXT"
holds "  the old draft is gone" test ! -e "$STATE/5"
holds "  the draft of another version stays" test -e "$STATE/6"
new; release 5 v1.2.3 true somebody; expect red "publish over somebody's draft" "written by somebody" $T publish "$DIR" "$TEXT"
holds "  the draft stays" test -e "$STATE/5/files/old.tar.gz"
new; echo c > "$DIR/c.zip"; expect red "a file that the sums do not name" "differ" $T publish "$DIR" "$TEXT"
holds "  nothing was created" test ! -e "$STATE/900"
new; echo x > "$DIR/a.tar.gz"; expect red "a file from another build" "checksum" $T publish "$DIR" "$TEXT"
new; mv "$DIR/b.vsix" "$TMP/away"; expect red "a file in the sums is missing" "checksum" $T publish "$DIR" "$TEXT"
new; LOSE=b.vsix expect red "the draft lost a file" "stays a draft" $T publish "$DIR" "$TEXT"
holds "  it is not public" test "$(cat "$STATE/900/draft")" = true
new; SWAP=a.tar.gz expect red "the draft holds another file" "stays a draft" $T publish "$DIR" "$TEXT"
holds "  it is not public" test "$(cat "$STATE/900/draft")" = true
new; echo "a list of pull requests" > "$TEXT"; expect red "a text without the release note" "does not start with" $T publish "$DIR" "$TEXT"
holds "  nothing was created" test ! -e "$STATE/900"
new; NOBODY=1 expect red "the draft lost its text" "stays a draft" $T publish "$DIR" "$TEXT"
holds "  it is not public" test "$(cat "$STATE/900/draft")" = true

echo "${pass} passed, ${fail} failed"
[ "$fail" = 0 ]
