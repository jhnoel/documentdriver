# Agent notes

documentdriver ships one program, `documentdriver <format> <command>`, with
four formats on one OOXML engine: `pptx`, `docx`, `xlsx` and `vsdx`
(Visio). The program is Rust, in `crates/`. The Go program (`cmd/`,
`internal/`) is not shipped: it is the reference the Rust one is compared
with (`docs/switch.md`). Agents run the program on documents they did not
write, so every input is untrusted.

Read before changing anything:

- `docs/contract.md`: the agent contract every format follows (commands,
  plans, results, errors, addresses, HTML). It is signed off by the owner;
  a change to what an agent sees starts there.
- `docs/rust-port.md`: how the crates map to the Go packages, the types,
  the behaviour traps, the known differences.
- `docs/design.md`: the engine and every recorded decision (vsdx:
  `docs/vsdx-design.md`). It names Go packages: `internal/a/b` is crate
  `a_b`. Decisions there override general advice here.

A rule marked **[enforced]** fails `make check`, `make ci` or a hook when
broken. **[enforced: Go]**, or a mark that names a `Test…` function or
archtest, holds for the Go tree only and is a **[review]** rule for the
crates, and **[review]** is required but not
automated. A [review] rule is still a rule; when you automate one, change
its mark.

## Workflow

- Work in your own git worktree under `.worktrees/` and commit on a
  `wt/<task>` branch. Never commit in the main checkout; the maintainer
  works there.
- There is no hosted CI: the gate is local. Install the hooks once per
  clone with `make hooks` and never bypass them with `--no-verify`.
  Pre-commit runs rustfmt, clippy, `tools/deps.sh` and `tools/hygiene.sh`
  on what is staged (and gofmt and `go vet` when Go is). Pre-push needs a
  recorded pass of `make ci` for every pushed commit; it is recorded by
  tree and tool versions for all worktrees. Run `make ci` before
  `git push`: git connects before the hook runs, and the remote drops the
  connection during a long one.
- `make check` before every commit: format, clippy, all Rust tests,
  dependencies, the generated SDK files, and the Go tools that release.
- `make ci` before merging to main **[enforced: `.githooks/pre-push`]**:
  `tools/ci.sh` runs every step of `tools/rust-check.sh` (its header lists
  them), both SDK suites, `go-tools` and, last and alone, `make scaling`.
- `make parity` replays the recorded cases on the Go and the Rust program
  and compares them on mutated ones; `make go-check` is the whole Go gate
  (it needs `make tools`). Run both when you touch `cmd/` or `internal/`.
- Behaviour is changed in both programs, with the cases recorded again
  (`crates/parity/README.md`), until the owner removes the Go one
  **[review]**.
- Manual only: `make fuzz` (compares the parsers of both programs on
  mutated input), `make go-fuzz`, `make corpus` (pptx laws of the crates),
  `make go-corpus` (the full sweep; `SHARD=i/n` splits either over
  machines, see the Makefile), `make conformance`, and the Office smoke
  targets. Go corpus suites run their files through `internal/corpustest`.
- `make conformance` is the OOXML conformance gate (ECMA-376 schemas,
  package integrity, Open XML SDK validator;
  `tools/conformance/README.md`) on the built program. It needs `uv` and
  `dotnet`, and fails on error kinds an output has that its input did not.
  Run it when a change can alter what an operation writes.
- Paths are repo-relative; never write an absolute home, temp or user path
  into a tracked file **[enforced: `tools/hygiene.sh`,
  `TestNoAbsoluteHomePaths`]**.
- Credentials come from the environment or the caller, never from code,
  files in the repo, or the keychain. The repository is public:
  `docs/rust-port.md` (Public repository) says what may not be pushed.
- Data stays out of git: `corpus/`, `eval/bundles/` and `results/` are
  gitignored. Commit only small fixtures you authored, with provenance.
- Long waits: never write `pgrep -f` loops (they match themselves and
  never exit). Use exact process names (`pgrep -x`) with a deadline.
