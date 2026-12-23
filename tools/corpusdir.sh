#!/bin/sh
# Prints the corpus directory: corpus/ of this checkout or, in a linked
# worktree without one (the corpus is gitignored), of the main checkout.
set -e
root="$(git rev-parse --show-toplevel)"
common="$(cd "$root" && cd "$(git rev-parse --git-common-dir)" && pwd)"
if [ ! -d "$root/corpus" ] && [ "$(basename "$common")" = .git ]; then root="$(dirname "$common")"; fi
echo "$root/corpus"
