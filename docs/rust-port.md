# The crates and the Go program they came from

`crates/` was ported from a Go program (`cmd/`, `internal/`), which is no
longer in the tree (`docs/switch.md` says where it is in the history). This page says how the crates are laid out and named, and what in
them behaves as Go does because the recorded cases and written files hold
it so (the DEFLATE writer, for one, is a port of Go's).

## Dependencies

One external crate: `miniz_oxide` (with its only dependency, `adler2`),
which decompresses package members. Both forbid `unsafe` and have no
build script. `gostd` alone uses it; what else std lacks is ported in
`gostd`. The version is pinned exactly, `Cargo.lock` is committed, builds
use `--locked`, and `tools/deps.sh` fails on any package outside its
list, on a git source and on a build script. Adding a package is the
maintainer's decision, and counts everything it brings in.

No `unsafe`, without exception, tests included: every crate has
`#![forbid(unsafe_code)]`, and `tools/deps.sh` checks both. The
maintainer decided this knowing its one measured cost: the CPU's SHA-256
instructions cannot be reached from safe Rust, so hashing a file takes
about 0.35 s for each 100 MB, and commands on files of many megabytes of
media take that much longer. Do not add a crate to get around it.

## Layout

- Go package `internal/a/b` is crate `a_b` in `crates/a_b` (`internal/ooxml/tree`
  -> `ooxml_tree`, `internal/docx/ops` -> `docx_ops`); `cmd/documentdriver` is `documentdriver`.
- Go file `x.go` is `src/x.rs`. `lib.rs` declares each `mod x;` and
  `pub use x::*;`, so every item is at the crate root. Inside a
  crate, files start with `use crate::*;`.
- Items another crate uses are `pub`, others `pub(crate)`; fields likewise.

## Names

`FooBar` func -> `foo_bar`; types keep their name; constants and package
variables -> `UPPER_SNAKE` (variables that need building: `LazyLock` or,
when they hold `Rc`, `thread_local!` behind a function). Clash with a
keyword: append `_`. Unexported and exported names that collide after
conversion: the unexported one gets a trailing `_`.

## Types

| Go | Rust |
|---|---|
| `string` | param `&str`; field, result, element `String` |
| `[]T` | param `&[T]`; else `Vec<T>` (nil and empty are both empty; where Go distinguishes nil, `Option<Vec<T>>`) |
| `int`, `int64` | `i64` (cast at the index); others by width; `rune` -> `char` |
| `map[K]V` | `BTreeMap` for ordered keys, `HashMap` otherwise |
| `error` | `gostd::Error`; `error` result -> `Result<()>`, `(T, error)` -> `Result<T>` with `gostd::Result` |
| `(T, bool)` as "found" | `Option<T>` |
| `*cli.Error` result | `Option<cli::Error>`, or the `Err` of a `Result<T, cli::Error>` |
| `*tree.Node`, `*tree.Document` | `Node`, `Document`: `Copy` handles, compared and hashed by identity; nil is `Option` |
| other `*T`, shared (stored in other values) | `Rc<T>`; methods take `&self`; mutated fields are `Cell`/`RefCell` |
| other `*T`, only passed down | `&T` / `&mut T`, returned by value |
| interface | trait; param `&dyn Trait`, stored `Rc<dyn Trait>` |
| func | param `&mut dyn FnMut(..)` or `&dyn Fn(..)`; stored `Option<Rc<dyn Fn(..)>>` |
| struct with zero value | `#[derive(Default, Clone)]` |

Tree nodes and their sources live in process-lifetime arenas
(`&'static`): the program runs one command and exits, and Go's node handles
are stored everywhere. So names, raw text and undecoded values are
`&'static str`; decoded ones `Cow<'static, str>`. Transient nodes of
`scan` are reused, never leaked per element.

Never hold a `RefCell` borrow across a call that is not a std method:
clone out, or take a short borrow in one statement.

## Behaviour traps

- Go strings are bytes. Slicing at a non-boundary panics in Rust: work on
  `as_bytes()` whenever an index is not known to be a boundary.
- Integer overflow wraps in Go: use `wrapping_*` where input can reach it.
- `%q`, `%g`, `%v` of floats, `strconv.Quote`, `ParseFloat` errors: `gostd::strconv`/`fmt`, never `{:?}`.
- Go's `encoding/json` escapes `<`, `>`, `&` unless SetEscapeHTML(false), and U+2028/9 always. A nil slice or map without `omitempty` is `null`: use `Option<Vec<_>>` where one can reach output.
- Map iteration in Go is random; code that reaches output sorts first. `sort.Slice` is unstable, `slices.SortStableFunc` stable.
- `strings.ToLower/Title/Fields/TrimSpace`, `unicode.Is*`: `gostd::strings`/`unicode` where Unicode tables could differ from std.
- No panic on input. No recursion that untrusted depth can drive.

## Plan and result types

`crates/godrive/README.md` has the derives. Plan field types derive
`cli::Plan`; `trait Spec` has the supertrait `cli::PlanStruct`; inherent
`decode_plan`, `help_type` and `encode_plan` are picked up. Go types with
`encodeJSON` need `encode_plan`; Go types with `MarshalJSON` get a
hand-written `ToJson`.

## What only the history can make or check again

Commit `db990fbd` is the last that has each of these
(`git show db990fbd:<path>`); `docs/switch.md` says how to run them. Until
a crate does the same, what they made is kept by hand, and nothing notices
when it falls behind.

| What | Made or checked by | Its input, still here |
|---|---|---|
| `crates/ooxml_ctypes`: `provenance.json`, `src/table_gen.rs`; `tools/conformance/ctypes.json` | `tools/ctypesgen` | the corpora; `provenance.json` for the other two |
| `crates/ooxml_schema/src/*_table.rs` but `v_table.rs` | `internal/ooxml/schema/gen_schema.go` | `ZIP_URL` and `ZIP_SHA256` in `src/schema.rs` |
| `crates/ooxml_schema/src/v_table.rs`, `v_provenance.json` | `tools/vsdorder` | `make vsdx-schema`, the vsdx corpus |
| `crates/pptx_derive/src/presets_table.rs` | `internal/pptx/derive/gen_presets.go` | the address in its first lines |
| `crates/xlsx_formula/src/functions_table.rs` | `TestCorpusFunctionTable` in `internal/xlsx/formula` | the xlsx corpus |
| `docs/docx-plan.schema.json` (`docx help schema`), `docs/docx-plan.md` | `tools/schemagen` | the operation table, `crates/docx_ops` |
| `tools/conformance/docx/sources`, `tools/conformance/decks`, `testdata/docx`, `testdata/xlsx/experiments` | tests of `tools/conformance`, `internal/testdeck`, `internal/docx/read`, `internal/xlsx` | none: the files are the source now |
| the laws of docx, xlsx and vsdx on their corpora | `internal/{docx,xlsx,vsdx}/*/*corpus*_test.go` | the corpora |
| the architecture rules | `internal/archtest` | |
| the peak memory of `vsdx read` and `find` as processes | `tools/memgate` | |
| the grades of `eval/tasks` | `eval/cmd/pptxbench`, `eval/grade`, `eval/oracle` | `eval/tasks`, the pptx corpus |
| paired docx trials | `eval/cmd/docxbench` | |

The coverage report (`eval/coverage`) is not among them: `pptx_coverage`
writes and checks it.

## Writing in it

Natural Rust inside bodies (`?`, `match`, iterators). A change of what the
program writes or answers changes its recorded cases (`crates/parity`).

A path held as a string may stand for one that is not UTF-8. Every call of
the file system takes it through `gostd::os::path`, and a path or variable
from the system becomes a string through `gostd::os::text`.

## Where it differed from the Go program when that was frozen

- When the reader of its output goes away, the program ends with exit code
  141, which is what a shell reports for a program ended by SIGPIPE.

## What the Go program never had

- `pptx create` (`crates/pptx_create`, `crates/pptx_cli/src/create.rs`; `docs/design.md`, "pptx create"). Its golden parts are in `testdata/pptx/create`, its recorded cases are this program's own (`crates/parity/README.md`). The program's own help and the errors of `create` therefore name
  `pptx` too.
- The guide in `help <format>` and the text for every plan field in
  `help <op>`, with the members of its object, the values it takes and how
  many numbers a list has (`crates/*_cli/src/guide.rs`; also `skills/` and
  the SDKs' types), and the errors that quote those texts, such as the form of a
  colour.
- The usage line of `pptx render --help` writes the slide argument as
  `(<slideN> | --slide <slideN>)`.

## Public repository

Everything pushed is public and permanent. `tools/hygiene.sh` runs before
every push and must pass.

- Commits: one logical change each, that builds, with a message in the
  repository's style (`area: what changed`). No "wip" or "fix fix" history
  on a branch that will be merged: tidy your own unpushed commits first.
- Never commit credentials, email addresses, local or temporary paths,
  notes about sessions or agents, logs, scratch files or generated output.
- Commit no file over 1 MiB. Fixtures are authored here or derived from
  files already in the repository, never from a user's document.
- Code or tables taken from another project keep its licence and name
  their source.
- A crash or security weakness found in a released program is
  reported to the maintainer privately, not in a commit message, comment
  or public case, until they decide how to publish it.