- Python is for throwaway analysis only (`uv run`). The exceptions are the
  dev-only conformance gate and the shipped SDK
  `packaging/python/documentdriver`: standard library only, Python 3.8 and
  later (`docs/python-sdk-design.md`). It reaches the program only through
  `_transport.py`. `make pysdk` tests it.
- The JavaScript SDK `packaging/js/documentdriver` (`docs/js-sdk-design.md`)
  is ES modules with no dependencies and no build step, and stateless: a
  call is one run of the program, and nothing is kept between calls (owner
  decision). What `embed.js` is made of uses only ECMAScript at load.
  `make jssdk` tests it on the native program, the WebAssembly build and in
  QuickJS.
- The per-format modules of both SDKs are generated and never edited;
  hand-written SDK code names no operation or plan field **[review]**.
  When a command, flag, operation or plan field changes, run
  `cargo run -p sdkgen` **[enforced: `rust-check.sh sdkgen`]**.

## Dependencies and builds

- One external crate, `miniz_oxide` (with `adler2`), pinned exactly; no
  build scripts, no git sources **[enforced: `tools/deps.sh`]**. Adding one
  is the owner's decision. What std lacks is in `gostd`.
- No `unsafe`, tests included, without exception **[enforced:
  `tools/deps.sh`]**.
- The compiler is pinned in `rust-toolchain.toml`; builds use `--locked`.
- A release is reproducible: two builds of a commit are identical
  **[enforced: `make repro`; `make release-check` for the packages]**.
- The program builds for `wasm32-wasip1` and replays the cases there
  **[enforced: `rust-check.sh wasip1 wasm`]**. `tools/build-wasm.sh` is the
  only place that makes the WebAssembly that ships, `tools/rust-release.sh`
  the native programs.
- A crate that ships has its licence in `packaging/licenses`
  (`tools/licenses.sh`) **[enforced: `tools/release`]**.
- Go: standard library only, no `require` in `go.mod` **[enforced]**, no
  `unsafe`, no cgo **[enforced: `TestNoUnsafeNoCgo`]**.

## Style

- rustfmt and clippy without a warning **[enforced]**. Allow a lint only at
  the item, with the reason; the workspace's exceptions are in
  `Cargo.toml`.
- The crates keep the names, files and structure of the Go packages
  (`docs/rust-port.md`): write natural Rust inside a body, but do not
  restructure what the Go side has beside it.
- Never discard an error with `let _ =` without a comment saying why.
  Wrap with context.
- A doc comment on every function, exported or not, that says what it
  does: it is how the next agent finds it **[enforced: Go]**. Small files,
  one concern each.
- No global mutable state. No `todo!`, and no panic on input: a panic in a
  reader or operation is a bug, even on a malformed document.
- Go code follows the Google Go Style Guide, gofmt **[enforced]** and
  golangci-lint **[enforced: `make go-check`]**. An exclusion names the
  linter, the rule and the reason.

## Untrusted input

Every `.docx`/`.pptx`, plan and HTML fragment comes from somewhere you do
not control. Code that reads them must fail with an error, never crash,
hang or exhaust memory.

- Zip: bound what you decompress, on bytes actually read, not declared
  sizes. `opc` applies its default limits (256 MiB per part, 1 GiB in
  total, 1000:1 above 1 MiB, 20,000 entries, shared data); change them by
  argument, never by an environment variable **[enforced:
  `crates/documentdriver/tests/limits.rs`, the `opc` tests]**.
- XML: the tokenizer caps nesting at `tree`'s `MAX_DEPTH` (512) and the
  HTML text grammar at 128. A recursive walk is over trees the tokenizer
  built, or carries its own depth or cycle limit **[enforced for the cap:
  `depth_test.rs`; review for new walkers]**.
- Parsed trees live as long as the process (`docs/rust-port.md`, Types):
  never parse in a loop what one parse can give.
