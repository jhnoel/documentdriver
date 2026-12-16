#!/usr/bin/env bash
# Reproduce the docx corpus (DOCX_CORPUS) at a pinned commit.
# Usage: eval/corpus/fetch-docx.sh [CORPUS_DIR]
#
# Sources, pins and licences are in docx-sources.tsv beside this script;
# files and bytes there are the counts of .docx files under the source
# path at the pin. Both are LibreOffice's Writer test documents at the
# commit whose .docx files are, by git blob hash, the 1,531 files every
# recorded docx corpus result was measured on (checked 2026-12-16: 1,531
# of 1,531 identical). The fetch is a shallow, blob-filtered clone: only
# the .docx blobs and the licence file are downloaded, and git checks
# each against its hash. The documents are never opened or run here.
#
# CORPUS_DIR defaults to $DOCX_CORPUS, else the docx/ directory of the
# main checkout's corpus/ (tools/corpusdir), which `make corpus` passes
# as DOCX_CORPUS. Files land flat in CORPUS_DIR/<name>/, the names the
# tests use (ooxmlexport/tdf107969.docx). The corpus is gitignored and
# never committed.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE" && git rev-parse --show-toplevel)"
DIR="${1:-${DOCX_CORPUS:-$(cd "$ROOT" && go run ./tools/corpusdir)/docx}}"
mkdir -p "$DIR"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

while IFS=$'\t' read -r name _kind url commit path _licence lic files bytes _notes; do
  git="$TMP/$(printf '%s' "$url" | tr -c 'A-Za-z0-9\n' '_')"
  if [ ! -d "$git" ]; then
    git init -q "$git"
    git -C "$git" remote add origin "$url"
    git -C "$git" config remote.origin.promisor true
    git -C "$git" config remote.origin.partialclonefilter blob:none
    git -C "$git" config core.autocrlf false
  fi
  git -C "$git" fetch -q --depth 1 --filter=blob:none origin "$commit"
  # A sparse checkout fetches the wanted blobs in one request; checking
  # out paths would fetch them one by one.
  printf '/%s/**/*.[dD][oO][cC][xX]\n/%s\n' "$path" "$lic" | git -C "$git" sparse-checkout set --no-cone --stdin
  git -C "$git" checkout -q --detach --force "$commit"
  mkdir -p "$DIR/$name"
  find "$git/$path" -type f -iname '*.docx' -exec cp {} "$DIR/$name/" \;
  cp "$git/$lic" "$DIR/$name/$lic"
  got="$(find "$DIR/$name" -maxdepth 1 -iname '*.docx' | wc -l | tr -d ' ')"
  size="$(find "$DIR/$name" -maxdepth 1 -iname '*.docx' -exec cat {} + | wc -c | tr -d ' ')"
  if [ "$got" != "$files" ] || [ "$size" != "$bytes" ]; then
    echo "fetch-docx: $name has $got files of $size bytes, the pin has $files of $bytes" >&2
    exit 1
  fi
  echo "ok $name: $got .docx files, $size bytes"
done < <(tail -n +2 "$HERE/docx-sources.tsv")
echo "done: $DIR"
