#!/usr/bin/env bash
# Checks what a push would publish: every commit of TIP that BASE lacks.
# Usage: tools/hygiene.sh [BASE [TIP]]   (default origin/main HEAD)
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tip="${2:-HEAD}"
base="$(git merge-base "${1:-origin/main}" "$tip")"
bad=0
fail() { echo "hygiene: $*" >&2; bad=1; }

# Patterns are split so that this file does not match itself.
paths='/''home/|/''Users/|/''private/var/|/''tmp/claude|scratch''pad/'
secrets='BEGIN [A-Z ]*PRIVATE'' KEY|gh[pousr]_''[A-Za-z0-9]{30}|github_''pat_|AKIA''[0-9A-Z]{16}|sk-''ant-|xox[abp]''-'

# Every commit is checked, not only the end state: history is public too.
for c in $(git rev-list "$base..$tip"); do
  s="$(git rev-parse --short "$c")"
  added="$(git diff-tree -p -r --root --no-color "$c" -- . ':!testdata' ':!**/testdata/**' | grep -aE '^\+' || true)"
  grep -aqE "$paths" <<<"$added" && fail "$s adds a local path"
  grep -aqE "$secrets" <<<"$added" && fail "$s adds what looks like a credential"
  for e in $(git show -s --format='%ae %ce' "$c"); do
    case "$e" in *noreply*) ;; *) fail "$s has a personal author or committer address" ;; esac
  done
  git show -s --format=%s "$c" | grep -qiE '^(wip|tmp|fixup!|squash!)' && fail "$s has a throwaway subject"
  while read -r _ _ _ blob st path; do
    [ "$st" = D ] && continue
    n="$(git cat-file -s "$blob")"
    # The generated coverage report was over the limit before the limit
    # existed, and its staleness test has every reader change renew it.
    # The notice of Rust's standard library is as long as Rust makes it.
    case "$path" in
      eval/coverage/coverage.json | packaging/licenses/rust/*/COPYRIGHT-library.html) ;;
      *) [ "$n" -le 1048576 ] || fail "$s adds $path ($n bytes, over 1 MiB)" ;;
    esac
    case "$path" in *.log|*.tmp|*.orig|*.rej|*.env|target/*|bin/*) fail "$s adds $path" ;; esac
  done < <(git diff-tree -r --root --no-commit-id "$c")
done
[ "$bad" = 0 ] && echo "hygiene: ok"
exit "$bad"
