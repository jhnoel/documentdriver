#!/bin/bash
# Runs one request of eval/live/requests with a headless agent that sees
# only the request's folder and the program.
#   eval/live/run.sh <program> <work dir> <request id> [model]
# The work directory must be outside the repository and outside the
# temporary directory; both are hidden from the agent, with the agent
# transcripts of this machine. Needs root (a private mount namespace) and
# the `claude` command. Writes <work>/<id>/ (the agent's folder),
# <work>/log/<id>/ (one folder per call of the program) and
# <work>/out/<id>.json (the agent's answer, turns and cost).
set -euo pipefail
[ $# -ge 3 ] || { sed -n 2,11p "$0"; exit 2; }
program=$(realpath "$1"); mkdir -p "$2"; work=$(realpath "$2"); id=$3; model=${4:-sonnet}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
tmp=$(realpath "${TMPDIR:-/tmp}")
for hidden in "$repo" "$tmp"; do
  case "$work/" in "$hidden"/*) echo "run.sh: $work is inside $hidden, which the agent must not see" >&2; exit 2 ;; esac
done
request=$here/requests/$id.txt
[ -f "$request" ] || { echo "run.sh: no request $id" >&2; exit 2; }
rm -rf "${work:?}/$id" "$work/log/$id"
mkdir -p "$work/$id" "$work/bin" "$work/log/$id" "$work/out"
# Runs in parallel share the copy: write it once, under another name first,
# so that none starts a program that another is still writing.
if ! cmp -s "$program" "$work/bin/documentdriver"; then
	cp "$program" "$work/bin/documentdriver.$$"
	chmod +x "$work/bin/documentdriver.$$"
	mv -f "$work/bin/documentdriver.$$" "$work/bin/documentdriver"
fi
cp "$here/wrap.sh" "$work/$id/documentdriver"
chmod +x "$work/$id/documentdriver"
input=$(sed -n '1s/^input: //p' "$request")
[ "$input" = none ] || cp "$here/inputs/$input" "$work/$id/"
text=$(sed 1,2d "$request")
prompt=$(cat "$here/prompt.txt")
prompt=${prompt/REQUEST/$text}
export DD_PROMPT=$prompt DD_DIR=$work/$id DD_OUT=$work/out/$id DD_MODEL=$model
export DD_HIDE="$repo
$tmp
$(dirname "$repo")
$HOME/.claude/projects"
exec unshare -m bash -c '
  while read -r d; do [ -d "$d" ] && mount -t tmpfs tmpfs "$d"; done <<< "$DD_HIDE"
  cd "$DD_DIR"
  env -u CLAUDECODE -u DD_HIDE timeout 900 claude -p "$DD_PROMPT" --model "$DD_MODEL" \
    --allowedTools Bash --max-turns 60 --output-format json > "$DD_OUT.json" 2> "$DD_OUT.err"'
