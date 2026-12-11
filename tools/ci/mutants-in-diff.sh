#!/usr/bin/env bash
# Diff-scoped mutation gate: run cargo-mutants over the code DIFF changes in
# the named packages and fail when a mutant survives.
#
#   usage: tools/ci/mutants-in-diff.sh DIFF PKG...
#
# The mutants-core-pr job in .github/workflows/ci.yml (a CI Gate need in the
# merge queue, rivet-mutants-gate 2026-12-10) runs exactly this script, and
# the plant control `mutation-gate-surviving-mutant` in ci-controls.toml runs
# it on a planted untested function, which must turn it red. Keeping the run
# and the verdict in one file is what lets the control test the gate rather
# than a copy of it.
#
# Exit codes: 0 nothing to mutate, or every mutant caught; 1 a mutant
# survived, or the evidence is missing or void (cargo-mutants crashed, its
# output layout changed, or its unmutated baseline failed so no mutant was
# tested). Output goes to ./mutants-out (the job uploads
# mutants-out/mutants.out/).
#
# MUTANTS_TIMEOUT (seconds, default 60) is cargo-mutants' --timeout, which
# also bounds the unmutated baseline. The gate uses the default; the plant
# control raises it because it builds from scratch on a slower runner.
set -u

if [ "$#" -lt 2 ]; then
  echo "usage: $0 DIFF PKG..." >&2
  exit 2
fi
diff_file=$1
shift
pkgs=("$@")
REPORT=mutants-out/mutants.out

if [ ! -s "$diff_file" ]; then
  echo "no Rust changes in this diff — nothing to mutate, nothing to check"
  exit 0
fi

pkg_args=()
for p in "${pkgs[@]}"; do pkg_args+=(-p "$p"); done

# #590 memory guard: cap address space at 48 GiB so a memory-runaway mutant
# aborts ENOMEM process-local instead of OOM-killing the shared host. Linux
# only (macOS refuses `ulimit -v`); a local run elsewhere goes uncapped.
# cargo-mutants' own exit status is recorded and checked below: without a
# report it tells "ran fine, nothing in scope" apart from "crashed"; with one
# it must say the mutants were actually tested.
(
  if [ "$(uname -s)" = Linux ]; then ulimit -v 50331648 || exit 99; fi
  cargo mutants "${pkg_args[@]}" --timeout "${MUTANTS_TIMEOUT:-60}" --jobs 1 --output mutants-out --in-diff "$diff_file" -- --lib
)
STATUS=$?
echo "cargo-mutants exit status: $STATUS"
if [ "$STATUS" = 99 ]; then
  echo "::error::could not set the #590 memory cap (ulimit -v); refusing to run mutants uncapped on a shared host"
  exit 1
fi

if [ ! -f "$REPORT/outcomes.json" ]; then
  if [ "$STATUS" = 0 ]; then
    echo "cargo-mutants exited 0 and wrote no report: this diff contains no mutants in ${pkgs[*]} (the changed code lives in another crate). Nothing for this gate to check."
    echo "NOTE: rivet-cli changes are covered by the sibling mutants-cli gate."
    exit 0
  fi
  echo "::error::no $REPORT/outcomes.json and cargo-mutants exited '$STATUS' — it crashed or its output layout changed; refusing to report a pass over missing evidence"
  ls -R mutants-out 2>/dev/null || echo "(no mutants-out/ at all)"
  exit 1
fi

# A report alone is not enough: exit 4 means the unmutated baseline failed
# or timed out, so no mutant was tested. The gate accepts a report only with
# 0 (all caught), 2 (a mutant missed, counted below) or 3 (a mutant timed
# out).
case "$STATUS" in
  0 | 2 | 3) ;;
  *)
    echo "::error::cargo-mutants exited $STATUS with a report present (4 = the unmutated baseline failed or timed out, so no mutant was tested); refusing to report a pass"
    exit 1
    ;;
esac

MISSED=0
if [ -f "$REPORT/missed.txt" ]; then
  MISSED=$(wc -l < "$REPORT/missed.txt" | tr -d ' ')
fi
echo "Surviving mutants in ${pkgs[*]} (diff-scoped): $MISSED"
if [ "$MISSED" -gt 0 ]; then
  echo "::error::$MISSED mutant(s) survived in code this diff changed — add tests to kill them"
  head -30 "$REPORT/missed.txt"
  exit 1
fi
