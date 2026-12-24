# Python SDK design

> **The generator is `crates/sdkgen` now** (`cargo run -p sdkgen`; the gate
> checks its output with `rust-check.sh sdkgen`). Where this record names
> `tools/pysdkgen`, `go run`, `go test` or `internal/`, it means the Go
> program and tools of its time, which are in the history (`docs/switch.md`).

Status: design, 2026-12-22. Implementers work from this page and from the
interface stubs committed with it. Open questions for the owner are in
section 10, each with the default the chunks build.

The SDK is a typed Python document library over the program the wheel
already ships. It adds no behaviour: every fact comes from the program's
JSON and every refusal is its errors object. What the SDK adds is
document handling (immutable snapshots), typed signatures for every
command, flag and operation, and exceptions by error code.

## 1. Decisions

1. **Embed, no port.** The SDK drives the static binary of the wheel.
   Standard library only, Python 3.8 and later, `py.typed`, same wheel.
2. **The per-format surface is generated**, by a Go tool
   (`tools/pysdkgen`) from the tables the program decodes and prints help
   with: `cli.App` (commands, flags, topics) and each format's `OpDocs()`
   (the facts of `help <op>`). `TestCommittedOutputs` in `make check`
   fails on drift. Hand-written Python holds no command, flag, operation
   or field name.
3. **A document is an immutable snapshot.** `open` copies the source
   once. `apply` returns a result that carries the edited document as a
   new snapshot; the input never changes. Saving is explicit (`save`,
   `to_bytes`).
4. **Plans are builders with one keyword-only method per operation**, or
   any plan the caller already has (dict, JSON text). Nothing is validated
   in Python: the program checks the plan and reports every fault.
5. **Results are the program's JSON**, wrapped read-only with a few
   properties for the contract's envelope keys. No dataclasses and no
   generated result types: result shapes are in no table, and the contract
   lets keys be added.
6. **Errors**: `EngineError` stays; each contract code gets a generated
   subclass (`NotFoundError`, `StaleBaseError`, ...). Failures outside the
   contract (time limit, size limit, a broken program) are
   `EngineFailure`, a `RuntimeError`, as `run()` raised before.
7. **No Python-side defaults.** An argument left out is not sent. `None`
   never reaches a plan field's top level. No `base` is added, no alias is
   invented, no flag is implied.
8. **It reads as a document library.** Public names, signatures and
   docstrings speak of documents, plans, results and errors. Processes,
   argv, exit codes and temporary files appear only in the existing
   low-level API (`run`, `binary`, `command`, `EngineError.exit_code`)
   and in the `Engine` settings that need them (`timeout`, `env`,
   `inherit`, `scratch`, `binary`).
9. **One private transport seam.** Every SDK call is a `Request` handed
   to a `Transport` (`_transport.py`). The only implementation runs the
   program once per call. A long-lived worker could replace it later with
   no public change (section 5); none is designed or required now.
10. **Synchronous only.** Objects are thread-safe, so
    `asyncio.to_thread` or an executor gives concurrency.
11. **The existing API is unchanged**: `run`, `Run`, `EngineError`,
    `binary`, `command`, `names`, the caps, `__version__`, and what
    `smoke.py` touches (`DIGESTS`, `_checked`).

## 2. What a user writes

All four examples were run through the binary as the equivalent command
lines; the values in comments are what it printed.

```python
from documentdriver import docx
from documentdriver.errors import StaleBaseError

doc = docx.open("report.docx")              # path, bytes or binary file object
hits = doc.find("draft")                    # Result: format, base, matches, notes
plan = docx.Plan(change_mode="track", author="Ada", base=doc.base)
for m in hits["matches"]:
    plan.text_replace(at=m["at"], select="draft", with_="final", all=True)
plan.paragraph_insert(at=hits["matches"][-1]["at"], position="after",
                      html="<p>Reviewed.</p>", as_="note")
plan.comment_add(at="$note", text="Check the date")

doc.apply_dry_run(plan)                     # EditResult; nothing is written
res = doc.apply(plan, changed="ids")        # Applied[docx.Document]
res.aliases                                 # {"note": "0FB23078"}
res.changed                                 # ["3F284EEA", "1A3D8B57", "0FB23078", "section:final", "comment:0"]
edited = res.document                       # a new snapshot; doc is untouched
edited.read(kind="comments")["comments"][0]["root"]["text"]   # "Check the date"
edited.validate(against=doc)["valid"]       # True
doc.diff(edited, changed="ids")["changed"]  # the same five addresses
edited.save("report-edited.docx")           # atomic replace

try:
    edited.apply(plan)                      # the plan names doc's base
except StaleBaseError as e:
    e.path                                  # "base"
```

```python
from documentdriver import pptx

deck = pptx.open(data)                                   # bytes
deck.read()["slides"][0]["objects"]                      # 7
plan = pptx.Plan()                                       # units left out: the program's pt
plan.object_add(at="slide1", kind="shape", name="Box", geom="rect",
                box=[10, 10, 100, 50], fill={"hex": "#FF0000"}, as_="b")
plan.text_set(at="$b", html="<p>Hi</p>").object_move(at="$b", dx=5)
plan.object_add(at="slide1", kind="picture", name="Logo", image="logo.png", box=[0, 0, 100, 100])
res = deck.apply(plan, files={"logo.png": png})          # the file an op names, by plain name
res.aliases["b"]                                         # "slide1/s11"
shot = res.document.render(slide="slide1", overlay=["ids"])   # Output
shot["px"], shot["scale"]                                # [1441, 810], 1.5
shot.save("slide1.png")                                  # or shot.content
svg = res.document.read_svg(slide="slide1")              # str, "<svg ..."
xml = res.document.xml("slide1/s4")                      # str, "<p:sp>..."
```

```python
from documentdriver import xlsx

plan = (xlsx.Plan()
        .range_set(at="Sheet1!A1", values=[[1, 2, "=A1+B1"], ["x", None, True]])
        .sheet_add(name="Data", as_="d")
        .cell_set(at="Data!A1", value="=SUM(Sheet1!A1:B1)"))
made = xlsx.create(plan, recalc=True)                    # Created[xlsx.Document]; needs LibreOffice
made.aliases                                             # {"d": "sheet:Data"}
made.hazards[0]["kind"]                                  # "stale-values"
book = made.document
book.read(range="Sheet1!A1:C2", view="values")["cells"]  # {"A1": 1, "B1": 2, "C1": 3, "A2": "x", "C2": True}
book.find("SUM", view="formulas")["matches"]             # [{"cell": "Data!A1", "value": "=SUM(Sheet1!A1:B1)"}]
```

```python
from documentdriver import vsdx

plan = vsdx.Plan()
plan.object_add(at="page0", geom="rect", box=[72, 72, 144, 72], name="A", html="<p>Start</p>", as_="a")
plan.object_add(at="page0", geom="ellipse", pin=[400, 108], html="<p>Approve</p>", as_="b")
plan.object_add(at="page0", kind="connector", from_=[216, 108], to=[364, 108], as_="c")
plan.prop_add(at="$a", name="Cost", type="number", value=12.5)
made = vsdx.create(plan)
made.aliases                                             # {"a": "page0/s1", "b": "page0/s2", "c": "page0/s3"}
drawing = made.document
drawing.find("approve", ignore_case=True)["matches"]     # [{"at": "page0/s2", "text": "Approve"}]
out = drawing.render(page="page0", renderer="svg")
out["px"], out["renderer"]                               # [918, 1188], "svg"
```