- Never expand XML entities beyond the five predefined ones; never fetch
  external resources named in a document. (HTML input decodes the HTML5
  named character references, from the standard library's table.)
- Part names, relationship targets and paths from a document never reach
  the filesystem; the tool writes only to paths its caller gave it.
- Every parser of untrusted input is a target of `crates/difffuzz`
  (`make fuzz`), or reached by its `program` target (`make parity`), and has a Go `Fuzz` function with committed seeds
  (`make go-fuzz`) **[enforced for the seeds: `make go-check`]**. Report a
  crash, hang or memory blow-up to the maintainer privately; it is not
  committed until they decide.
- `make go-check` runs the Go race detector and `govulncheck`. For the
  crates nothing checks advisories: look `miniz_oxide` up at each release
  **[review]**.

## Performance and memory

Measure before and after; do not optimise by intuition.

- Cost is linear in the document. On an input of four times the units, an
  operation may need at most 5.5 times the peak memory (`make test`, on
  Linux) and 8 times the time (`make scaling`, alone on an idle machine)
  **[enforced: `laws::scales`, `laws::time_scales`]**. Add a case for a new
  command or operation family. Budgets and numbers are in
  `docs/design.md` (Scaling and memory budget).
- Never build a list of a node's children, scan every relationship, or
  re-read a part inside a per-element or per-operation loop; walk the
  tree, keep a map, or reuse the read you have **[enforced: Go]**.
- Read lazily and copy through: parse only the parts an operation needs;
  untouched zip members are copied compressed and untouched XML as
  original bytes.
- The program runs beside many parallel agents, so memory outranks a few
  percent of time. Do not hold more than one copy of a part's bytes.
- A change to the tokenizer, tree, OPC or an operation's hot path has
  before and after numbers in its commit message, from at least 10 runs.

## Architecture rules (all formats)

All **[enforced: Go]** (`internal/archtest`) unless marked, so **[review]**
for the crates. The rules name Go packages; the crate of `internal/a/b` is
`a_b`, and a `FooBar` there is `foo_bar`.

- No `encoding/xml` outside `eval/`; OOXML goes through
  `internal/ooxml/tree`.
- Tree mutation only in `internal/opc` and the edit core
  (`internal/ooxml/edit`); a format's edit layer (`internal/pptx/ops/edit`,
  `internal/docx/edit`) mutates only through the core's `Handle` and
  unit placement. Inserts only in the core's `place.go`, `unit.go` and `structure.go`,
  through schema-placed helpers that read the generated child order
  (`Ensure`, `AppendEach`, `AppendExt`, `ReplaceChildren`, `ReplaceRun`,
  `SlotEnd`) or next to an existing sibling (`Before`, `After`,
  `JustAfter`), and the structural verbs inside a handle's own content
  (`SplitAt`, `SplitText`, `Wrap`, `Unwrap`, `Rename`, `SetText`).
  The revision core (`internal/docx/revise`) mutates only through region
  handles (`Range`, `Story`, `Part`), including the private, never-saved
  copies the HTML projection settles (`edit.Private`).
- Writes go through `internal/plan` transactions, which verify the
  declared write set at commit: only `internal/opc` and `internal/plan`
  save a package; parts are added, deleted or replaced only by
  operations inside a transaction (`internal/pptx/ops`). A format keeps
  its operations, plan schema, units and hazard kinds on top
  (`internal/pptx/ops.Tx` wraps a `plan.Tx`).
- Never serialise a read model back into OOXML.
- A format's packages (`internal/pptx`, `internal/docx`, `internal/xlsx`,
  `internal/vsdx`) may be imported only from inside the format and from the
  dev-only `eval/` and `tools/`. `cmd/documentdriver` imports one package
  of each, its commands: `internal/<format>/cli`, whose `App(version)` the
  dispatcher runs. The shared engine (`internal/opc`,
  `internal/ooxml/...` including the edit core, `internal/plan`,
  `internal/ids`, `internal/ascii`, `internal/geom`, `internal/casefold`, the link-target rule `internal/linkurl`, the HTML front end `internal/htmlx`, and the test-only law
  harness `internal/laws`) never depends on a format, not even through
  another package. `internal/laws` is imported only by tests. The shared
  agent surface `internal/cli` (the dispatcher `cli.Program`, command grammar, errors object, exit
  codes, plan envelope and decoder, generated help) is part of the shared
  engine and imports no format.
