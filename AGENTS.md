# Agent notes

documentdriver ships one program, `documentdriver <format> <command>`, with
four formats on one OOXML engine: `pptx`, `docx`, `xlsx` and `vsdx`
(Visio). The same crate also builds a program for each format alone (`docx`,
features `single,docx`). The program is Rust, in `crates/`. The Go program it was ported
from is only in the history (`docs/switch.md`). Agents run the program on
documents they did not write, so every input is untrusted.

Read before changing anything:

- `docs/contract.md`: the agent contract every format follows (commands,
  plans, results, errors, addresses, HTML). It is signed off by the owner;
  a change to what an agent sees starts there.
- `docs/rust-port.md`: the layout, names, types and dependencies of the
  crates, and the behaviour traps.
- `docs/design.md`: the engine and every recorded decision (vsdx:
  `docs/vsdx-design.md`). It names packages of the Go program:
  `internal/a/b` is crate `a_b`. Decisions there override general advice here.

A rule marked **[enforced]** fails `make check`, `make ci` or a hook when
broken, and **[review]** is required but not automated. A [review] rule is
still a rule; when you automate one, change its mark.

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
  `git push`, or `make ci-sprite`, which runs it for HEAD on a Linux Sprite
  and records the pass here; the hook runs neither.
- `make check` before every commit: format, clippy, all tests,
  dependencies, the generated SDK files, and the tools that are still Go.
- `make ci` before merging to main **[enforced: `.githooks/pre-push`]**:
  `tools/ci.sh` runs every step of `tools/rust-check.sh` (its header lists
  them), both SDK suites and `go-tools`.
- A change of behaviour changes the program's recorded cases. Record them
  again with `parity --update`, which shows each difference: read them all.
  A new command, operation or flag gets a case of its own
  (`crates/parity/README.md`) **[review]**.
- Manual only: `make scaling` (time; before each release), `make fuzz` (a
  longer run of the `fuzz` step), `make corpus` (pptx laws on the corpus;
  `SHARD=i/n` splits it over machines), `make conformance`, and the Office
  smoke targets.
- `make conformance` is the OOXML conformance gate (ECMA-376 schemas,
  package integrity, Open XML SDK validator;
  `tools/conformance/README.md`) on the built program. It needs `uv` and
  `dotnet`, and fails on error kinds an output has that its input did not.
  Run it when a change can alter what an operation writes.
- Paths are repo-relative; never write an absolute home, temp or user path
  into a tracked file **[enforced: `tools/hygiene.sh`]**.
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
  (`tools/licenses.sh`) **[enforced: `crates/release`]**.
- What is still Go (`docs/switch.md` lists it): standard library only, no
  `require` in `go.mod`, gofmt, `go vet` and its tests **[enforced:
  `make go-tools`]**. Write no new Go: a new tool
  is a crate or a shell script **[review]**.

## Style

- rustfmt and clippy without a warning **[enforced]**. Allow a lint only at
  the item, with the reason; the workspace's exceptions are in
  `Cargo.toml`.
- The crates have the names and structure of the Go packages they came
  from (`docs/rust-port.md`). Follow that layout; you may restructure where
  it makes the Rust simpler, in a commit of its own.
- Never discard an error with `let _ =` without a comment saying why.
  Wrap with context.
- A doc comment on every function, exported or not, that says what it
  does: it is how the next agent finds it **[enforced for the comment, but
  not in tests: `functions_say_what_they_do`, whose list of older functions
  without one only gets shorter; review for what it says]**. Small files,
  one concern each.
- No global mutable state. No `todo!`, and no panic on input: a panic in a
  reader or operation is a bug, even on a malformed document.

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
- Every parser of untrusted input is a target of `crates/fuzz`, or reached
  by its targets that run the program **[review]**; `make ci` runs each for
  a moment **[enforced: `rust-check.sh fuzz`]**, `make fuzz` for longer.
  An answer with the code `internal` fails it too, for no input deserves
  one, and so does a refusal that wrote or changed a file.
  `crates/fuzz/src/known_faults.txt` lists those that wait for a fix; take
  the line out with the fix, add none.
  Report a crash, hang or memory blow-up to the maintainer privately; it is
  not committed until they decide.
- Nothing checks the crates for advisories: look `miniz_oxide` up at each
  release **[review]**.

## Performance and memory

Measure before and after; do not optimise by intuition.

