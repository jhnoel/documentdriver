# documentdriver

One command-line program that lets an agent read and edit Office documents
without breaking them, built on one lossless OOXML engine in standard-library
Go. A command is `documentdriver <format> <command>`, for four formats:

- `pptx` reads and edits the objects on PowerPoint slides (shapes,
  connectors, groups, pictures and their text) as native DrawingML.
- `docx` reads Word documents (text, tables, sections, comments, tracked
  changes, equations as LaTeX), edits them, with changes tracked or direct,
  and creates new ones from HTML.
- `xlsx` reads and edits Excel workbooks: cells, formulas, sheets,
  defined names and formats, and creates new workbooks.
- `vsdx` reads, edits and creates Visio drawings: pages, shapes,
  connectors and their glue, groups, shape data and text, with masters
  and style sheets resolved. Its agent surface is drafted in
  [docs/vsdx-contract-draft.md](docs/vsdx-contract-draft.md) and its
  design is [docs/vsdx-design.md](docs/vsdx-design.md).

It leaves everything it did not target untouched, byte for byte. It derives
facts and never decides layout, routing, size or style.

The format may be left out when the document comes first: `documentdriver read
report.docx`. It is then the one the package itself states, never a guess from
the file's name, and `"format"` in the result says which it was.

## Install

```sh
uv tool install documentdriver
uvx documentdriver docx read report.docx   # run once, without installing
pip install documentdriver       # the command, and the Python package
```

The wheels (linux x86_64 and aarch64, glibc and musl, and macOS arm64)
carry the one static program; installing puts it on PATH as
`documentdriver`. `make release` also builds the bare program for each
platform (RELEASING.md).

## For agents

The program follows one contract, [docs/contract.md](docs/contract.md)
(vsdx's additions are in [docs/vsdx-contract-draft.md](docs/vsdx-contract-draft.md)
until the owner signs them into it):

```sh
documentdriver pptx read deck.pptx                       # slides, as JSON
documentdriver pptx read deck.pptx --slide slide3        # the slide's objects
documentdriver pptx help ops                             # the operations of a plan
documentdriver pptx apply deck.pptx plan.json --dry-run  # check a plan; writes nothing
documentdriver pptx apply deck.pptx plan.json -o out.pptx

documentdriver docx read report.docx                     # markup, tables, sections, comments
documentdriver docx find report.docx "indemnif"          # paragraphs containing the text

documentdriver xlsx read book.xlsx --sheet sheet:Budget  # cells, keyed by address
documentdriver xlsx apply book.xlsx plan.json -o out.xlsx

documentdriver vsdx read drawing.vsdx                    # pages and masters
documentdriver vsdx read drawing.vsdx --page page0       # the page's objects and glue
documentdriver vsdx find drawing.vsdx "Approve"          # shapes and shape data with the text
documentdriver vsdx apply drawing.vsdx plan.json -o out.vsdx
documentdriver vsdx create plan.json -o new.vsdx         # a new drawing with the plan applied
```

- A result is one JSON document on stdout. A failure is one errors object on
  stderr (`code`, `path`, `message`), exit 1; a wrong command line is exit 2.
- An edit is a plan: `{"ops": [{"op": "object.move", "at": "slide3/s17",
  "dx": 10}]}`, applied all or nothing. Values take the form `read` shows.
- `documentdriver help` lists the formats and their commands;
  `documentdriver <format> help`, `help <command>`, `help ops` and `help <op>`
  are the reference. The operation lists are generated from the tables the
  program decodes with.

## Layout

| Path | Role |
| --- | --- |
| `cmd/documentdriver` | The program |
| `internal/{docx,pptx,xlsx,vsdx}/cli` | Each format's commands |
| `internal/cli` | The dispatcher and the shared contract: command grammar, errors object, exit codes, plan envelope and decoder, generated help |
| `internal/opc` | Zip package: lazy reads, copy-through, atomic save, input limits |
| `internal/ooxml/tree` | Lossless XML tree (byte spans, prefixes, quoting) |
| `internal/ooxml/edit`, `schema`, `ctypes` | Edit core, schema-ordered inserts, content types from Office-authored files |
| `internal/plan` | Transactions, write set, edit result, hazards |
| `internal/htmlx` | The HTML front end the formats parse text input with |
| `internal/pptx` | Read model, derivations, operations, JSON and SVG views, render, laws, coverage |
| `internal/docx` | Read model, read and find, HTML projection, equations, plan grammar, integrity checks |
| `internal/xlsx` | Workbook model, streaming sheet scanner, formulas, read and find, operations, integrity gate, create |
| `internal/vsdx` | Visio vocabulary, package, ShapeSheet index, inheritance, placement, text, read model, read/find/xml, edit layer, operations, apply, create |
| `internal/geom`, `internal/casefold`, `internal/render` | Shared geometry, find's case folding, the LibreOffice render pipeline |
| `internal/laws`, `internal/archtest` | The law harness and the architecture rules |
| `eval` | pptxbench: corpus, tasks, graders, the agent arms and the Pi extension |
| `tools` | Dev-only: conformance gate, generators |
| `tools/release`, `packaging/python` | Release builds, the `documentdriver` wheels and SHA256SUMS ([RELEASING.md](RELEASING.md)) |

## Build and check

```sh
make build   # bin/documentdriver
make check   # vet, tests, gofmt, no-require
make ci      # the full local gate (see AGENTS.md)
make release VERSION=0.1.0   # dist/: binary per platform, wheels, SHA256SUMS (RELEASING.md)
```

Standard library only: `go.mod` has no `require` lines, and builds use
`CGO_ENABLED=0`. Read [AGENTS.md](AGENTS.md) before changing anything, then
[docs/plan.md](docs/plan.md) and [docs/design.md](docs/design.md).

## License

Apache License 2.0; see [LICENSE](LICENSE). The test corpora, their
manifest and the ECMA-376 schemas the conformance gate reads are not part
of this repository.
