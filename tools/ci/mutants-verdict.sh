#!/usr/bin/env bash
# One verdict over all parts of a diff-scoped mutation run (ci.yml
# `mutants-verdict`).
#
# Usage: mutants-verdict.sh <reports> <name> <parts> <mutants>
#   reports  a folder with one folder <name>-<part>-of-<parts> for each part,
#            each with `exit-status` and, unless it had no mutant,
#            `mutants.out/` as cargo-mutants wrote it
#   mutants  what mutants-plan.sh counted for the whole diff
#
# Green only if every part is there, cargo-mutants ended by itself in each,
# all planned mutants were tried, and none survived. A part that is missing or
# broke off is red, never a smaller sum.
set -uo pipefail
dir="${1:?reports}" name="${2:?name}" of="${3:?parts}" total="${4:?mutants}"
bad=0
err() { echo "::error::mutation testing, $name: $*"; bad=1; }
for n in "$of" "$total"; do
  case "$n" in '' | *[!0-9]*) err "'$n' is not a number"; exit 1 ;; esac
done
[ "$of" -gt 0 ] || { err "no parts were planned"; exit 1; }

tried=0 caught=0 missed=0 timeout=0 unviable=0
for ((part = 0; part < of; part++)); do
  p="$dir/$name-$part-of-$of"
  status="$(cat "$p/exit-status" 2>/dev/null)" || { err "part $part of $of is missing"; continue; }
  # 0 all caught, 2 some survived, 3 some ran out of time. Anything else,
  # such as 4 (the tests fail without a mutant), is no result.
  case "$status" in 0 | 2 | 3) ;; *) err "part $part of $of ended with status '$status'"; continue ;; esac
  o="$p/mutants.out/outcomes.json"
  if [ ! -f "$o" ]; then
    [ "$status" = 0 ] || err "part $part of $of has no outcomes.json"
    continue
  fi
  if ! n="$(jq -er '[.total_mutants,.caught,.missed,.timeout,.unviable]
      | if all(type == "number") then join(" ") else error("no numbers") end' "$o" 2>/dev/null)"; then
    err "part $part of $of has an outcomes.json that cannot be read"
    continue
  fi
  read -r t c m x u <<< "$n"
  [ $((c + m + x + u)) = "$t" ] || err "part $part of $of tried $((c + m + x + u)) of its $t mutants"
  tried=$((tried + c + m + x + u)) caught=$((caught + c)) missed=$((missed + m))
  timeout=$((timeout + x)) unviable=$((unviable + u))
  if [ "$m" -gt 0 ]; then cat "$p/mutants.out/missed.txt" 2>/dev/null; fi
done
echo "$name: $total planned, $tried tried in $of part(s): $caught caught, $missed survived, $timeout timed out, $unviable did not build"
[ "$tried" = "$total" ] || err "$tried of $total planned mutants were tried"
[ "$missed" = 0 ] || err "$missed mutant(s) survived in code this change touches; add tests"
exit "$bad"
