# docx fixtures

## Authored here

No third-party content.

- `rich.docx`: numbering with a level override and restart, a style with
  numbering, comments with a resolved thread and a reply, tracked
  insertions, deletions, a paragraph-mark deletion, a property change and a
  row insertion, bookmarks in the body and a header, a header with a
  tracked change, two image parts with the same bytes, an equation and an
  mc:AlternateContent.
- `rich-bare-text.docx`: the same with one `w:t` directly in its paragraph,
  outside any run.
- `lazy.docx`: a clean document and one stored member, `word/unused.xml`,
  that no relationship names and whose CRC does not match its bytes.

The first two are built by `richDoc` in `internal/docx/read/fuzz_test.go`
(stored zip members, fixed times, so the bytes are reproducible) and kept
equal to it by `TestAuthoredFixtures`; `DOCX_UPDATE_FIXTURES=1 go test
./internal/docx/read -run TestAuthoredFixtures` rewrites them. `lazy.docx`
is built by `lazyPackage` in `tools/conformance/fixtures_test.go`, with the
conformance gate's own fixtures (`TestFixtures` there).

## Copied from docxdriver

From https://github.com/jhnoel/docxdriver at commit
1ffb0d7afed108a36a25c4a95b489d0fbf7a58bb (tag `v0.5.2`), MIT licence
(`LICENSE-docxdriver` here), unchanged:

| File | Path there | SHA-256 |
| --- | --- | --- |
| `parity.docx` | `crates/docxdriver-core/tests/fixtures/projection-parity/parity.docx` | c4c25d2dcc6c68c00c51b70db72c011cae5d58a0f84e891ca728b51858f754e7 |
| `sample.docx` | `crates/docxdriver-cli/tests/fixtures/sample.docx` | 08318fde05a9daf434821e0b84ea729305dca56bd1967b6ccc1de3be4052f327 |

- `parity.docx`: one of most WordprocessingML constructs: inline
  formatting, links, fields, numbering, revisions, merged and nested
  tables, two sections, and 28 equations, one of each OMML construct.
  Many stored paragraph ids are at or above 80000000. Read by
  `TestAddressesStableAcrossSaves`, `TestRoundTripCorpus`
  (`internal/docx/math`) and `make conformance`.
- `sample.docx`: a short agreement with headings and a large style sheet,
  no stored paragraph ids. Read by `make conformance`.
