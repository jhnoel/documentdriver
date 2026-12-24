#!/bin/bash
# Stands in for the program in a request's folder: records the call, runs
# the real program, and passes its streams and exit code through.
here=$(cd "$(dirname "$0")" && pwd)
work=$(dirname "$here")
call=$work/log/$(basename "$here")/$(date +%s%N)
mkdir -p "$call"
printf '%s\n' "$@" > "$call/args"
stdin=
for a in "$@"; do
  case "$a" in
    -) cat > "$call/stdin"; stdin=$call/stdin ;;
    *.json|*.html) [ -f "$a" ] && cp "$a" "$call/$(basename "$a")" ;;
  esac
done
if [ -n "$stdin" ]; then
  "$work/bin/documentdriver" "$@" < "$stdin" > "$call/out" 2> "$call/err"
else
  "$work/bin/documentdriver" "$@" > "$call/out" 2> "$call/err"
fi
code=$?
echo "$code" > "$call/exit"
cat "$call/out"
cat "$call/err" >&2
exit "$code"
