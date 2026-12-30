#!/usr/bin/env bash
# Into how many parts the diff-scoped mutation jobs split (ci.yml `mutants-plan`).
#
# Usage: mutants-plan.sh <name> <mutants> <seconds per mutant> <most parts>
# Prints, for $GITHUB_OUTPUT:
#   <name>_total=<mutants>  <name>_of=<parts>  <name>_parts=[0,1,...]
#
# Usage: mutants-plan.sh rounds <parts> <at once> <parts> <at once> <most rounds>
# Fails if the two jobs, one after the other, need more rounds than that.
#
# A part is planned for about 60 of its job's 90 minutes: 32 before its first
# mutant, on checkout, tools and the run without a mutant, and 28 for mutants.
# Measured 2026-12-30 on a busy server at low priority, 7 parts at once: 17
# minutes to the first mutant of rivet-core, more than 24 for rivet-cli.
#
# There is always at least one part, so that a diff without a mutant is
# still looked at by the job. More parts than the limit is an error and not a
# longer run: a part that does not end in time is red anyway.
set -euo pipefail
if [ "${1-}" = rounds ]; then
  [ $# = 6 ] || { echo "::error::mutants-plan: rounds takes five numbers" >&2; exit 1; }
  for n in "${@:2}"; do
    case "$n" in '' | *[!0-9]* | 0) echo "::error::mutants-plan: '$n' is not a number above 0" >&2; exit 1 ;; esac
  done
  rounds=$((($2 + $3 - 1) / $3 + ($4 + $5 - 1) / $5))
  if [ "$rounds" -gt "$6" ]; then
    echo "::error::the mutation jobs need $rounds rounds, the limit is $6; split the pull request" >&2
    exit 1
  fi
  echo "$rounds of at most $6 rounds"
  exit 0
fi
name="${1:?name}" total="${2-}" seconds="${3:?seconds per mutant}" most="${4:?most parts}"
for n in "$total" "$seconds" "$most"; do
  case "$n" in '' | *[!0-9]*) echo "::error::mutants-plan: '$n' is not a number" >&2; exit 1 ;; esac
done
[ "$seconds" -gt 0 ] || { echo "::error::mutants-plan: 0 seconds per mutant" >&2; exit 1; }
per=$(((60 - 32) * 60 / seconds))
[ "$per" -gt 0 ] || { echo "::error::mutants-plan: a mutant of $seconds s does not fit a part" >&2; exit 1; }
of=$(((total + per - 1) / per))
[ "$of" -gt 0 ] || of=1
if [ "$of" -gt "$most" ]; then
  echo "::error::$name: $total mutants need $of parts of $per, the limit is $most; split the pull request" >&2
  exit 1
fi
echo "${name}_total=$total"
echo "${name}_of=$of"
echo "${name}_parts=[$(seq -s, 0 $((of - 1)) | sed 's/,$//')]"
