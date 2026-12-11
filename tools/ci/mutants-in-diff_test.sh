#!/usr/bin/env bash
# Oracle for tools/ci/mutants-in-diff.sh, the diff-scoped mutation gate.
# A fake `cargo` on PATH plays cargo-mutants: it writes the report a case
# needs and exits with the case's status, so every verdict branch runs in
# seconds. The plant control mutation-gate-surviving-mutant covers the real
# cargo-mutants end to end.
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/bin"
cat > "$T/bin/cargo" <<'FAKE'
#!/usr/bin/env bash
# FAKE_REPORT: none | clean | missed ; FAKE_STATUS: exit code
case "${FAKE_REPORT:-none}" in
  clean)  mkdir -p mutants-out/mutants.out && echo '{}' > mutants-out/mutants.out/outcomes.json ;;
  missed) mkdir -p mutants-out/mutants.out && echo '{}' > mutants-out/mutants.out/outcomes.json \
            && echo 'rivet-core/src/lib.rs:1:1: replace f -> bool with true' > mutants-out/mutants.out/missed.txt ;;
esac
exit "${FAKE_STATUS:-0}"
FAKE
chmod +x "$T/bin/cargo"

fails=0
case_() { # case_ <name> <diff: empty|some> <report> <status> <expected rc> <regex>
  rm -rf "$T/w" && mkdir -p "$T/w"
  if [ "$2" = some ]; then echo '+fn f() {}' > "$T/w/d.diff"; else : > "$T/w/d.diff"; fi
  out="$(cd "$T/w" && PATH="$T/bin:$PATH" FAKE_REPORT="$3" FAKE_STATUS="$4" \
    bash "$HERE/mutants-in-diff.sh" d.diff rivet-core 2>&1)"
  rc=$?
  if [ "$rc" = "$5" ] && printf '%s\n' "$out" | grep -Eq "$6"; then
    echo "  ok   $1"
  else
    echo "  FAIL $1: expected rc=$5 matching /$6/, got rc=$rc:"
    printf '%s\n' "$out" | sed 's/^/       /'
    fails=$((fails + 1))
  fi
}

case_ "an empty diff passes without running" empty none 0 0 'nothing to mutate'
case_ "no mutants in scope (exit 0, no report) passes" some none 0 0 'no mutants in rivet-core'
case_ "a crash without a report fails" some none 101 1 "no mutants-out/mutants.out/outcomes.json and cargo-mutants exited '101'"
case_ "all caught passes" some clean 0 0 'Surviving mutants in rivet-core \(diff-scoped\): 0$'
case_ "a missed mutant fails" some missed 2 1 '::error::1 mutant\(s\) survived'
case_ "a timed-out mutant with none missed passes" some clean 3 0 'Surviving mutants in rivet-core \(diff-scoped\): 0$'
case_ "a failed baseline with a report fails" some clean 4 1 'exited 4 with a report present'
case_ "a usage error with a report fails" some clean 1 1 'exited 1 with a report present'
case_ "a missed list with exit 0 still fails" some missed 0 1 '::error::1 mutant\(s\) survived'

if [ "$fails" -gt 0 ]; then
  echo "$fails case(s) failed"
  exit 1
fi
echo "all mutants-in-diff cases passed"
