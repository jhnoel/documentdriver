#!/bin/bash
# Prints one line per request run in a work directory: calls of the
# program, calls it refused, the agent's turns and cost, then every
# refused call with the first line of its error.
#   eval/live/summary.sh <work dir>
set -euo pipefail
work=$1
printf '%-4s %5s %7s %5s %8s\n' id calls refused turns usd
for log in "$work"/log/*/; do
  id=$(basename "$log"); calls=0; refused=0
  for call in "$log"*/; do
    [ -f "$call/exit" ] || continue
    calls=$((calls + 1)); [ "$(cat "$call/exit")" = 0 ] || refused=$((refused + 1))
  done
  turns=$(jq -r '.num_turns // "-"' "$work/out/$id.json" 2>/dev/null || echo -)
  usd=$(jq -r '.total_cost_usd // "-"' "$work/out/$id.json" 2>/dev/null || echo -)
  printf '%-4s %5s %7s %5s %8.8s\n' "$id" "$calls" "$refused" "$turns" "$usd"
done
for call in "$work"/log/*/*/; do
  [ -f "$call/exit" ] && [ "$(cat "$call/exit")" != 0 ] || continue
  printf '\n%s: %s\n  %s\n' "$(basename "$(dirname "$call")")" "$(tr '\n' ' ' < "$call/args" | cut -c1-160)" "$(head -c 400 "$call/err" 2>/dev/null | tr -s "\n " "  ")"
done