The format left out: `documentdriver.open(source)` asks the program which
format the document states and returns that format's `Document`;
`documentdriver.recognise(source)` returns the name only.

How the contract's ideas map:

| Contract | SDK |
| --- | --- |
| A result is one JSON object | `Result`, a read-only `Mapping`; `result.raw` is the dict |
| `base` | `Document.base`, computed with `hashlib` as the contract defines it (§5), equal to every result's `base`; a plan carries one only when the caller passes `base=` |
| Plans apply all or nothing | `apply` returns or raises; on a raise there is no new document |
| A no-op writes nothing | `res.written` is `False` and `res.document` has the input's bytes and base (a `Document` of its own, so closing one never closes the other) |
| `--dry-run` | `apply_dry_run`, `create_dry_run`: an `EditResult` with no document |
| docx `change_mode`, `author` | `docx.Plan(change_mode=..., author=...)`; required by the type, checked by the program |
| Aliases | `as_="note"` on the op, `"$note"` in later ops, `res.aliases["note"]` afterwards. The SDK makes no names |
| Chaining | `doc = doc.apply(p).document`; each step is one call and no extra copy |
| `--recalc` | `recalc=True` on xlsx `apply` and `create` |
| A file an op names (pptx, vsdx `image`, pptx `svg`) | `files={"logo.png": data}`: reachable by that plain name for the call; an absolute path in the plan also works, as the contract says |
| `null` is not a value | a keyword left out or `None` is not sent; `None` inside a value (a `range.set` cell) is sent as `null` |

**Python names.** A wire name becomes a Python name by one rule
(`pytext.Ident`): `.` and `-` become `_`, and a reserved word gets a
trailing underscore: `with_`, `as_`, `from_`. Builtin names are kept
(`all`, `format`, `type`, `range`). The wire name is unchanged, and keys
inside nested values are always wire names (`{"select": "a", "with": "b"}`).
The generator fails on a name that is no identifier or that collides.

## 3. Signatures

The normative signatures of the hand-written modules are the stubs
committed with this page, in `packaging/python/documentdriver`:
`_types.py`, `_engine.py`, `_results.py`, `_plan.py`, `_document.py`
and the private `_transport.py`. Chunk RUNTIME fills them in without
changing a signature. Summary:

```python
# _types.py
Json, Source, Text, FileInput, Files

# _engine.py
class Engine:                      # immutable settings
    def __init__(self, *, timeout=180.0, max_result=64 << 20,
                 inherit=("PATH", "DD_SOFFICE", "PPTX_SOFFICE", "HOME"), env=None,
                 scratch=None, binary=None)
    def replace(self, **changes) -> Engine
    def version(self) -> Dict[str, Any]
    def help(self, format=None, topic=None, *more) -> str
    def recognise(self, source: Source) -> str

# _results.py                      # properties return the key's value, or None when the key is absent
class Result(Mapping[str, Any]):   raw, format, base, notes
class EditResult(Result):          dry_run, written, new_base, aliases, changed, deleted, hazards, parts
class Applied(EditResult, Generic[D]):  document
class Created(EditResult, Generic[D]):  document
class Output(Result):              content: bytes; save(path)

# No result has `saved`, the path of a private file; written says whether there is a document.

# _plan.py
class Plan:                        # generated subclasses add __init__ settings and one method per operation
    format: ClassVar[str]
    def __init__(self, *, settings=(), base=None, contract=None)
    ops, base; add(op) -> Self; to_dict(); to_json(); __len__
    def _op(self, name, *fields) -> Self
PlanInput = Union[Plan, Mapping[str, Any], str, bytes]
def plan_bytes(plan: PlanInput, format: str) -> bytes

# _document.py
class Document:                    # generated subclasses add one method per command
    format: ClassVar[str]
    open(source, *, engine=None) -> Self            # classmethod
    base, engine; with_engine(engine) -> Self; to_bytes(); save(path); close(); with-statement
    help(topic=None, *more, engine=None) -> str     # classmethod
    _json, _text, _bytes, _file, _apply, _dry_run, _create, _create_dry_run   # what generated code calls
class Other                        # marks a second document among flags or arguments
Flag, Arg
def text_bytes(text) -> bytes

# _transport.py (private)
class Request:   format, command, args, stdin, files, output, json
class InputFile: path
class Response:  result, printed, wrote_output
class Transport: send(request) -> Response; close()
class ProcessTransport(Transport)
```

Added to `_run.py` (hand-written, RUNTIME):

```python
class EngineFailure(RuntimeError)        # outside the contract: a result over the size limit, no JSON, a program that cannot run
class EngineTimeout(EngineFailure)       # the call ran past its time limit
class EngineError(ValueError):           # unchanged, plus first-error properties, None when absent:
    format   (= tool), message, hint, suggestions, detail, matches, span
```

A method takes its address as `at=` too, and its `TypeError` for any other
keyword it has not says what to write or do (`_names.py`).

The hint and the suggestions of an `EngineError` name the SDK's calls and
keywords where the program's name a command line or a flag (`_speech.py`);
one that `run()` raises keeps the program's. Its text has a line for each
suggestion: the name, how it is used and what it is.

`run()` raises the same classes it did (`EngineFailure` is a
`RuntimeError`), and an `EngineError` of the first error's generated
subclass.

`__init__.py` (hand-written, RUNTIME) keeps every current name and adds:

```python
from ._engine import Engine
from ._run import EngineFailure, EngineTimeout
from ._results import Applied, Created, EditResult, Output, Result
from . import errors
def open(source: Source, *, engine: Optional[Engine] = None) -> Document   # the recognised format's class
def recognise(source: Source, *, engine: Optional[Engine] = None) -> str
def version(*, engine: Optional[Engine] = None) -> Dict[str, Any]
def help(format: Optional[str] = None, topic: Optional[str] = None, *more: str, engine: Optional[Engine] = None) -> str
```

`open` and `help` are not in `__all__` (they would shadow builtins under
`import *`). The format packages are imported on first use, not by
`import documentdriver`.

Generated modules (section 4):

```python
# documentdriver/docx/__init__.py (pptx, xlsx, vsdx alike)
class Document(_Document): ...      # one method per command
def open(source, *, engine=None) -> Document
def create(...) -> Created[Document]        # formats with create
def create_dry_run(...) -> EditResult
def help(topic=None, *more, engine=None) -> str
from .plan import Plan as Plan

# documentdriver/docx/plan.py
class Plan(_Plan): ...              # __init__ with the format's settings; one method per operation
class TextReviseEdits(TypedDict) ...  # one per object a field holds

# documentdriver/errors.py
class UsageError(EngineError), IoError, InvalidJsonError, InvalidPlanError, InvalidOperationError,
      InvalidDocumentError, StaleBaseError, NotFoundError, AmbiguousError, RefusedInModeError,
      UnreadableTargetError, OperationFailedError, InvalidOutputError, InternalError
BY_CODE: Dict[str, Type[EngineError]]

# documentdriver/_spec.py           data, for tests and names()
CONTRACT: int; FORMATS: Tuple[str, ...]; ERROR_CODES: Tuple[str, ...]
COMMANDS: Dict[str, Dict[str, Dict[str, Any]]]   # format -> command -> {"args", "optional", "json", "no_document", "flags": {name: {"value", "enum", "hidden", "required"}}}
TOPICS: Dict[str, Tuple[str, ...]]; OPS: Dict[str, Tuple[str, ...]]

# documentdriver/_formats.py
DOCUMENTS: Dict[str, Type[Document]]             # "docx" -> docx.Document, ...
```