- A command line shown to anyone (help, hint, message, a field's doc text)
  is built by `cli.Spell(format, rest)` and always names the format; a
  usage message names the command in words ("xlsx read: …"). No string
  spells one out (grandfathered shrink-only) **[enforced:
  `TestCommandsSpelledOnce`]**.
- The format of a document comes from `opc.Recognise` (its main part's
  content type in the generated table, `ctypes.FormatOf`), never from its
  name, its part names or a root element **[review]**.
- Content and relationship types come from Office-authored files, never
  from memory: they are constants of `internal/ooxml/ctypes`, generated by
  `tools/ctypesgen` from `provenance.json` (which names the source file of
  every entry), and non-test code outside that package and its generator
  never spells one as a string literal **[enforced:
  `TestContentTypesFromTable` in `internal/archtest`; table drift:
  `TestTableDrift` in `tools/ctypesgen`]**. Add or refresh entries with
  `ctypesgen -extract` over the corpora (see its doc comment), then
  `go generate ./internal/ooxml/ctypes`.
- No second XML lexer/codec: tokens/entities/escapers only via `xmlscan`
  (allow xmlscan/tree/splice Writer/htmlx/formula; grandfathered
  shrink-only) **[enforced: `TestOneXMLLexer`]**.
- JSON only via `cli`: no `encoding/json.Marshal`/`MarshalIndent`/
  `NewEncoder` outside `internal/cli`, the formats' `cli` and `cmd/` (grandfathered shrink-only)
  **[enforced: `TestJSONThroughCLI`]**.
- No exact clone (≥6 body lines, locals renamed by position) across files
  except listed pairs/treeoracle/xlsxtest `colName` (shrink-only)
  **[enforced: `TestNoExactClones`]**.
- Processes only via `soffice`: no `os/exec.Command`/`CommandContext`/
  `LookPath` outside `internal/soffice`,`tools/`,`eval/` **[enforced:
  `TestProcessesThroughSoffice`]**.
- Zips only via `opc`: no `archive/zip.NewWriter` outside `internal/opc`,
  `tools/`,`eval/` (grandfathered docx template/testdeck) **[enforced:
  `TestZipThroughOPC`]**.

## Shared helpers

Names are the Go ones, as above. One capability, one helper: reach for
the helper, never a second copy of it.

| Capability | Use | Never write |
|---|---|---|
| Understand an XML part | `tree.Scan` / `tree.ScanString` + `tree.NSStack` | a visitor-side namespace stack |
| Find byte spans in scanned XML | `xmlscan.Next`, `Attrs`, `FindAttr`, `ElementEnd` | a tag lexer, a quote loop, `strings.Index("</x>")` |
| Attribute value span in a Scan visitor | `tree.Node.AttrSpan` | re-scan of the start tag |
| Change attributes of a tag in bytes | `xmlscan.EditTag` | a tag renderer |
| Sub-node byte edits of a small element | `xmlscan.Apply` | a patch sorter |
| Whole-node edits of a large part | `splice.Patch` + `splice.Writer` | anything else |
| Decode / escape XML | `xmlscan.DecodeText/DecodeAttr/EscapeText/EscapeAttr` (`EscapeAttrMinimal` keeps `>`) | a Replacer, an entity switch |
| UTF-16 parts | `Part.Text`, `Tree`, `OriginalString` in `opc` (`xmlscan.DecodeUTF16` for loose bytes) | a parse of `Part.Bytes` |
| XML names | `xmlscan.ValidQName`, `IsNameStart` | a name table |
| `_xHHHH_` | `sml.UnescapeX`, `sml.EscapeX` | a hex4 |
| SpreadsheetML namespaces, main child | `sml.NS*`, `sml.IsMain`, `sml.MainChild` | a namespace literal |
| Workbook sheets, names, tables | `sml.SheetEntries`, `ResolveSheet`, `DefinedNames`, `ParseTable` | a reader of workbook.xml or a table part |
| Index and count attributes | `sml.ParseIndex`, `sml.IsTrue` | atoi, parseNum |
| A1 cell / area / range | `formula.ParseCell`, `ParseArea`, `ParseRange`, `Range.Normalized`, `Bounds` | parseArea |
| Column letters | `formula.ColumnName`, `AppendColumnName`, `ColumnIndex` | `'A' + n%26` |
| Sheet quoting, prefixes | `formula.QuoteSheet`, `formula.SheetPrefix`, `NeedsQuote` | quoteSheet |
| Unit ids | `model.SheetID`, `NameID`, `Cell`, `Area`, `ParseRef` | `"sheet:"+`, splitting on `!` |
| cols / mergeCells / CF-DV formulas | `sheet.ColRuns`, `sheet.Merges`, `sheet.FormulaTexts` | a walker |
| Part name keys | `opc.PartKey` | `strings.ToLower("/"+name)` |
| New zip bytes | `opc.BuildZip` | `zip.NewWriter` |
| JSON out | `cli.Marshal`, `cli.WriteJSON`, `cli.NonNil` | `json.Marshal` |
| Op tables | `cli.OpIndex`, `cli.ValidAlias` | Lookup/OpOf loops |
| Enum decode, op help | `cli.DecodeEnum`, `cli.FindOpHelp` | planEnum, a hand-written op help |
| LibreOffice | `soffice.Find`, `soffice.Run` | exec.Command, LookPath |
| Office apps (tools) | `tools/internal/officeapp` | pgrep/pkill/open/osascript in a tool |
| Ids and clock | `ids.Source` | rand, time.Now |
| Element sibling | tree sibling links, `model.NextElement`, `model.PrevElement` | a list of a node's children in a loop |
| ASCII case and classes | `ascii.Lower`, `ascii.EqualFold`, `ascii.IsAlpha` and friends | asciiLower, isASCII |
| Case-insensitive find | `casefold.Simple` (simple Unicode folding) | a fold table, `strings.ToLower` on both sides |
| Points, affine maps, box/rotation/flips of a placed object, view number form | `geom.Pt`, `geom.Affine`, `geom.Box`, `geom.Decompose`, `geom.FormatNum` | a matrix type, a decompose, a two-decimal formatter |
| docx body blocks | `model.FindSectPr`, `model.AssetURL`, `model.InsidePPr` | a sectPr, asset or pPr walk in a reader |
| Map keys in sorted order | `slices.Sorted(maps.Keys(m))` | a range over a map plus a sort |
| Content and relationship types | `ctypes` constants | a type string |
| The main part of a package, its format | `opc.MainPart`, `opc.Recognise` | a walk over `_rels/.rels`, a guess from the extension |
| A command line in a text | `cli.Spell` | "`docx help ops`" in a string |
| A command's JSON result | `p.WriteResult` (adds `format`) | `cli.WriteJSON` of a struct with its own `format` |

Before writing a helper, search the repository for an existing one; if
the one you need is unexported or in a package you may not edit, do not
copy it: stop that piece and report `NEEDS-EXPORT: <package>.<name>: <why>`.

## Contract and correctness

- The agent surface is `docs/contract.md`, and every format reaches it
  through `internal/cli`: a command is a `cli.Command`, a failure is a
  `*cli.Error` or `cli.Errors` with one of the contract's codes and the
  path of what is wrong, and a plan is decoded by the `cli` decoder
  (duplicate keys, unknown fields and null are errors; every fault found
  without the document is reported together). Do not print to stderr, add
  a flag syntax or decode a plan another way **[review]**. `help ops` and
  `help <op>` are generated from the format's op table; never hand-write
  an operation list.
- Keys are snake_case, converted from OOXML names by `cli.Snake` only;
  addresses are shown in the form a plan takes them.
- Documents with defects (`docs/contract.md`, section 10): checks only stop
  the tool from introducing a nonconformity. A defect the input already had
  never blocks a read, an edit elsewhere or the save; a part or object that
  cannot be read is left out with a note; an operation refuses only when its
  own target is unreadable, at that operation (`unreadable_target`), never at
  save time. Tests for this are in `internal/pptx/apply/defects_test.go`;
  add a case when you add a reader or a codec.

- Derive facts, never decide. If a fact cannot be derived faithfully, omit
  it and say why; never substitute a default. Readers return an error or an
  absent value, never zero.
- The four-outcome contract holds on every operation: Office opens the
  output without a repair prompt; untargeted content is unchanged; plans
  apply completely or not at all; a no-op save writes nothing. Do not
  normalise, validate or repair content no operation touched.
- Every new property or operation lands with its laws (identity write is a
  no-op, read after write shows the value, untargeted bytes unchanged,
  atomicity under injected failure, sequencing) on fixtures, and on the
  corpus behind `PPTX_CORPUS`. Write them as a table entry of the
  format-neutral harness `internal/laws` (`laws.Suite`); add a check
  outside it only for what it does not model.
- Values written to OOXML are validated against tables generated from the
  pinned ECMA-376 schemas (`internal/ooxml/schema`, one table per
  vocabulary: pml, dml, wml, sml, shared); never hand-write enumerations or
  child orders.
- Output must be deterministic given the same input and plan, except where
  the format requires fresh ids (e.g. `a16:creationId`) or a clock reading;
  those come from one injectable `ids.Source` (`internal/ids`: `GUID()`,
  `Now()`), carried by the transaction (`ops.WithIDs`, `apply.Options.IDs`).
  Production default is crypto-random GUIDs and the real clock; `ids.Fixed`
  takes a seed and a clock. The hidden flags `documentdriver pptx apply --seed N --clock
  RFC3339` select it (either one; defaults seed 0, clock 2000-01-01T00:00:00Z)
  for the bench and for comparing two builds' output; flags, not env vars, and not
  part of the agent contract. Operations
  never call `math/rand`, `crypto/rand` or `time.Now`, and map iteration that
  reaches output is in sorted key order **[enforced: `TestDeterminismSources`
  in `internal/archtest`, Go only, forbids the imports and `time.Now` outside
  `internal/ids` (justified exceptions listed in the test);
  `TestDeterministicBenchPlans` in `internal/pptx/apply` applies every
  `eval/plans` plan twice per seed, byte-identical, and across seeds only
  GUIDs differ (needs `PPTX_CORPUS`); the crates: `output_is_deterministic`
  and the recorded cases]**.

## docx operations

- The operation table is `internal/docx/ops.Ops`: the contract's 43
  operations, one entry each. There is one table.
- An operation lives in its own file, `run_<name>.go` (`text.replace` is
  `run_text_replace.go`; `.rs` in the crates): its Spec struct, its table entry and its `Run`.
  Do not edit `table.go` or another operation's run
  file; shared helpers go in a file of their own **[enforced for the
  layout: `TestOpTable`]**.
- Field names are the contract's (`at`, `as`, `select`, `with`, `html`,
  `to`); addresses are the types in `addresses.go`. A rule's `Path` and
  `Example` are in the contract's grammar **[enforced: `TestRuleExamples`]**.