- Cost is linear in the document. On an input of four times the units, an
  operation may need at most 5.5 times the peak memory (`make test`, on
  Linux) **[enforced: `laws::scales`]** and 8 times the time (`make scaling`,
  by hand, alone on an idle machine) **[review]**. Add a case for a new
  command or operation family. Budgets and numbers are in
  `docs/design.md` (Scaling and memory budget).
- Never build a list of a node's children, scan every relationship, or
  re-read a part inside a per-element or per-operation loop; walk the
  tree, keep a map, or reuse the read you have **[review]**.
- Read lazily and copy through: parse only the parts an operation needs;
  untouched zip members are copied compressed and untouched XML as
  original bytes.
- The program runs beside many parallel agents, so memory outranks a few
  percent of time. Do not hold more than one copy of a part's bytes.
- A change to the tokenizer, tree, OPC or an operation's hot path has
  before and after numbers in its commit message, from at least 10 runs.

## Architecture rules (all formats)

**[review]** where no mark says otherwise. A test named here is in
`crates/documentdriver/tests/sources.rs`: it reads the source of the crates
that ship, without their tests. It lists what may break its rule, with the
reason; an addition to a list says why.

- OOXML goes through `ooxml_tree`.
- Tree mutation only in `opc` and the edit core
  (`ooxml_edit`); a format's edit layer (`pptx_ops_edit`,
  `docx_edit`) mutates only through the core's `Handle` and
  unit placement. Inserts only in the core's `place.rs`, `unit.rs` and `structure.rs`,
  through schema-placed helpers that read the generated child order
  (`ensure`, `append_each`, `append_ext`, `replace_children`, `replace_run`,
  `slot_end`) or next to an existing sibling (`before`, `after`,
  `just_after`), and the structural verbs inside a handle's own content
  (`split_at`, `split_text`, `wrap`, `unwrap`, `rename`, `set_text`).
  The revision core (`docx_revise`) mutates only through region
  handles (`Range`, `Story`, `Part`), including the private, never-saved
  copies the HTML projection settles (`private`).
- Writes go through `plan` transactions, which verify the
  declared write set at commit: only `opc` and `plan`
  save a package; parts are added, deleted or replaced only by
  operations inside a transaction (`pptx_ops`). A format keeps
  its operations, plan schema, units and hazard kinds on top
  (`pptx_ops::Tx` wraps a `plan::Tx`).
- Never serialise a read model back into OOXML.
- A format's crates (`pptx_*`, `docx_*`, `xlsx_*`, `vsdx_*`) are used only
  inside the format and by the dev-only crates. `documentdriver` uses one of
  each, its commands: `<format>_cli`, whose `app(version)` the dispatcher
  runs. The shared engine (`opc`,
  `ooxml_*` including the edit core, `plan`,
  `ids`, `ascii`, `geom`, `casefold`, the link-target rule `linkurl`, the HTML front end `htmlx`, and the test-only law
  harness `laws`) never depends on a format, not even through
  another crate. `laws` is used only by tests. The shared
  agent surface `cli` (the dispatcher `cli::Program`, command grammar, errors object, exit
  codes, plan envelope and decoder, generated help) is part of the shared
  engine and imports no format. **[enforced: `crates_keep_their_layers`, on
  what each `Cargo.toml` names]**
