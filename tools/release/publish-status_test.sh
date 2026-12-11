#!/usr/bin/env bash
# Oracle for tools/release/publish-status.sh. The release job runs only on a
# tag, so its verdicts are exercised here; the plant control
# release-publish-failure-flagged covers the failed-channel case end to end.
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT

fails=0
case_() { # case_ <name> <expected rc> <expected output regex> <file content>
  printf '%b' "$4" > "$T/in"
  out="$(GITHUB_STEP_SUMMARY="$T/summary" bash "$HERE/publish-status.sh" "$T/in" 2>&1)"
  rc=$?
  if [ "$rc" = "$2" ] && printf '%s\n' "$out" | grep -Eq "$3"; then
    echo "  ok   $1"
  else
    echo "  FAIL $1: expected rc=$2 matching /$3/, got rc=$rc:"
    printf '%s\n' "$out" | sed 's/^/       /'
    fails=$((fails + 1))
  fi
}

case_ "all channels published passes" 0 '^all 2 publish channels published$' \
  'vscode-marketplace=success\nopen-vsx=success\n'
case_ "a failed channel fails" 1 '^::error::open-vsx publish did not succeed \(failure\)' \
  'vscode-marketplace=success\nopen-vsx=failure\n'
case_ "a skipped channel fails" 1 '^::error::vscode-marketplace publish did not succeed \(skipped\)' \
  'vscode-marketplace=skipped\nopen-vsx=success\n'
case_ "a channel with no result fails" 1 '^::error::open-vsx publish did not succeed \(no result\)' \
  'vscode-marketplace=success\nopen-vsx=\n'
case_ "an empty file fails closed" 1 '^::error::no publish channel listed' ''
case_ "comments only fails closed" 1 '^::error::no publish channel listed' '# nothing\n\n'
case_ "a malformed line fails" 1 "^::error::malformed publish-status line: 'open-vsx success'" \
  'vscode-marketplace=success\nopen-vsx success\n'
case_ "a last line without newline is read" 1 '^::error::open-vsx publish did not succeed \(failure\)' \
  'vscode-marketplace=success\nopen-vsx=failure'
case_ "the committed fixture passes" 0 '^all 2 publish channels published$' \
  "$(cat "$HERE/testdata/publish-status.txt")\n"

if [ "$fails" -gt 0 ]; then
  echo "$fails case(s) failed"
  exit 1
fi
echo "all publish-status cases passed"
