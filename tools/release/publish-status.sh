#!/usr/bin/env bash
# Report the result of every release publish channel and fail when one did
# not publish.
#
#   usage: tools/release/publish-status.sh FILE
#
# FILE holds one `channel=result` line per channel. result is `success`
# (published), or anything else: `failure`, `cancelled`, `skipped` (the job
# ran but published nothing, e.g. a missing token), or empty (the job never
# reported, e.g. it was skipped before its first step).
#
# The publish jobs in release.yml are continue-on-error, because
# release-npm.yml fires only on a `success` Release run. So a failed channel
# leaves the run green: Open VSX failed from v0.43.3 to v0.44.0 unseen. The
# publish-status job runs this script and turns such a failure into a red job
# with an error annotation on the run. The plant control
# release-publish-failure-flagged (ci-controls.toml) requires it to go red
# on a planted failed channel.
#
# Exit codes: 0 every channel published; 1 a channel did not, or FILE lists
# no channel (nothing compared is not a pass); 2 usage.
set -u

if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
  echo "usage: $0 FILE (one channel=result per line)" >&2
  exit 2
fi

summary=${GITHUB_STEP_SUMMARY:-/dev/null}
{
  echo "### Publish channels"
  echo
  echo "| channel | result |"
  echo "|---|---|"
} >> "$summary"

n=0
bad=0
while IFS= read -r line || [ -n "$line" ]; do
  case "$line" in '' | '#'*) continue ;; esac
  channel=${line%%=*}
  result=${line#*=}
  if [ "$channel" = "$line" ] || [ -z "$channel" ]; then
    echo "::error::malformed publish-status line: '$line' (expected channel=result)"
    bad=$((bad + 1))
    continue
  fi
  n=$((n + 1))
  echo "| $channel | ${result:-no result} |" >> "$summary"
  if [ "$result" = success ]; then
    echo "$channel published"
  else
    echo "::error::$channel publish did not succeed (${result:-no result}); this release is not on that channel"
    bad=$((bad + 1))
  fi
done < "$1"

if [ "$n" -eq 0 ]; then
  echo "::error::no publish channel listed in $1; refusing to report a pass over nothing"
  exit 1
fi
[ "$bad" -eq 0 ] || exit 1
echo "all $n publish channels published"