- A command line shown to anyone (help, hint, message, a field's doc text)
  is built by `cli::spell(format, rest)` and always names the format; a
  usage message names the command in words ("xlsx read: …"). No string
  spells one out **[review]**.
- The format of a document comes from `opc::recognise` (its main part's
  content type in the generated table, `ooxml_ctypes::format_of`), never from its
  name, its part names or a root element **[review]**.
- Content and relationship types come from Office-authored files, never
  from memory: they are constants of `ooxml_ctypes`, and no other code
  spells one as a string literal **[enforced for the literals:
  `types_come_from_ctypes`]**. The table was generated from
  `crates/ooxml_ctypes/provenance.json`, which names the source file of
  every entry. There is no generator: add an entry to it, the table and
  `tools/conformance/ctypes.json` by hand.
- No second XML lexer or codec: tokens, entities and escapers only from
  `ooxml_xmlscan` (and in `ooxml_tree`, `ooxml_splice`, `htmlx` and
  `xlsx_formula`) **[review]**.
- JSON output only from `cli` **[enforced: `json_is_written_through_cli`]**.
- No copy of a function in another file: move it where both can use it
  **[review]**.
- Processes only from `soffice` (and the dev-only crates) **[enforced:
  `processes_start_in_soffice`]**.
- Zips are written only by `opc` **[review]**.

## Shared helpers

One capability, one helper: reach for the helper, never a second copy of
it. A name without a crate is in the crate of the one before it.

| Capability | Use | Never write |
|---|---|---|
| Understand an XML part | `ooxml_tree::scan` / `ooxml_tree::scan_string` + `ooxml_tree::NSStack` | a visitor-side namespace stack |
| Find byte spans in scanned XML | `ooxml_xmlscan::next`, `attrs`, `find_attr`, `element_end` | a tag lexer, a quote loop, `find("</x>")` |
| Attribute value span in a Scan visitor | `ooxml_tree::Node::attr_span` | re-scan of the start tag |
| Change attributes of a tag in bytes | `ooxml_xmlscan::edit_tag` | a tag renderer |
| Sub-node byte edits of a small element | `ooxml_xmlscan::apply` | a patch sorter |
| Whole-node edits of a large part | `ooxml_splice::Patch` + `ooxml_splice::Writer` | anything else |
| Decode / escape XML | `ooxml_xmlscan::decode_text`, `decode_attr`, `escape_text`, `escape_attr` (`escape_attr_minimal` keeps `>`) | a Replacer, an entity switch |
| UTF-16 parts | `Part::text`, `tree`, `original_string` in `opc` (`ooxml_xmlscan::decode_utf16` for loose bytes) | a parse of the part's bytes |
| XML names | `ooxml_xmlscan::valid_q_name`, `is_name_start` | a name table |
| `_xHHHH_` | `xlsx_sml::unescape_x`, `xlsx_sml::escape_x` | a hex4 |
| SpreadsheetML namespaces, main child | `xlsx_sml::NS_*`, `xlsx_sml::is_main`, `xlsx_sml::main_child` | a namespace literal |
| Workbook sheets, names, tables | `xlsx_sml::sheet_entries`, `resolve_sheet`, `defined_names`, `parse_table` | a reader of workbook.xml or a table part |
| Index and count attributes | `xlsx_sml::parse_index`, `xlsx_sml::is_true` | a `parse::<i64>()` of its own |
| A1 cell / area / range | `xlsx_formula::parse_cell`, `parse_area`, `parse_range`, `Range::normalized`, `bounds` | a second parser |
| Column letters | `xlsx_formula::column_name`, `append_column_name`, `column_index` | `b'A' + n % 26` |
| Sheet quoting, prefixes | `xlsx_formula::quote_sheet`, `xlsx_formula::sheet_prefix`, `needs_quote` | a second quoting |
| Unit ids | `xlsx_model::sheet_id`, `name_id`, `cell`, `area`, `parse_ref` | `"sheet:"+`, splitting on `!` |
| cols / mergeCells / CF-DV formulas | `xlsx_sheet::col_runs`, `xlsx_sheet::merges`, `xlsx_sheet::formula_texts` | a walker |
| Part name keys | `opc::part_key` | a lower-cased `"/" + name` |
| New zip bytes | `opc::build_zip` | a zip writer |
| JSON out | `cli::marshal`, `cli::write_json`, `cli::non_nil` | `gostd::json` in another crate |
| Op tables | `cli::OpIndex`, `cli::valid_alias` | a loop that looks an operation up |
| Enum decode, op help | `cli::decode_enum`, `cli::find_op_help` | a match on the values, a hand-written op help |
| LibreOffice | `soffice::find`, `soffice::run` | `Command::new`, a search of `PATH` |
| Office apps (tools) | `tools/internal/officeapp` | pgrep/pkill/open/osascript in a tool |
| Ids and clock | `ids::Source` | `gostd::rand`, `SystemTime::now`, `Instant::now` |
| Element sibling | tree sibling links, `docx_model::next_element`, `docx_model::prev_element` | a list of a node's children in a loop |
| ASCII case and classes | `ascii::lower`, `ascii::equal_fold`, `ascii::is_alpha` and friends | a second one |
| Case-insensitive find | `casefold::simple` (simple Unicode folding) | a fold table, `to_lowercase` on both sides |
| Points, affine maps, box/rotation/flips of a placed object, view number form | `geom::Pt`, `geom::Affine`, `geom::GeomBox`, `geom::decompose`, `geom::format_num` | a matrix type, a decompose, a two-decimal formatter |
| docx body blocks | `docx_model::find_sect_pr`, `docx_model::asset_url`, `docx_model::inside_p_pr` | a sectPr, asset or pPr walk in a reader |
| Map keys in sorted order | `BTreeMap` | a `HashMap` whose order reaches output |
| Content and relationship types | `ooxml_ctypes` constants | a type string |
| The main part of a package, its format | `opc::main_part`, `opc::recognise` | a walk over `_rels/.rels`, a guess from the extension |
| A command line in a text | `cli::spell` | "`docx help ops`" in a string |
| A command's JSON result | `write_result` (adds `format`) | `cli::write_json` of a struct with its own `format` |

Before writing a helper, search the repository for an existing one; if
the one you need is private or in a crate you may not edit, do not
copy it: stop that piece and report `NEEDS-EXPORT: <crate>::<name>: <why>`.

## Contract and correctness

- The agent surface is `docs/contract.md`, and every format reaches it
  through `cli`: a command is a `cli::Command`, a failure is a
  `cli::Error` or `cli::Errors` with one of the contract's codes and the
  path of what is wrong, and a plan is decoded by the `cli` decoder
  (duplicate keys, unknown fields and null are errors; every fault found
  without the document is reported together). Do not print to stderr, add
  a flag syntax or decode a plan another way **[review]**. `help ops` and
  `help <op>` are generated from the format's op table; never hand-write
  an operation list. The help of a command lists the keys of its result
  (`cli::ResultForm`), and they are those the program prints **[enforced:
  `crates/documentdriver/tests/result_keys.rs`, on the recorded cases]**.
- Keys are snake_case, converted from OOXML names by `cli::snake` only;
  addresses are shown in the form a plan takes them.
- Documents with defects (`docs/contract.md`, section 10): checks only stop
  the tool from introducing a nonconformity. A defect the input already had
  never blocks a read, an edit elsewhere or the save; a part or object that
  cannot be read is left out with a note; an operation refuses only when its
  own target is unreadable, at that operation (`unreadable_target`), never at
  save time. Add a
  test for this when you add a reader or a codec.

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
  format-neutral harness `laws` (`laws::Suite`); add a check
  outside it only for what it does not model.
- Values written to OOXML are validated against tables generated from the
  pinned ECMA-376 schemas (`ooxml_schema`, one table per
  vocabulary: pml, dml, wml, sml, shared); never hand-write enumerations or
  child orders. They have no generator now (`docs/rust-port.md`).
- Output must be deterministic given the same input and plan, except where
  the format requires fresh ids (e.g. `a16:creationId`) or a clock reading;
  those come from one injectable `ids::Source` (`guid()`, `now()`),
  carried by the transaction.
  Production default is crypto-random GUIDs and the real clock; `ids::Fixed`
  takes a seed and a clock. The hidden flags `documentdriver pptx apply --seed N --clock
  RFC3339` select it (either one; defaults seed 0, clock 2000-01-01T00:00:00Z)
  for the bench and for comparing two builds' output; flags, not env vars, and not
  part of the agent contract. Operations
  never make a random number or read the clock **[enforced:
  `random_bytes_come_from_ids`, `the_clock_is_read_in_ids`, in
  `sources.rs`]**, and what comes from a map reaches output in sorted key
  order **[enforced: `output_is_deterministic` in `opc` and the recorded
  cases]**.

## docx operations

- The operation table is `docx_ops::ops()`: the contract's 45
  operations, one entry each. There is one table.
- An operation lives in its own file, `run_<name>.rs` (`text.replace` is
  `run_text_replace.rs`): its spec, its table entry and its `run`. Do not
  edit another operation's file; shared helpers go in a file of their own
  **[review]**.
- Field names are the contract's (`at`, `as`, `select`, `with`, `html`,
  `to`); addresses are the types in `addresses.rs`. A rule's `path` and
  `example` are in the contract's grammar **[review]**.
