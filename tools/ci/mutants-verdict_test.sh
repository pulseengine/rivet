#!/usr/bin/env bash
# Oracle for mutants-plan.sh and mutants-verdict.sh. Most cases are negative
# controls: a part that is missing or broke off must be red.
# rivet: verifies REQ-299
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0 n=0
part() { # part <run> <part> <of> <status> [caught missed timeout unviable [total]]
  local p="$tmp/$1/core-$2-of-$3"; mkdir -p "$p"; echo "$4" > "$p/exit-status"
  [ $# -gt 4 ] || return 0
  mkdir -p "$p/mutants.out"
  printf '{"outcomes":[],"total_mutants":%s,"caught":%s,"missed":%s,"timeout":%s,"unviable":%s}' \
    "${9:-$(($5 + $6 + $7 + $8))}" "$5" "$6" "$7" "$8" > "$p/mutants.out/outcomes.json"
  if [ "$6" -gt 0 ]; then echo "src/a.rs:1:1: replace f -> bool with true" > "$p/mutants.out/missed.txt"; fi
}
expect() { # expect <pass|fail> <text> <run> <parts> <mutants> <name>
  local got=pass; n=$((n + 1)); mkdir -p "$tmp/$3"
  bash "$HERE/mutants-verdict.sh" "$tmp/$3" core "$4" "$5" > "$tmp/log" 2>&1 || got=fail
  if [ "$got" = "$1" ] && grep -qF "$2" "$tmp/log"; then echo "  ok   $6"
  else echo "  FAIL $6 (expected $1 with '$2', got $got)"; sed 's/^/       | /' "$tmp/log"; fails=$((fails + 1)); fi
}
echo "mutants-verdict.sh:"
part ok 0 2 0 5 0 0 1; part ok 1 2 3 3 0 1 0
expect pass "10 planned, 10 tried in 2 part(s): 8 caught, 0 survived, 1 timed out" ok 2 10 "all parts there, nothing survived"
part none 0 1 0
expect pass "0 planned, 0 tried" none 1 0 "a diff without a mutant"
part surv 0 2 0 5 0 0 0; part surv 1 2 2 4 1 0 0
expect fail "1 mutant(s) survived" surv 2 10 "a planted survivor in the second part"
part miss 0 2 0 5 0 0 0
expect fail "part 1 of 2 is missing" miss 2 10 "the second part is missing"
expect fail "part 1 of 2 is missing" miss 2 5 "missing, and the sum fits all the same"
part base 0 2 0 5 0 0 0; part base 1 2 4 0 0 0 0
expect fail "ended with status '4'" base 2 5 "the tests fail without a mutant"
part dec 0 1 4 0 0 0 0 5
expect fail "ended with status '4'" dec 1 5 "5 found, the run without a mutant timed out, 0 tried"
part rep 0 1 4 5 0 0 0
expect fail "ended with status '4'" rep 1 5 "status 4 with a report that looks complete"
part cut 0 2 0 5 0 0 0; part cut 1 2 0 2 0 0 0 5
expect fail "tried 2 of its 5 mutants" cut 2 10 "a part broke off"
part few 0 2 0 5 0 0 0; part few 1 2 0
expect fail "5 of 10 planned mutants were tried" few 2 10 "a part tried nothing"
part twice 0 1 0 5 0 0 0
expect fail "5 of 4 planned" twice 1 4 "more were tried than planned"
part bad 0 1 0 1 0 0 0; echo '{' > "$tmp/bad/core-0-of-1/mutants.out/outcomes.json"
expect fail "cannot be read" bad 1 1 "a report that is no JSON"
part gone 0 1 2
expect fail "has no outcomes.json" gone 1 0 "survivors reported, but no report"
expect fail "no parts were planned" ok 0 0 "a plan without parts"
expect fail "is not a number" ok "x" 10 "a plan that is no number"

echo "mutants-plan.sh:"
plan() { # plan <expected output or error text> <arguments...>
  local want="$1"; shift; n=$((n + 1))
  out="$(bash "$HERE/mutants-plan.sh" "$@" 2>&1 | tr '\n' ' ')"
  case "$out" in *"$want"*) echo "  ok   $*" ;; *) echo "  FAIL $*: $out"; fails=$((fails + 1)) ;; esac
}
plan "core_total=0 core_of=1 core_parts=[0] " core 0 150 24
plan "core_total=11 core_of=1 core_parts=[0] " core 11 150 24
plan "core_total=12 core_of=2 core_parts=[0,1] " core 12 150 24
plan "core_of=18 core_parts=[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17] " core 191 150 24
plan "cli_total=2 cli_of=1 cli_parts=[0] " cli 2 600 8
plan "cli_total=3 cli_of=2 cli_parts=[0,1] " cli 3 600 8
plan "cli_of=8 " cli 16 600 8
plan "split the pull request" cli 17 600 8
plan "core_of=24 " core 264 150 24
plan "split the pull request" core 265 150 24
plan "does not fit a part" core 5 1681 40
plan "is not a number" core "" 100 40
plan "is not a number" core x 100 40
plan "2 of at most 5 rounds" rounds 1 6 1 2 5
plan "4 of at most 5 rounds" rounds 18 6 1 2 5
plan "5 of at most 5 rounds" rounds 24 6 2 2 5
plan "5 of at most 5 rounds" rounds 6 6 8 2 5
plan "need 6 rounds, the limit is 5; split the pull request" rounds 24 6 3 2 5
plan "need 6 rounds, the limit is 5; split the pull request" rounds 7 6 8 2 5
plan "is not a number above 0" rounds "" 6 1 2 5
plan "takes five numbers" rounds 1 6 1 2
echo "$((n - fails)) of $n cases as expected"
[ "$fails" = 0 ]
