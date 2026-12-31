# documentdriver

One command-line program that lets an agent read and edit Office documents
without breaking them, built on one lossless OOXML engine in Rust,
with no `unsafe` code and one small dependency. A command is `documentdriver <format> <command>`, for four formats:

- `pptx` reads and edits the objects on PowerPoint slides (shapes,
  connectors, groups, pictures and their text) as native DrawingML,
  and creates new decks.
- `docx` reads Word documents (text, tables, sections, comments, tracked
  changes, equations as LaTeX), edits them, with changes tracked or direct,
  and creates new ones, from HTML or a plan.
- `xlsx` reads and edits Excel workbooks: cells, formulas, sheets,
  defined names and formats, and creates new workbooks.
- `vsdx` reads, edits and creates Visio drawings: pages, shapes,
  connectors and their glue, groups, shape data and text, with masters
  and style sheets resolved. Its agent surface is in
  [docs/contract.md](docs/contract.md) and its design is [docs/vsdx-design.md](docs/vsdx-design.md).

It leaves everything it did not target untouched, byte for byte. It derives
facts and never decides layout, routing, size or style.

The format may be left out when the document comes first: `documentdriver read
report.docx`. It is then the one the package itself states, never a guess from
the file's name, and `"format"` in the result says which it was.

Each format is also a program of its own, `docx`, `pptx`, `xlsx` and `vsdx`,
with the same commands and a fraction of the size: `docx read report.docx`.
They are downloads on the
[releases page](https://github.com/jhnoel/documentdriver/releases).

## Install

One package gives you both: the `documentdriver` command and a Python SDK
over it. Wheels exist for macOS arm64 and Linux x86_64 and
aarch64 (glibc and musl); each carries the one program, with no
dependencies.

### Command line

```sh
uv tool install documentdriver             # or: pip install documentdriver
documentdriver docx find report.docx draft # paragraphs containing "draft"
documentdriver docx apply report.docx plan.json -o out.docx
uvx documentdriver read deck.pptx          # run once, without installing
```

`python -m documentdriver` runs the same program.

### Python

```sh
pip install documentdriver                 # or: uv add documentdriver
```

```python
from documentdriver import docx
from documentdriver.errors import StaleBaseError

doc = docx.open("report.docx")              # a path, bytes or a binary file object
hits = doc.find("draft")
plan = docx.Plan(change_mode="track", author="Ada", base=doc.base)
for m in hits["matches"]:
    plan.text_replace(at=m["at"], select="draft", with_="final", all=True)
plan.paragraph_insert(at=hits["matches"][-1]["at"], position="after",
                      html="<p>Reviewed.</p>", as_="note")
plan.comment_add(at="$note", text="Check the date")

res = doc.apply(plan, changed="ids")        # all or nothing; doc itself never changes
res.aliases                                 # {"note": "0FB23078"}
edited = res.document                       # the edited document
edited.save("report-edited.docx")

try:
    edited.apply(plan)                      # the plan was written for doc
except StaleBaseError as e:
    print(e.path, e.message)                # "base" and why
```

`documentdriver.docx`, `pptx`, `vsdx` and `xlsx` each have a `Document`
with one method per command (`read`, `find`, `apply`, `render`, …) and a
`Plan` with one method per operation, both typed. `documentdriver.open()`
takes the format from the document. A result is the program's JSON as a
read-only mapping; a refusal raises the class of its error code from
`documentdriver.errors`, an `EngineError`.
[docs/python-sdk-design.md](docs/python-sdk-design.md) has an example per
format and the full mapping.

`documentdriver.run()` is the low-level call, with the arguments of the
command line:

```python
import documentdriver

with open("report.docx", "rb") as f:
    files = {"report.docx": f.read()}

# Find a paragraph, then replace text in it as a tracked change.
found, _ = documentdriver.run("docx", ["find", "report.docx", "draft"], files)
plan = {"base": found["base"], "change_mode": "track", "author": "Agent", "ops": [
    {"op": "text.replace", "at": found["matches"][0]["at"],
     "select": "draft", "with": "final report"}]}
result, edited = documentdriver.run("docx", ["apply", "report.docx", "-", "-o", "out.docx"],
                                    files, stdin=plan, output="out.docx")
```

`run()` makes one call in a private directory and returns the parsed
result and the output file's bytes, or raises `EngineError` with the
contract's errors (`code`, `path`, `message`, `hint`). The Python package is
standard library only (Python 3.8 and later); [RELEASING.md](RELEASING.md)
describes it in full.

### JavaScript

The npm package has the same commands and operations for Node, and for
browsers over a WebAssembly build
([packaging/js/documentdriver](packaging/js/documentdriver/README.md)):

```js
import { docx } from "documentdriver";

const doc = await docx.open("report.docx");
const { matches } = await doc.find("draft");
const { document } = await doc.apply({
  change_mode: "track", author: "Ada",
  ops: matches.map((m) => ({ op: "text.replace", at: m.at, select: "draft", with: "final", all: true })),
});
await document.save("report-edited.docx");
```

It is stateless: a document is its bytes, and each call is one run of
the program that leaves nothing behind.

## For agents

The program follows one contract, [docs/contract.md](docs/contract.md):

```sh
documentdriver pptx read deck.pptx                       # slides, as JSON
documentdriver pptx read deck.pptx --slide slide3        # the slide's objects
documentdriver pptx find deck.pptx "Q3 plan"             # shapes, table cells and notes with the text
documentdriver pptx help ops                             # the operations of a plan
documentdriver pptx apply deck.pptx plan.json --dry-run  # check a plan; writes nothing
documentdriver pptx apply deck.pptx plan.json -o out.pptx
documentdriver pptx create plan.json -o new.pptx         # a new deck with the plan applied

documentdriver docx read report.docx                     # markup, tables, sections, comments
documentdriver docx find report.docx "indemnif"          # paragraphs containing the text
documentdriver docx create --html body.html -o new.docx  # a new document
documentdriver xlsx create --empty -o new.xlsx           # a blank workbook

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
| `crates/documentdriver` | The program |
| `crates/parity`, `crates/fuzz` | Replays the recorded cases; looks for crashes and hangs |
| `crates/{docx,pptx,xlsx,vsdx}_cli` | Each format's commands |
| `crates/cli` | The dispatcher and the shared contract: command grammar, errors object, exit codes, plan envelope and decoder, generated help |
| `crates/opc` | Zip package: lazy reads, copy-through, atomic save, input limits |
| `crates/ooxml_tree` | Lossless XML tree (byte spans, prefixes, quoting) |
| `crates/ooxml_edit`, `ooxml_schema`, `ooxml_ctypes` | Edit core, schema-ordered inserts, content types from Office-authored files |
| `crates/plan` | Transactions, write set, edit result, hazards |
| `crates/htmlx` | The HTML front end the formats parse text input with |
| `crates/pptx_*` | Read model, derivations, operations, JSON and SVG views, render, laws, coverage |
| `crates/docx_*` | Read model, read and find, HTML projection, equations, plan grammar, integrity checks |
| `crates/xlsx_*` | Workbook model, streaming sheet scanner, formulas, read and find, operations, integrity gate, create |
| `crates/vsdx_*` | Visio vocabulary, package, ShapeSheet index, inheritance, placement, text, read model, read/find/xml, edit layer, operations, apply, create |
| `crates/geom`, `casefold`, `render` | Shared geometry, find's case folding, the LibreOffice render pipeline |
| `crates/laws` | The law harness |
| `eval` | The corpora's sources, tasks and plans, the coverage report, office tasks for agents ([eval/README.md](eval/README.md)) |
| `tools` | Dev-only: the gate's scripts, the conformance gate, the Office smoke tools |
| `packaging/js` | The JavaScript SDK ([docs/js-sdk-design.md](docs/js-sdk-design.md)) |
| `crates/sdkgen`, `skills` | Generates the per-format modules of both SDKs from the command and operation tables ([docs/python-sdk-design.md](docs/python-sdk-design.md)), and a skill per format: `<format> help` with a name and a description |
| `crates/release`, `packaging/python` | Release builds, the `documentdriver` wheels and SHA256SUMS ([RELEASING.md](RELEASING.md)) |

## Build and check

```sh
make build   # bin/documentdriver
make check   # format, lints, tests, dependencies
make ci      # the full local gate (see AGENTS.md)
make pysdk   # the Python SDK's tests and type check (needs uv)
make parity  # replay the recorded cases
make jssdk   # the JavaScript SDK's tests and type check (needs Node 20 or later)
make release VERSION=0.1.0   # dist/: binary per platform, wheels, SHA256SUMS (RELEASING.md)
```

You need `rustup`, which installs the pinned compiler, and Go for the
few tools that are written in it ([docs/switch.md](docs/switch.md)). The one external crate is `miniz_oxide` (`tools/deps.sh`). Read [AGENTS.md](AGENTS.md) before changing anything, then
[docs/plan.md](docs/plan.md) and [docs/design.md](docs/design.md).

## License

Apache License 2.0; see [LICENSE](LICENSE). The test corpora, their
manifest and the ECMA-376 schemas the conformance gate reads are not part
of this repository.