- A changed plan field changes `docs/docx-plan.schema.json`, which
  `docx help schema` prints, and `docs/docx-plan.md`. They have no generator
  (`docs/rust-port.md`): edit both by hand **[review]**.
- docxdriver is not a reference: what an operation accepts, refuses and
  writes follows the contract. A change to what an operation writes passes
  `make conformance` and the laws **[review]**.

## pptx specifics

- Writes go through `pptx_ops`: operations get `Handle`s from
  the workspace resolver (which declares their write set), properties go
  through the codecs in `pptx_ops_prop` (the core's `Codec` and
  `Set`), and new elements only through `Handle::ensure` or the placed
  inserts: the core's (`append_each`, `replace_children`, ...) and the
  object-level wrappers in `pptx_ops_edit`'s `schema.rs` (`insert_object`, `move_object`,
  `duplicate_object`, `group_objects`, `ungroup`, `replace_paragraphs`).
  Code that orders children reads the generated schema table
  (`ooxml_schema`) through `child_order`; do not keep a copy.
- `pptx_ops` and everything it imports never depend on
  `pptx_model` (the read model) **[review]**.
- The coverage report (`eval/coverage`) is written again with
  `COVERAGE_UPDATE=1 cargo test -p pptx_coverage current` when its registry
  changes, which it does with every reader and codec **[enforced for the
  registry: the same test]**. Do not claim coverage a test does not prove.