- Tests build plans from Go values with `ops.NewPlan` (and `ops.Ptr` for
  optional fields), not from JSON text; write JSON only to test the
  decoder.
- docxdriver is not a reference: what an operation accepts, refuses and
  writes follows the contract. A change to what an operation writes passes
  `make conformance`, the laws and the corpus sweeps (`make go-corpus`)
  **[review]**.

## pptx specifics

- Writes go through `internal/pptx/ops`: operations get `edit.Handle`s from
  the workspace resolver (which declares their write set), properties go
  through the codecs in `internal/pptx/ops/prop` (the core's `Codec` and
  `Set`), and new elements only through `Handle.Ensure` or the placed
  inserts: the core's (`AppendEach`, `ReplaceChildren`, ...) and the
  object-level wrappers in `edit/schema.go` (`InsertObject`, `MoveObject`,
  `DuplicateObject`, `GroupObjects`, `Ungroup`, `ReplaceParagraphs`).
  Code that orders children reads the generated schema table
  (`internal/ooxml/schema`) through `edit.ChildOrder`; do not keep a copy.
- `internal/pptx/ops` and everything it imports never depend on
  `internal/pptx/model` (the read model) **[enforced]**.
- The coverage report (`eval/coverage`) is regenerated with
  `go run ./tools/coverage` whenever a reader or codec changes
  **[enforced: staleness test]**. Do not claim coverage a test does not
  prove.