A code the SDK does not know (the contract may add codes) raises plain
`EngineError`.

## 4. The generator

`tools/pysdkgen` (Go, standard library, dev only; `tools/` may import a
format's packages). Layout, as committed:

| Path | Role | Owner |
| --- | --- | --- |
| `main.go`, `main_test.go` | merges both generators' outputs; writes, or with `-check` compares; `TestCommittedOutputs` is the drift test. Every generated file starts with the marker line; a marked file that is no longer generated is stale | done |
| `tables/` | `Formats()`: per format its `cli.App`, `OpDocs()` and plan settings. `TestSettings` holds the settings to each format's `ParsePlan` | done |
| `pytext/` | `Ident`, `Class`, `Quote`, `Literal`, `Doc` | done |
| `plangen/` | `Outputs()`: `<format>/plan.py` | PLANGEN |
| `docgen/` | `Outputs()`: `<format>/__init__.py`, `errors.py`, `_spec.py`, `_formats.py` | DOCGEN |

Output is deterministic: formats sorted by name, commands, flags,
operations and fields in table order, no map iteration.

### Where each fact comes from

| Fact | Source |
| --- | --- |
| Formats, commands, their order | `App.Tool`, `App.Commands` (hidden commands and pptx `debug` are skipped) |
| Positional arguments | `Command.Args`, `Command.Optional` |
| Flags: name, takes a value, allowed values, required, hidden | `cli.Flag` `Name`, `Value`, `Enum`, `Required`, `Hidden` |
| JSON or text result | `Command.JSON` |
| Needs a document | `Command.NoDocument` |
| Help topics | keys of `App.Topics` |
| Docstring of a command method | `Command.Help` and the flags' `Help`, in the SDK's words (`crates/sdkgen/src/speech.rs`, `packaging/sdk-phrases.txt`) |
| `help()` without a topic | `packaging/python/overview/<format>.txt`, with the methods generated |
| Operations, their order | `OpDocs()` of `internal/<format>/cli` (exported for this; it is what `help ops` lists, so pptx and vsdx operations not implemented yet are absent) |
| Field: name, required, default, allowed values, doc, nested fields | `cli.FieldDoc` `Name`, `Required`, `Default`, `Enum`, `Doc`, `Fields` |
| Field type | `cli.FieldDoc.Type`, the type word `help <op>` prints, through the table below |
| Docstring of an operation method | `cli.OpHelp(doc)`: the text of `help <op>`, its command lines in the SDK's words (xlsx `adjusts` and `refuses`, which its cli appends after it, are not in `OpDoc` and are left to `help`) |
| Error codes | the `Code…` string constants of `internal/cli/errors.go`, read with `go/parser`, in source order |
| Contract version | `cli.Contract` |
| Plan settings (`change_mode`, `author`, `styles`, `units`) | **not in any table**: each `ParsePlan` names them in code. `tables` lists them (`FieldDoc`s; docx `styles` fields from `cli.FieldDocs` of `StyleDefinition`), and `TestSettings` checks names (the decoder's own "plan fields: …" hint), required-ness and allowed values against all four decoders |

**Facts no table states**, and the honest type used:

- The form of a `value` (xlsx `cell.set`, vsdx `prop.add`, `prop.set`,
  pptx `custom`): typed `Json`.
- Whether a flag value `n` is an integer or a number; the generator lists
  `--limit` as an integer and `--scale` as a number, and fails on another.
- The members of `--overlay` (`ids,sites,glue` is the flag's value name,
  not an enumeration): `Union[str, Sequence[str]]`.
- Result shapes: not typed.
- That docx `xml` without an argument prints JSON: `xml()` returns the
  text printed in every case.

### Type words

The table is closed: a word outside it fails generation, so a new plan
type forces a decision here. `crates/sdkgen/src/words.rs` reads them for
both SDKs; words may be joined by ` or ` and put in parentheses:

| `FieldDoc.Type` | Python type |
| --- | --- |
| `string`, `address` | `str` |
| `boolean` | `bool` |
| `integer` | `int` |
| `number`, `points` | `float` |
| any word with `Enum` set | `Literal[...]` of `Enum` in place of `str` (inside `list of` too: `Sequence[Literal[...]]`) |
| words that are bare names joined by `\|` (`before\|after`, `default\|first\|even`, `open\|resolved`) | `Literal[...]` of the names |
| `workbook\|sheet:Name` | `str` |
| `T or U` | `Union[T, U]`; `address or list of addresses` and `html, or a list of html` are `Union[str, Sequence[str]]` |
| `arrowhead` (pptx `line.head`, `line.tail`) | `str` (TypeScript: a template literal type of its forms) |
| `value` | `Json` |
| `rows of values` | `Sequence[Sequence[Json]]` |
| `object` with `Fields` | the generated `TypedDict` |
| `object` without `Fields` | `Json` |
| `object\|"none"` | `Union[Literal["none"], T]`, T the type of its `object` |
| `object of Ts` | `Mapping[str, T]` |
| `list of T`, `list of N Ts` | `Sequence[T]` (the length N is in the docstring); `list of string` and `list of address` are `Union[List[str], Tuple[str, ...]]`, since a `str` is a `Sequence[str]` too |

### plan.py (PLANGEN)

Per format, in this order: header, imports, `__all__`, the TypedDicts,
`class Plan`.

- **TypedDict** for each `FieldDoc` with `Fields` (also inside settings):
  named `pytext.Class(op name, field path)`, for example
  `TextReviseEdits`, `TableFormatFormatBordersTop`,
  `RangeSetConditionalFormatRulesDxf`; for a setting, `Class("plan",
  path)`: `PlanStyles`. An object whose type names its kind
  (`FieldDoc.object`: pptx `Color`, `Line`, vsdx `Fill`) has that name and
  is defined once for all the fields that hold it; one that takes only
  some sets of its keys (`FieldDoc.forms`) is a `Union` of a `TypedDict`
  for each (`ColorHex`, `ColorScheme`). Required
  keys go in a functional-syntax base (`_TextReviseEditsRequired =
  TypedDict("_TextReviseEditsRequired", {"select": str, "with": str})`,
  which takes reserved words as keys); optional keys in a class-syntax
  subclass with `total=False`. A dict with only optional keys is the one
  class; one with only required keys is the functional form under the
  public name. Optional keys that are reserved words (xlsx
  `range.set_auto_filter` `columns[].and`) go in a private functional
  `TypedDict` with `total=False`, `_<Class>Reserved`, that the public
  class also inherits; it is emitted only where such a key exists.
- **`Plan.__init__`**: keyword-only; the settings in `tables` order, then
  `base: Optional[str] = None`, `contract: Optional[int] = None`. A
  required setting has no default (`change_mode: Literal["track",
  "direct"]`); the others are `Optional[T] = None`. Body:
  `super().__init__(settings=(("change_mode", change_mode), ...), base=base, contract=contract)`.
- **One method per operation**, named `Ident(op name)`: keyword-only
  parameters, required fields first, each group in table order; required
  as `name: T`, the rest `name: Optional[T] = None`, whatever default
  help shows (the program applies its defaults). Returns the plan.
  Body: one `self._op(...)` call with `(wire name, parameter)` pairs in
  table order. Docstring: `pytext.Doc` of `cli.OpHelp`.

```python
    def text_replace(self, *, at: str, select: str, with_: str,
                     occurrence: Optional[int] = None, all: Optional[bool] = None) -> "Plan":
        r"""text.replace
        ...the text of docx.help("text.replace")...
        """
        return self._op("text.replace", ("at", at), ("select", select), ("with", with_),
                        ("occurrence", occurrence), ("all", all))
```

Reserved method names (a collision fails generation): `add`, `ops`,
`base`, `format`, `to_dict`, `to_json`.

### `<format>/__init__.py` (DOCGEN)

`class Document(_Document)` with `format = "<name>"`, then the
module-level wrappers. A command's shape follows from table facts alone:

| Shape | When | Generated |
| --- | --- | --- |
| create | `NoDocument` | classmethods `create(<input>, *, <flags>, files=None, engine=None) -> Created[Document]` and `create_dry_run(...) -> EditResult`, through `_create` and `_create_dry_run` |
| apply | has a `dry-run` flag and an argument ending in `\|-` | `apply(plan, *, <flags>, files=None) -> Applied[Document]` and `apply_dry_run(...) -> EditResult`, through `_apply` and `_dry_run` |
| file | has an `out` flag otherwise | `<command>(<args>, *, <flags>) -> Output`, through `_file` |
| text | `JSON` is false | `<command>(<args>) -> str` through `_text`, and `<command>_bytes(<args>) -> bytes` through `_bytes` (a part stored in another encoding than UTF-8) |
| json | otherwise | `<command>(<args>, *, <flags>) -> Result`, through `_json` |

Arguments (the first of a command with a document is the document
itself). The names are a closed table; another name fails generation:

| Argument | Parameter |
| --- | --- |
| `query`, `address` | `query: str`, `address: str` |
| `part\|address` (optional) | `part_or_address: Optional[str] = None` |
| `plan.json\|-` | `plan: PlanInput`; when optional (create) `plan: Optional[PlanInput] = None`, and `None` sends no plan. Passed as `plan_bytes(plan, format)` |
| `other.<format>` | `other: Union[Document, Source]`, passed as `Other(other)` |
| the `place` of a command (`read`, `render`: the argument after the file) | short for one flag: that flag's parameter, positional too (`slide`, `page`); for several: one of its own, `page_or_master`, `sheet_or_range`, passed on as the argument |

Flags become keyword-only parameters named `Ident(flag name)`, in table
order, by this closed table:

| Flag | Parameter |
| --- | --- |
| `doc.html\|-` (`--html`) | `html: Optional[Text] = None`, held in a file for the call: `Other(text_bytes(html))` |
| hidden (`--seed`, `--clock`) | none: outside the contract; `run()` reaches them |
| `out`, `dry-run` | none: the shape supplies them |
| `plain` | none: text in place of the result a method returns |
| `format` with `Enum` holding `json` | none on the JSON method; one more method per other value, `<command>_<value>(...) -> str` through `_text` with `--format=<value>` and the same other flags (`read_svg`) |
| no `Value` | `name: bool = False` |
| `Enum` | `name: Optional[Literal[...]] = None` |
| value `n` | by the flag's name, `limit` `Optional[int] = None`, `scale` `Optional[float] = None`; another fails generation |
| value `ids`, `ids,sites,glue`, `colours`, `names` | `Optional[Union[str, Sequence[str]]] = None`, a sequence joined with `,` |
| value `x,y,w,h` | `Optional[Sequence[float]] = None`, joined with `,` |
| value `slideN`, `pageN`, `masterN`, `sheet:Name`, `address` | `Optional[str] = None` |
| value `<name>.<format>` (`original.docx`) | `Optional[Union[Document, Source]] = None`, passed as `Other(...)` |

A flag the table marks `Required` (`render`'s `--slide` and `--page`) has
no default: leaving it out is a `TypeError`. `--pretty` and `--help` are not parameters: `--pretty`
changes whitespace only, and help is `help()`.

```python
    def find(self, query: str, *, ignore_case: bool = False,
             view: Optional[Literal["markup", "final", "original"]] = None) -> Result:
        r"""...what docx.help("find") says..."""
        return self._json("find", (("--ignore-case", ignore_case), ("--view", view)), (query,))

    def validate(self, *, against: Optional[Union["Document", Source]] = None) -> Result:
        return self._json("validate", (("--against", None if against is None else Other(against)),))

    def apply(self, plan: PlanInput, *, changed: Optional[Literal["ids", "full"]] = None,
              files: Optional[Files] = None) -> "Applied[Document]":
        return self._apply(plan, (("--changed", changed),), files=files)

    @classmethod
    def create(cls, plan: Optional[PlanInput] = None, *, html: Optional[Text] = None, files: Optional[Files] = None,
               engine: Optional[Engine] = None) -> "Created[Document]":
        return cls._create(None if plan is None else plan_bytes(plan, "docx"),
                           (("--html", None if html is None else Other(text_bytes(html))),), files=files, engine=engine)
```

A command method's docstring opens with the command's summary from the
table, then a paragraph for its shape saying what the SDK returns, then
what the command does and its keyword arguments, in the SDK's words: no
docstring names a flag or a command line (`test_help_speaks_python`).
`Engine.help` is the program's own text. Dry runs and the module-level
functions refer to the method instead of repeating the help. Reserved method names:
those of `_document.Document`.

`errors.py`: one class per code, `pytext.Class(code) + "Error"`
(`io` is `IoError`, not the builtin `IOError`), each with a one-line
docstring naming its code, and `BY_CODE`. It imports `EngineError` from
`._run`; `_run._failure` imports `errors` when it builds an exception.

## 5. How a call runs (RUNTIME)

### The transport seam

`Document`, `Engine` and the generated modules never start a process.
They build a `Request` (format, command, args with `InputFile`s for
snapshots, `stdin` bytes, `files`, an `output` path, `json`) and call
`Transport.send`, which returns a `Response` (the parsed result or the
bytes printed, and whether the output was written) or raises
`EngineError`, `EngineTimeout` or `EngineFailure`. An `Engine` owns its
transport privately and builds it on first use from its settings; there
is no public way to pass one (`Engine._transport()` is the private
accessor tests replace).

`ProcessTransport`, the only implementation, runs the program once per
request, the way `run()` does:

- A new private directory holding `work/` (the program's working
  directory, with the request's `files`, each name checked as `run()`
  checks it), `tmp/` (its `TMPDIR`), and files for what it prints, so a
  large result cannot fill a pipe. Removed on every path.
- Argv, never a shell: `[binary, format, command, --flag=value..., "--",
  args...]`. Flags go before `--` in `--name=value` form, so text that
  starts with `-` (a query) is never read as a flag (checked: `docx find
  -- f.docx -draft`).
- Environment: the names of `engine.inherit` that are set in
  `os.environ` (`PATH`, `DD_SOFFICE`, `PPTX_SOFFICE`, `HOME`: what
  finding LibreOffice and a PDF rasteriser takes), then `engine.env`,
  then `TMPDIR`. Nothing else. `Engine(inherit=())` is `run()`'s empty
  environment. `run()` itself is unchanged.
- Past `timeout` the program is killed and `EngineTimeout` raised; the
  program's watchdog (`internal/soffice`) takes LibreOffice down when
  the program dies. The default, 180 s, is longer than the 120 s the
  program allows LibreOffice, so its own `operation_failed` arrives
  first.
- Exit 0: the result. Exit 1 or 2 with an errors object:
  `errors.BY_CODE[first code]`, else `EngineError`. Anything else:
  `EngineFailure`.

### Above the seam

- **Snapshot.** `open` makes a directory with `tempfile.mkdtemp`
  (mode 0700, under `engine.scratch`), writes the source to
  `document.<format>` in it and hashes the bytes on the way. The
  directory is removed by `weakref.finalize` when the last `Document`
  sharing it is closed or collected, and at interpreter exit.
  `with_engine` and a no-op `apply` share the snapshot.
- **New documents.** For `apply` and `create` the SDK makes the next
  snapshot's directory first and names its file as the request's
  `output`. When the response says it was written, that file becomes the
  new `Document` (its `base` is the result's `new_base`; RUNTIME asserts
  they agree, `EngineFailure` otherwise). On a no-op, a dry run or an
  error the directory is removed. `_file` uses a file of its own and
  returns the bytes.
- **Recognition.** `Engine.recognise` sends `apply <file>` with no
  format and no plan and reads `format` from the `usage` errors object
  (the program recognises the document before it checks the arguments).
  Any other error is raised as it is (`invalid_document` for a file that
  is no package). The program has no command that only names the format;
  see open question 4.
- **What the SDK checks itself**: Python values it must convert (a
  source, an empty list for a flag, which the program would read as no
  filter, a file name, a plan's format against the document's, a closed
  document). `TypeError` or `ValueError`, never an `EngineError`, so "the
  program refused" and "the call was malformed" stay apart. Reading a
  path in `open` and writing in `save` raise `OSError`.
- **Security.** The program gets a minimal environment and a private
  working directory. A relative path in a plan resolves there, so it
  reaches only the call's `files`. An absolute path in a plan is read by
  the program as the contract allows (§5): confining an untrusted plan's
  absolute paths is the caller's job, as before. `binary()` checks the
  executable against the wheel's SHA-256; `Engine(binary=path)` uses the
  path as given.
- **Threads.** `Engine`, `Document` and results are immutable and safe to
  share. A `Plan` is a mutable builder: build it in one thread.
- **Source checkout.** A checkout has no `_digests.py` (the release tool
  writes it into the wheel). New `_build.py` does the import once: with
  it, the wheel's values; without it, `VERSION = "0.0.0"`, `DIGESTS = {}`,
  `TOOLS` and `COMMANDS` from `_spec.py`. `binary()` with empty `DIGESTS`
  returns `$DOCUMENTDRIVER_BINARY` if set, else `bin/documentdriver` of
  the checkout (three directories above the package; `make build`), and
  hashes nothing. In an installed wheel the variable is ignored, so the
  self-check cannot be switched off from the environment. A committed
  `_digests.pyi` types the module for mypy and ships in the wheel.

### Nothing public blocks a worker later

Checked against what a long-lived child over pipes (as esbuild and
Playwright have) would need:

| Public promise | With a worker |
| --- | --- |
| A `Document` is a file the SDK owns, addressed by path in a `Request` | unchanged; a worker opens the same path, and could cache a parsed document by `base` |
| `close()` and collection only release the snapshot | unchanged. `Engine` has no `close()` today; adding one (and a with-statement) to stop a worker is additive, and `ProcessTransport.close()` already exists as a no-op |
| `timeout` is per call, `EngineTimeout` on expiry | the transport kills and restarts the worker; other calls in flight on it fail with `EngineFailure` unless it runs one request at a time per worker |
| `env` and `inherit` are settings of the engine, not of a call | a worker's environment is fixed at its start; this is why no call takes an environment. Two engines with different `env` are two workers |
| `files` are "reachable by plain name for the call" | not tied to a working directory in any signature; a worker needs a per-request directory to resolve them in, which is part of its protocol |
| Thread-safe `Document` and `Engine` | the transport serialises or pools; `Transport.send` is already required to be thread-safe |
| Sync API | an async transport can be added beside it; no public type exposes a process or a pipe |
| The scratch `TMPDIR` is per call | not promised publicly (`scratch` only names where private files live) |

## 6. Coverage

Checked against `documentdriver <format> help <command>` of the build at
this commit and against the `cli.App` tables (22 commands). `D` is the
format's `Document`.

| Format | Command and flags | SDK |
| --- | --- | --- |
| all | `--version` | `documentdriver.version()`, `Engine.version()` |
| all | `help`, `help <format> [<topic>]`, `<format> help [<command>\|<topic>\|<op>]`, `--help` | `documentdriver.help(format, topic)`, `D.help(topic)`, `<module>.help(topic)` |
| all | format left out | `documentdriver.open`, `documentdriver.recognise` |
| all | `--pretty` | not exposed: whitespace only |
| all | `read`, `find` `--format text` | not exposed: `result["markup"]` and the matches are the same text |
| docx | `read [--kind] [--view]` | `D.read(kind=, view=)` |
| docx | `find <query> [--ignore-case] [--limit]` | `D.find(query, ignore_case=, limit=)` |
| docx | `apply <plan> [--dry-run] [-o] [--changed]` | `D.apply(plan, changed=, files=)`, `D.apply_dry_run(...)`; `-o` is the new snapshot |
| docx | `diff <other> [--changed]` | `D.diff(other, changed=)` |
| docx | `validate [--against]` | `D.validate(against=)` |
| docx | `xml [<part\|address>]` | `D.xml(part_or_address=None)`, `D.xml_bytes(...)` |
| docx | `create [<plan>] [--html] [--dry-run] -o` | `docx.create(plan=None, *, html=, files=, engine=)`, `docx.create_dry_run(...)` |
| all | topics `ops`, `schema`, ..., `<op>` | `docx.help("schema")` |
| pptx | `read [--slide] [--format json] [--detail] [--ids] [--region] [--units]` | `D.read(slide=None, *, detail=, ids=, region=, units=)` |
| pptx | `read --format svg` | `D.read_svg(slide=None, *, detail=, ids=, region=, units=)` |
| pptx | `find <query> [--ignore-case] [--slide] [--limit]` | `D.find(query, ignore_case=, slide=, limit=)` |
| pptx | `apply <plan> [--dry-run] [-o] [--changed]` | `D.apply(plan, changed=, files=)`, `D.apply_dry_run(...)` |
| pptx | `create [<plan>] [--dry-run] [--size] [--accents] [--fonts] -o` | `pptx.create(plan=None, size=, accents=, fonts=, files=, engine=)`, `pptx.create_dry_run(...)` |
| pptx | `xml <address>` | `D.xml(address)`, `D.xml_bytes(address)` |
| pptx | `render --slide -o [--overlay] [--ids] [--scale]` | `D.render(slide, *, overlay=, ids=, scale=)` |
| pptx | topics `html`, `ops`, `<op>` | `pptx.help(topic)` |
| xlsx | `read [--sheet] [--range] [--view] [--group] [--limit] [--kind] [--detail]` | `D.read(sheet_or_range=None, *, sheet=, range=, view=, group=, limit=, kind=, detail=)` |
| xlsx | `find <query> [--ignore-case] [--sheet] [--view] [--limit]` | `D.find(query, ignore_case=, sheet=, view=, limit=)` |
| xlsx | `apply <plan> [--dry-run] [-o] [--changed] [--recalc]` | `D.apply(plan, changed=, recalc=, files=)`, `D.apply_dry_run(...)` |
| xlsx | `create [<plan>] [--dry-run] [--recalc] -o` | `xlsx.create(plan=None, recalc=, files=, engine=)`, `xlsx.create_dry_run(...)` |
| xlsx | topics `hazards`, `ops`, `values`, `<op>` | `xlsx.help(topic)` |
| vsdx | `read [--page] [--master] [--format json] [--detail] [--ids] [--region] [--units]` | `D.read(page_or_master=None, *, page=, master=, detail=, ids=, region=, units=)` |
| vsdx | `read --format svg` | `D.read_svg(...)` |
| vsdx | `find <query> [--ignore-case] [--page] [--limit]` | `D.find(query, ignore_case=, page=, limit=)` |
| vsdx | `xml <address>` | `D.xml(address)`, `D.xml_bytes(address)` |
| vsdx | `media <address> -o` | `D.media(address)` |
| vsdx | `apply <plan> [--dry-run] [-o] [--changed]` | `D.apply(plan, changed=, files=)`, `D.apply_dry_run(...)` |
| vsdx | `create [<plan>] [--dry-run] -o` | `vsdx.create(plan=None, files=, engine=)`, `vsdx.create_dry_run(...)` |
| vsdx | `render --page -o [--overlay] [--ids] [--scale] [--renderer]` | `D.render(page=, overlay=, ids=, scale=, renderer=)` |
| vsdx | topics `fonts`, `html`, `ops`, `<op>` | `vsdx.help(topic)` |
| docx, pptx, xlsx, vsdx | hidden `--seed`, `--clock` (docx `apply`: `--clock` only; xlsx `create` has neither) | not exposed (outside the contract); `run()` |
| pptx | hidden `debug` | not exposed |

Operations: 43 docx, 21 pptx, 36 xlsx, 19 vsdx, one `Plan` method each.
`test_surface.py` (section 8) proves the table mechanically from
`_spec.py`.

Behaviours an SDK user should know, all checked on the binary:

- `help <command>` prints `[-o <file>]` for docx `create` and pptx
  `render`, but both refuse without it; the SDK always gives one.
- pptx, xlsx and vsdx `create` have no `--changed`.
- A no-op `apply` writes no file for all four formats (`saved` absent,
  `parts` `[]`, `new_base` equal to `base`).
- A plan's faults that need no document come together: one `EngineError`
  with several `errors`; its class is the first one's.
- An error's `span` counts in the JSON text sent. The SDK sends a
  builder or a dict as compact JSON on one line, so use `path`.

## 7. Packaging and release (SHIP)

- **Wheel.** `tools/release/wheel.go` `readPackage` already walks
  `packaging/python/documentdriver` recursively, so the new modules, the
  format packages, `py.typed` and `_digests.pyi` are packed and listed in
  `RECORD` with no change to the packing. Tests stay outside the package
  (`packaging/python/tests`). Changes: `metadata()` gains `Classifier:
  Typing :: Typed` and a description whose Python section shows the SDK
  (the docx example of section 2, shortened) before `run()`; `verify.go`
  additionally requires `documentdriver/py.typed`, and every path
  `pysdkgen` generates, in the wheel, and refuses a wheel holding
  anything under `documentdriver/` that is not `.py`, `.pyi` or
  `py.typed`. `_digests.py` stays generated by the release tool.
- **Smoke.** `packaging/python/smoke.py` keeps every check and adds
  `check_sdk()` on the installed wheel: docx create, find, apply, save,
  reopen; xlsx create with a plan and read; vsdx create with a plan and
  `render(renderer="svg")`; pptx open of `testdata/soffice/diagram.pptx`
  (found from `__file__`), read and a no-op apply; one error class per
  path (`NotFoundError`, `StaleBaseError`, `UsageError`); `open()` of
  each of the four gives its class; `py.typed` is beside the package.
- **Makefile.**
  - `pysdk-gen`: `go run ./tools/pysdkgen`.
  - `pysdk`: needs `uv`. Builds `bin/documentdriver`; runs
    `python -m unittest discover -s packaging/python/tests -t packaging/python`
    with `PYTHONPATH=packaging/python` and
    `DOCUMENTDRIVER_BINARY=$(BIN)/documentdriver`, once under
    `uv run --no-project --python 3.8` and once under the newest Python
    uv has; then `uv run --no-project --with mypy==<pinned> mypy --strict
    packaging/python/documentdriver`. mypy's lowest target is now 3.10,
    so 3.8 compatibility is what the 3.8 test run proves, not mypy.
  - `pysdk` joins `CI_STEPS` (open question 2). The drift test needs
    nothing: it is a Go test, so `make test` runs it.
- **Docs.**
  - `AGENTS.md`, the Python rule: replace "a runner over the contract's
    streams and exit codes, never a second copy of its commands or
    operations; `make release-smoke` tests it" with "a runner over the
    contract's streams and exit codes and a typed SDK on top
    (`docs/python-sdk-design.md`). Its per-format modules (`<format>/`,
    `errors.py`, `_spec.py`, `_formats.py`) are generated by
    `tools/pysdkgen` from the command and operation tables and never
    edited; hand-written Python names no command, flag, operation or
    plan field, and reaches the program only through `_transport.py`
    **[enforced: `TestCommittedOutputs` in `tools/pysdkgen` for the
    generated files; review for the rest]**. `make pysdk` and
    `make release-smoke` test it." Add `go run ./tools/pysdkgen` to the
    workflow beside the coverage report: "regenerate when a command,
    flag, operation or plan field changes".
  - `docs/plan.md`: line 5, "MCP, WASM and Monty bindings are out of
    scope; Python has an SDK over the program
    (`docs/python-sdk-design.md`)". The "Python access" row: "The
    `documentdriver` wheel: the program plus a standard-library SDK
    generated from its tables (`documentdriver.docx`, …) over the runner
    (`run`, `EngineError`, `binary`)".
  - `docs/contract.md` §12 stays: the SDK is a client of the contract,
    not part of it.
  - `README.md`, Python section: the SDK example first, then `run()` as
    the low-level call; Layout row for `tools/pysdkgen`.
  - `RELEASING.md`, "The wheel's import package … is small": describe
    the SDK in one paragraph and keep the `run()` bullets; note
    `make pysdk` in "Cutting a release" step 1.

## 8. Tests

Python tests are `unittest`, standard library only, in
`packaging/python/tests`. Without the binary they fail; they do not
skip.

- `test_runtime.py` (RUNTIME): the hand-written layer, through a
  two-method `Document` subclass defined in the test, so it needs no
  generated module. It also runs the document tests once through a fake
  `Transport` that records requests, to prove nothing above the seam
  starts a process.
- `test_docx.py`, `test_pptx.py`, `test_xlsx.py`, `test_vsdx.py` (SHIP):
  the examples of section 2 as tests, with the values shown there.
- `test_surface.py` (SHIP): for every format in `_spec.COMMANDS`, every
  command has a method (or classmethod) and every flag that is not
  hidden, `out`, `dry-run` or `pretty` is a parameter of it (`format` is
  covered by the `read_<value>` methods); every name in `_spec.OPS` is a
  `Plan` method whose call with only required arguments yields an op
  with that `"op"`; every `ERROR_CODES` entry is in `errors.BY_CODE`; no
  public name or signature of the SDK modules contains `argv`, `stdin`,
  `stdout`, `subprocess` or `exit` (the existing `run` API and
  `EngineError.exit_code` excepted).
- Go: `tools/pysdkgen/**` tests (`TestCommittedOutputs`, `TestSettings`,
  generator unit tests). LibreOffice-dependent Python tests (`recalc`,
  `render` without `renderer="svg"`) skip with a stated reason when
  `soffice` is not found, as the Go tests do.

## 9. Work split

Committed with this page (the foundation; nothing else must land first):
the interface stubs, `tools/pysdkgen` (`main.go`, its drift test,
`tables/`, `pytext/`, stub `plangen/` and `docgen/`), and `OpDocs()` in
the four `internal/<format>/cli` packages.

Four chunks, disjoint files, each on `wt/pysdk-<id>` from this commit.
The seams are the stubs (Python) and `tables` + `pytext` (Go). No chunk
edits another's files; a need there is a `NEEDS-DESIGN` report.

### PLANGEN

Owns `tools/pysdkgen/plangen/**` and the generated
`packaging/python/documentdriver/{docx,pptx,vsdx,xlsx}/plan.py`.

- `Outputs()` per section 4 "plan.py", from `tables.Formats()`.
- Unit tests: the type-word table (each word above, and an unknown word
  is an error); TypedDict splitting; a reserved-word field (`with`,
  `as`, `from`) becomes `with_`, `as_`, `from_` with the wire name in
  `_op`; name collisions fail.
- Acceptance:
  - `go test ./tools/pysdkgen/...` and `go run ./tools/pysdkgen -check`
    pass after `go run ./tools/pysdkgen`.
  - Each `plan.py` has exactly 43, 21, 19 and 36 operation methods
    (docx, pptx, vsdx, xlsx).
  - `cd packaging/python && mypy --strict documentdriver/docx/plan.py
    documentdriver/pptx/plan.py documentdriver/vsdx/plan.py
    documentdriver/xlsx/plan.py` reports no error in those files (the
    stubs type-check; errors in `_run.py` and `__init__.py` are RUNTIME's
    until it lands).
  - `uv run --no-project --python 3.8 python -m py_compile` on the four.
  - Shape checks (a Go test on the generated text): docx
    `Plan.__init__(self, *, change_mode: Literal["track", "direct"],
    author: Optional[str] = None, styles: Optional[Sequence[PlanStyles]]
    = None, base: Optional[str] = None, contract: Optional[int] = None)`;
    pptx `units: Optional[Literal["pt", "emu"]] = None`; vsdx
    `Literal["pt", "in"]`; xlsx only `base` and `contract`; docx
    `text_replace` as in section 4; vsdx `object_add(..., from_:
    Optional[Sequence[float]] = None, ...)`; pptx `object_set(..., fill:
    Optional[Json] = None, ...)`; vsdx `fill:
    Optional[Union[Literal["none"], Mapping[str, Json]]]`; xlsx
    `range_set(self, *, at: str, values: Sequence[Sequence[Json]])`;
    docx `row_insert(self, *, at: str, position: Literal["before",
    "after"], count: int, as_: Optional[str] = None)`.

### DOCGEN

Owns `tools/pysdkgen/docgen/**` and the generated
`packaging/python/documentdriver/{docx,pptx,vsdx,xlsx}/__init__.py`,
`errors.py`, `_spec.py`, `_formats.py`.

- `Outputs()` per section 4 "`<format>/__init__.py`" and section 3.
- Acceptance:
  - `go test ./tools/pysdkgen/...`, `-check` clean after generating.
  - The methods of section 6, exactly: docx `read find apply
    apply_dry_run diff validate xml xml_bytes create create_dry_run`;
    pptx `read read_svg apply apply_dry_run xml xml_bytes create
    create_dry_run render`; xlsx
    `read find apply apply_dry_run create create_dry_run`; vsdx `read
    read_svg find xml xml_bytes media apply apply_dry_run create
    create_dry_run render`.
  - Signature checks on the generated text: docx `find`, `validate`,
    `apply`, `create` as in section 4; xlsx `read(self, *, sheet:
    Optional[str] = None, range: Optional[str] = None, view:
    Optional[Literal["cells", "values", "formulas"]] = None, group: bool
    = False, limit: Optional[int] = None, kind: Optional[Literal[
    "workbook", "comments"]] = None, detail:
    Optional[Literal["styles"]] = None) -> Result`; xlsx `create(cls,
    plan: Optional[PlanInput] = None, *, recalc: bool = False, files=…,
    engine=…)`; vsdx `render(self, *, page=…, overlay=…, ids=…, scale=…,
    renderer: Optional[Literal["auto", "libreoffice", "svg"]] = None) ->
    Output`; no `seed`, `clock`, `pretty`, `out`, `dry_run`, `format`
    parameter anywhere.
  - `errors.py` has the 14 classes of section 3 in that order, and
    `ERROR_CODES` equals the `Code…` constants.
  - `_spec.TOPICS == {"docx": ("html", "ops", "schema"), "pptx": ("html",
    "ops"), "vsdx": ("fonts", "html", "ops"), "xlsx": ("hazards", "ops",
    "values")}`; `len(_spec.OPS[f])` is 43, 21, 19, 36.
  - mypy and py_compile as PLANGEN, on its files. `<format>/__init__.py`
    imports `.plan`; until PLANGEN merges, check with a local one-line
    `plan.py` (`class Plan(_Plan): format = "docx"`) that is not
    committed.

### RUNTIME

Owns `packaging/python/documentdriver/{__init__,_run,_build,_types,
_engine,_transport,_results,_plan,_document}.py`, `_digests.pyi`,
`py.typed`, `packaging/python/tests/{__init__,test_runtime,helpers}.py`.

- Implements the stubs and section 5; annotates `_run.py` and
  `__init__.py` for `mypy --strict`; keeps every behaviour `smoke.py`
  checks. `ProcessTransport` and `run()` share one private function for
  the process itself. `documentdriver.open` imports `_formats` lazily;
  until DOCGEN merges its test is marked expected-failure with that
  reason.
- Acceptance (`test_runtime.py`, with `make build` and
  `DOCUMENTDRIVER_BINARY`; the test subclass has `format = "docx"`,
  `find` through `_json` and `apply` through `_apply`):
  - `open` of bytes, a path and a file object give equal `base`, equal
    to `"sha256:" + hashlib.sha256(data).hexdigest()` and to
    `find(...)["base"]`.
  - A document made with `_create(b"<h1>Report</h1><p>This is a draft of
    the report.</p><p>Second draft paragraph.</p>")`: `find("draft")`
    has 2 matches, texts `"This is a draft of the report."` and
    `"Second draft paragraph."`, indexes 2 and 3; `find("-draft")` has 0
    matches and does not raise.
  - `{"change_mode":"direct","ops":[{"op":"text.replace","at":<first
    id>,"select":"draft","with":"final"}]}`: `written` is true,
    `res.document.base == res.new_base != doc.base`, `doc.base`
    unchanged, `parts == ["/word/document.xml"]`; the same op with
    `"with":"draft"` is a no-op: `written` false, `res.document.base == doc.base`,
    `parts == []`, `new_base == base`. `_dry_run`: `dry_run` true,
    `new_base` is `None`.
  - Errors: `select: "t"` raises `AmbiguousError` with `matches == 3`,
    `path == "ops[0].select"`, `exit_code == 1`; `select: "zzz"` raises
    `NotFoundError`; a wrong `base` (`"sha256:" + "0"*64`) raises
    `StaleBaseError` with `path == "base"`; a plan with ops
    `[text.replace select "", {"op":"nope"}, comment.add at "bad"]` in
    track mode without author raises `EngineError` with four errors,
    codes `invalid_operation, invalid_plan, invalid_operation,
    invalid_plan`, paths `ops[0].select, ops[1].op, ops[2].at, author`;
    `_json("find", (("--no-such", True),), ("x",))` raises `UsageError`
    with `exit_code == 2`; a `Plan` whose `format` is `"pptx"` raises
    `TypeError` and sends nothing. (Until `errors.py` exists the classes
    are `EngineError`; assert on `code`, and on the class once merged.)
  - `Engine.recognise` gives `docx`, `xlsx`, `vsdx` for documents made by
    each create, `pptx` for `testdata/soffice/diagram.pptx`, and raises
    `EngineError` code `invalid_document` for `b"not a package"`.
  - `files`: a pptx plan adding a picture with `image: "p.png"` and
    `files={"p.png": <a PNG>}` succeeds with `parts` including
    `/ppt/media/image1.png`; without `files` it raises code
    `operation_failed` at `ops[0].image`; a file name `../x` raises
    `ValueError`.
  - `Engine(timeout=0.001)` raises `EngineTimeout`; `max_result=10`
    raises `EngineFailure`; the environment the program sees holds
    `TMPDIR` and only inherited names (test with `Engine(binary=<a shell
    script that prints its environment as JSON>)`).
  - With a fake `Transport` installed on the engine (a private hook for
    tests), `find`, `apply`, a dry run and `_file` produce the expected
    `Request`s and start no process.
  - After `close()` every command raises `ValueError`; when the last
    reference to a snapshot is gone its directory no longer exists; no
    directory is left in `engine.scratch` after any test.
  - `save` replaces an existing file and leaves no temporary file;
    `to_bytes()` hashes to `base`.
  - `run()`: the checks of `smoke.py` `check_run` pass unchanged.
  - `mypy --strict` on the owned files; the suite passes under Python
    3.8 and the newest.

### SHIP

Owns `tools/release/**`, `packaging/python/smoke.py`,
`packaging/python/tests/test_{docx,pptx,xlsx,vsdx,surface}.py`, the
`Makefile`, `README.md`, `RELEASING.md`, `AGENTS.md`, `docs/plan.md`.

- Section 7 and the tests of section 8. Written against sections 2 to 6;
  run on the integration branch after the other three merge.
- Acceptance:
  - `make pysdk` passes; `make check` passes; `go test ./tools/release`.
  - `make release VERSION=0.0.0-dev1 && make release-smoke
    VERSION=0.0.0-dev1` pass; the wheel lists `documentdriver/py.typed`,
    `documentdriver/docx/plan.py` and `documentdriver/errors.py`.
  - The four format tests assert the values in the comments of section 2
    (ids and hashes of the docx example are not asserted, only counts,
    texts, alias keys and the shapes; `"0FB23078"` and the like depend on
    the bytes).
  - Also: pptx no-op (`object.move` `dx=0, dy=0` on `slide1/s4`) has
    `written` false; pptx `object.move` at `slide1/s2` raises
    `NotFoundError` at `ops[0].at`; pptx `read(slide="slide1")` lists
    ids `slide1/s4` to `slide1/s10`; pptx `read(slide="slide1",
    units="emu")["size"] == [12192000, 6858000]`; xlsx blank
    `create().document.read()["sheets"][0]["id"] == "sheet:Sheet1"`;
    xlsx without recalc reads `C1` as `{"f": "=A1+B1"}`, with it `{"f":
    "=A1+B1", "v": 3}`; `Engine(env={"DD_SOFFICE": "/nonexistent"})`
    with `recalc=True` raises `OperationFailedError` at `--recalc`; vsdx
    `media("page0/s1")` raises `NotFoundError`; vsdx
    `read()["pages"][0]` has `id "page0"`, `name "Page-1"`, `size [612,
    792]`, `objects 3`; `docx.help("schema")` parses as JSON;
    `documentdriver.version()["version"]` is the release's.

Integration (the dispatcher): merge PLANGEN, DOCGEN and RUNTIME into
`wt/pysdk-int`, run `go run ./tools/pysdkgen`, `make check`, then merge
SHIP and run `make pysdk` and `make ci`.

## 10. Alternatives, future work and open questions

Alternatives considered:

- **A native Python port.** A second implementation of the engine and of
  every operation; the contract's guarantees would have to be proven
  twice. Rejected by the owner's brief and by AGENTS.md.
- **cgo or a shared library** (`ctypes`). Forbidden (no cgo).
- **Parsing `help` text at import time** instead of generating. No
  generator, but no static types, and the surface would depend on help
  wording, which the contract does not fix.
- **Hand-written classes with a parity test.** Readable, but a second
  copy of commands and operations, which AGENTS.md forbids.
- **Results as dataclasses or generated TypedDicts.** No table describes
  results; hand-written ones would drift and break on added keys.
- **A mutable document with `save()` in place.** Familiar, but it hides
  that every apply is atomic and that a failed plan changes nothing; the
  snapshot model states both.
- **`plan.apply()` on a bound plan and `doc.plan()`.** Needs the plan
  generator to know the commands, or untyped `**kwargs`. `doc.apply(plan)`
  and `Plan(base=doc.base)` say the same with no coupling.
- **Async mirror.** Doubles the generated surface for what a thread
  gives.

Future work, not designed here:

- **A persistent worker** behind `Transport`: one long-lived child
  answering requests over pipes. Gain: the process start, measured at
  about 9 ms of an 11 to 12 ms small call, and a chance to keep a parsed
  document between calls. Cost: a new mode of the Go program (a framed
  protocol, per-request working directory and limits, cancellation), a
  second surface to hold to the contract, memory that lives between
  calls beside many agents, and crash and restart handling in Python.
  The table in section 5 shows no public change would be needed.

Open questions (the default is what the chunks build):

1. **Plan settings have no table.** Default: listed in
   `tools/pysdkgen/tables` and pinned to the decoders by `TestSettings`.
   Cleaner: each format's `ops` exports its settings as `[]cli.FieldDoc`
   and its `ParsePlan` takes the names from it; `tables` then reads
   that. It touches four decode paths, so it waits for the owner.
2. **`make pysdk` in `make ci`?** Default: yes. It needs `uv`, and
   network once (Python 3.8, mypy). Without it the SDK's hand-written
   half is gated only by `make ship`.
3. **pptx `fill`, `line`, `path`, `text`, `custom`**: settled. A plan type
   with a wire form of its own lists its fields with `help_object`, which
   help prints and both SDKs type.
4. **Recognising a format costs a deliberate usage error.** A command
   that prints `{"format": ...}` for a file would be a contract
   addition. Default: the probe of section 5.
5. **`DOCUMENTDRIVER_BINARY`** is read only in a source checkout.
   Default: keep it out of installed wheels; `Engine(binary=...)` is the
   override there.
6. **Async.** Default: none in this version.
7. **Contract §12** says language bindings are not in the contract.
   Default: unchanged; the SDK is documented in this page, README and
   RELEASING, and versioned with the wheel.

Noticed while designing, not part of this work: the hint of an unknown
operation is "run `docx help ops`" (`cli.Decoder.UnknownOp` joins the
tool name by hand), a command that does not exist; it should be built
with `cli.Spell`.
