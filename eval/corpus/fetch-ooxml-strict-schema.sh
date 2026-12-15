#!/usr/bin/env bash
# Fetch the ECMA-376 Part 1 5th edition Strict XML schemas into a
# gitignored cache.
# Usage: eval/corpus/fetch-ooxml-strict-schema.sh [CACHE_DIR]
#
# The owner's ruling (2026-12-15): the Strict schemas may be used but
# never committed. ECMA publishes them inside the Part 1 download (a zip
# holding OfficeOpenXML-XMLSchema-Strict.zip); this script downloads that
# zip, checks its sha256, takes out only the inner Strict schema zip,
# checks its sha256, keeps it as CACHE_DIR/dl/OfficeOpenXML-XMLSchema-Strict.zip
# (the outer zip, 43 MB, is deleted), and extracts its XSDs, unmodified
# and without their paths, into CACHE_DIR/xsd. The XSDs are checked
# together against a pinned sha256 of their `shasum -a 256` listing.
# Nothing is opened or run: the files are hashed and, when xmllint is
# present, checked for well-formedness. When the cached inner zip
# already hashes right nothing is downloaded.
#
# CACHE_DIR defaults to $OOXML_STRICT_SCHEMA, else the
# ooxml-strict-schema/ directory of the main checkout's corpus/
# (tools/corpusdir), which is gitignored. The script refuses a CACHE_DIR
# inside a tracked, non-ignored path.
#
# Consumer: the opt-in `make conformance` (tools/conformance/
# ooxml-conformance.py validates Strict parts against CACHE_DIR/xsd).
# Neither make check nor make ci needs it.
set -euo pipefail
export LC_ALL=C # the XSD listing hash depends on glob order
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE" && git rev-parse --show-toplevel)"
DIR="${1:-${OOXML_STRICT_SCHEMA:-$(cd "$ROOT" && go run ./tools/corpusdir)/ooxml-strict-schema}}"

URL=https://ecma-international.org/wp-content/uploads/ECMA-376-1_5th_edition_december_2016.zip
OUTER_SHA256=9d0bcad9cf06054785b03762fcfadbf6bab7e54a5f9d69434e34b7fd464d4129
INNER=OfficeOpenXML-XMLSchema-Strict.zip
INNER_SHA256=73fab4b04ddd93da020ed07583f755466dcaf69f115b2ff6649af7ae16a816f7
# sha256 of `shasum -a 256 *.xsd` run in the xsd directory: the 21 XSDs
# of the inner zip, by name and content.
XSDS_SHA256=7152b20787080f1209549c82710f7ca3408cb7cd15e46f85863daad8a1566ed6

mkdir -p "$DIR/dl"
abs="$(cd "$DIR" && pwd -P)"
if top="$(cd "$abs" && git rev-parse --show-toplevel 2>/dev/null)"; then
  probe="$abs/xsd/wml.xsd"
  if ! git -C "$top" check-ignore -q "$probe"; then
    echo "fetch-ooxml-strict-schema: $DIR is not gitignored; the schemas must never be committed" >&2
    exit 1
  fi
fi

sum() { shasum -a 256 "$1" | cut -d' ' -f1; }
inner="$DIR/dl/$INNER"
if [ ! -f "$inner" ] || [ "$(sum "$inner")" != "$INNER_SHA256" ]; then
  outer="$DIR/dl/ecma-376-1.zip"
  curl -fsSL --max-filesize 100000000 -o "$outer.part" "$URL"
  got="$(sum "$outer.part")"
  [ "$got" = "$OUTER_SHA256" ] || { rm -f "$outer.part"; echo "fetch-ooxml-strict-schema: outer zip sha256 $got, want $OUTER_SHA256" >&2; exit 1; }
  member="$(unzip -Z1 "$outer.part" | grep -E "(^|/)$INNER\$" | head -n 1)"
  [ -n "$member" ] || { rm -f "$outer.part"; echo "fetch-ooxml-strict-schema: no $INNER in $URL" >&2; exit 1; }
  unzip -p "$outer.part" "$member" > "$inner.part"
  rm -f "$outer.part"
  mv "$inner.part" "$inner"
fi
got="$(sum "$inner")"
[ "$got" = "$INNER_SHA256" ] || { echo "fetch-ooxml-strict-schema: $INNER sha256 $got, want $INNER_SHA256" >&2; exit 1; }

tmp="$DIR/xsd.part"
rm -rf "$tmp"
mkdir "$tmp"
unzip -q -j "$inner" '*.xsd' -d "$tmp"
got="$(cd "$tmp" && shasum -a 256 *.xsd | shasum -a 256 | cut -d' ' -f1)"
[ "$got" = "$XSDS_SHA256" ] || { rm -rf "$tmp"; echo "fetch-ooxml-strict-schema: XSD listing sha256 $got, want $XSDS_SHA256" >&2; exit 1; }
if command -v xmllint >/dev/null; then xmllint --noout "$tmp"/*.xsd; fi
rm -rf "$DIR/xsd"
mv "$tmp" "$DIR/xsd"
printf 'source\t%s\nouter_sha256\t%s\ninner\t%s\ninner_sha256\t%s\nxsds_sha256\t%s\n' "$URL" "$OUTER_SHA256" "$INNER" "$INNER_SHA256" "$XSDS_SHA256" > "$DIR/SOURCE.tsv"
echo "done: $DIR/xsd ($(ls "$DIR/xsd" | wc -l | tr -d ' ') XSDs, $XSDS_SHA256)"