## xlsx specifics

`xlsx` `read`, `find`, `apply` and `create` work (P1 Track A1 and P2):
every operation of `docs/contract.md` (its xlsx parts, merged from
`docs/xlsx-contract-draft.md`, which stays as the record of the
decisions) runs through `internal/xlsx/apply` with the scoped integrity
gate. The design is `docs/design.md` (xlsx, and its "Write (P2)").

- Layering: operations (`internal/xlsx/ops`, one `run_<name>.go` each)
  are thin glue over pure kernels (strings and values in, strings, stats
  and errors out; no I/O, no `*edit.Sheet`) and reach the workbook only
  through the xlsx edit layer (`internal/xlsx/edit`), the only xlsx
  package that splices a part (archtest's `patcherPkgs`). Structural reference adjustment is
  `internal/xlsx/shift`, from a closed list (`help <op>`).
- Values: `range.set` `null` leaves a cell empty and `""` writes an
  empty string (owner decision); one switch point, `ops.EmptyFromNull`.
- Recalculation: the tool never computes a value. A save that changes a
  value, a formula or a sheet's structure sets `fullCalcOnLoad` and
  reports `stale-values`; the calcChain goes when a formula cell is
  added, removed or moved. `--recalc` asks LibreOffice headless
  (`DD_SOFFICE` or `PATH`, run through `internal/soffice`, which kills
  its process group) for the values and splices only `<v>` and `t`.
  Tests that need it skip without it; never open Excel for them.
- Streaming rule: a worksheet's `sheetData` and `sharedStrings.xml` are
  never parsed into a tree (no `Part.Tree()`, `tree.Parse` or
  `tree.ParseString` on them). Read them with `tree.Scan` and write them
  as splices; small parts (workbook, styles, tables, drawings) use the
  tree and the edit core. Non-test xlsx code may call `Part.Tree` or
  the tree parsers only in the files listed in archtest's `xlsxTreeFiles`;
  add a file there when it parses a small part **[enforced: archtest]**.
- Splices (`internal/ooxml/splice`): an edit to a large part is a
  `splice.Patch` of ordered, non-overlapping whole-element span
  replacements over the part's original string, saved with
  `Part.SetPatch` and declared with `WriteSet.DeclareSpliced`; Verify
  refuses any change outside the declared spans. Only the packages on archtest's
  `patcherPkgs` call `SetPatch` outside tests **[enforced: archtest]**.
- Xlsx vocabulary only via `sml`/`model`/`formula`: no namespace literal
  outside `sml`, no `"sheet:"`/`"name:"+` outside `model`, no `%26`
  outside formula column home (grandfathered shrink-only) **[enforced:
  `TestXlsxVocabulary`]**.
- `make excel-smoke SOURCE=in.xlsx OUT="out.xlsx ..."`
  (`tools/excel-smoke`) force-quits Excel: the maintainer approves every
  run, and agents never launch it themselves.
- The corpus is `XLSX_CORPUS` (gitignored; `make go-corpus` passes it
  through), fetched by `eval/corpus/fetch-xlsx.sh` at pinned commits.
  Excel behaviours the design relies on are unverified until experiments
  E1 to E13 (`testdata/xlsx/experiments`) are recorded in
  `docs/design.md`.

## Office oracles

- PowerPoint and Word are the only real check for "opens without repair".
  `tools/pptoracle` force-quits PowerPoint: never run it while the
  maintainer may have PowerPoint open; ask first, and check with
  `pgrep -x "Microsoft PowerPoint"` before each launch.
- PowerPoint is sandboxed: it opens and saves only in its granted work
  folder (`corpus/pptoracle`), as flat files, never subfolders.
- `make word-smoke SOURCE=in.docx OUT="out.docx ..."` (`tools/word-smoke`)
  opens a source and its outputs in Word, flat copies in the same folder,
  and fails an output that prompts for repair or fails to open where its
  source did not. It force-quits Word: the maintainer approves every run,
  and agents never launch it themselves.
- Never launch other GUI apps from automation.

## Delegated work

The general method (designer, implementers, dispatcher, reviewers; chunk
rules; gates) is in the maintainer's global agent instructions. What is
specific to this repository:

- Working files for a phase live in a gitignored `.worktrees/<phase>-work/`:
  `chunks.md` (the chunk plan and every expected-value row), `briefs/`,
  `logs/` (full output of every gate run), `pi-sessions/`, `state/done.txt`
  and the queue and gate scripts (`job.sh`, `queue.sh`, `gate.sh`,
  `merge.sh`). Chunks run in `.worktrees/<phase>-<id>` on
  `wt/<phase>-<id>`; they merge into an integration branch
  `wt/<phase>-int`, and the designer works on `wt/<phase>-design`.
- Chunk ids are unique across a phase, including fix chunks: never reuse
  an id a branch or worktree already has.
- Implementers run through the `pi` CLI, at most 5 at once, each in its own
  tmux window, with stdin closed (`</dev/null`). The maintainer chooses the
  model.
- Briefs tell implementers to search for existing helpers with `gcs "need"`
  (semantic Go function search) before writing one; reports use
  `NEEDS-EXPORT` (see Shared helpers) and `NEEDS-DESIGN` (a row that
  cannot hold, or a line needed in a file the chunk does not own).
- Extension points follow the docx and xlsx op layout: one `run_<name>.go`
  per operation; whether an operation is implemented is derived from that
  file, never from a flag in `table.go`; tests iterate the table. Shared
  test fixtures come from the format's test helper package (`vsdxtest`,
  `xlsxtest`).