## xlsx specifics

`xlsx` `read`, `find`, `apply` and `create` work (P1 Track A1 and P2):
every operation of `docs/contract.md` (its xlsx parts, merged from
`docs/xlsx-contract-draft.md`, which stays as the record of the
decisions) runs through `xlsx_apply` with the scoped integrity
gate. The design is `docs/design.md` (xlsx, and its "Write (P2)").

- Layering: operations (`xlsx_ops`, one `run_<name>.rs` each)
  are thin glue over pure kernels (strings and values in, strings, stats
  and errors out; no I/O, no sheet handle) and reach the workbook only
  through the xlsx edit layer (`xlsx_edit`), the only xlsx
  crate that splices a part. Structural reference adjustment is
  `xlsx_shift`, from a closed list (`help <op>`).
- Values: `range.set` `null` leaves a cell empty and `""` writes an
  empty string (owner decision); one switch point, `EMPTY_FROM_NULL`.
- Recalculation: the tool never computes a value. A save that changes a
  value, a formula or a sheet's structure sets `fullCalcOnLoad` and
  reports `stale_values`; the calcChain goes when a formula cell is
  added, removed or moved. `--recalc` asks LibreOffice headless
  (`DD_SOFFICE` or `PATH`, run through `soffice`, which kills
  its process group) for the values and splices only `<v>` and `t`.
  Tests that need it skip without it; never open Excel for them.
- Streaming rule: a worksheet's `sheetData` and `sharedStrings.xml` are
  never parsed into a tree. Read them with `ooxml_tree::scan` and write them
  as splices; small parts (workbook, styles, tables, drawings) use the
  tree and the edit core **[review]**.
- Splices (`ooxml_splice`): an edit to a large part is a
  `Patch` of ordered, non-overlapping whole-element span replacements over
  the part's original string, saved with `set_patch` and declared with
  `declare_spliced`; the check at commit refuses any change outside the
  declared spans.
- Names of the vocabulary only from `xlsx_sml`, `xlsx_model` and
  `xlsx_formula`: no namespace literal, no `"sheet:"` or `"name:"` prefix
  and no arithmetic on column letters elsewhere **[review]**.
- `make excel-smoke SOURCE=in.xlsx OUT="out.xlsx ..."`
  (`tools/excel-smoke`) force-quits Excel: the maintainer approves every
  run, and agents never launch it themselves.
- The corpus is `XLSX_CORPUS` (gitignored), fetched by `eval/corpus/fetch-xlsx.sh` at pinned commits.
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
  (semantic function search) before writing one; reports use
  `NEEDS-EXPORT` (see Shared helpers) and `NEEDS-DESIGN` (a row that
  cannot hold, or a line needed in a file the chunk does not own).
- Extension points follow the docx and xlsx op layout: one `run_<name>.rs`
  per operation; whether an operation is implemented is derived from that
  file, never from a flag in the table; tests iterate the table. Shared
  test fixtures come from the format's test helper module.
- Scaling cases use `laws::scales` and `laws::time_scales`; never
  hand-write a timing loop. Fly Sprites (dd-ci) are not valid for time
  verdicts: run `make scaling` on an idle Mac. Sprites are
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

- Trial agents get only the tool surface under test (`eval/cmd/agentbench`,
  no shell or file tools). They must never be able to read task
  specs, rubrics, graders, other trials or the repo.
- A trial that touched hidden files is a harness error, not a result.
  Never tune a task or grader to a model's answer; fix a task only when the
  task itself is wrong, and record why in its `notes`.