- Scaling cases use `laws::scales` and `laws::time_scales`; never
  hand-write a timing loop. Fly Sprites (dd-ci) are not valid for time
  verdicts: run `make scaling` and `make ci` on an idle Mac. Sprites are
  fine for memory on Linux and corpus runs.
- Corpora are fetched by `eval/corpus/fetch-*.sh` at pinned commits into
  the gitignored `corpus/` (`PPTX_CORPUS`, `DOCX_CORPUS`, `XLSX_CORPUS`,
  `VSDX_CORPUS`, each the directory that holds `repos/`, not `repos/`
  itself, except `DOCX_CORPUS`, which holds `ooxmlexport/` and
  `ooxmlimport/` directly). A corpus test skips only when its variable is unset;
  with it set, a named file that is missing fails the test. Third-party
  schemas whose licence forbids redistribution (MS-VSDX) are fetched by
  checksum into an ignored cache (`make vsdx-schema`); only data derived
  from them is committed.
- Office desktop apps are the only proof that output opens; where none is
  available (Visio), say so in the test's doc comment and the report.
  LibreOffice import is a render check, not a validity check.

## Evaluation integrity

- Trial agents get only the tool surface under test (the Pi extension in
  `eval/pi`, no shell or file tools). They must never be able to read task
  specs, rubrics, graders, other trials or the repo.
- A trial that touched hidden files is a harness error, not a result.
  Never tune a task or grader to a model's answer; fix a task only when the
  task itself is wrong, and record why in its `notes`.
