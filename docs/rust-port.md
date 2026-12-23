# Rust port: rules

The Go tree (`internal/`, `cmd/`) is the reference; `crates/` is its port.
Observable behaviour is identical: JSON, messages, exit codes, help text,
and output files byte for byte (the DEFLATE writer is a port of Go's).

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
media can take longer than in Go. Do not add a crate to get around it.

## Layout

- Go package `internal/a/b` is crate `a_b` in `crates/a_b` (`internal/ooxml/tree`
  -> `ooxml_tree`, `internal/docx/ops` -> `docx_ops`); `cmd/documentdriver` is `documentdriver`.
- Go file `x.go` is `src/x.rs`. `lib.rs` declares each `mod x;` and
  `pub use x::*;`, so every item is at the crate root, as in Go. Inside a
  crate, files start with `use crate::*;`.
- Items are `pub` when Go exports them and `pub(crate)` otherwise; fields likewise.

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

## Porting a file

Fill the `todo!()` bodies generated from the Go file; keep the doc
comments. You may correct a generated signature in a file you own when it
cannot express the Go behaviour; then fix every caller already ported
(`grep -rn` in `crates/`). Keep changes to files you do not own to that.
Write natural Rust inside bodies (`?`, `match`, iterators), but do not
restructure logic, reorder checks or "fix" Go behaviour. Port the leaf
unit tests that pin tricky behaviour; whole-document behaviour is covered
by the recorded parity cases (`crates/parity`).

A path held as a string may stand for one that is not UTF-8. Every call of
the file system takes it through `gostd::os::path`, and a path or variable
from the system becomes a string through `gostd::os::text`.

## Known differences

- When the reader of its output goes away, the program ends with exit code
  141, which is what a shell reports for a program ended by SIGPIPE.

## What only the Rust program has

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
- A crash or security weakness found in the released Go program is
  reported to the maintainer privately, not in a commit message, comment
  or public case, until they decide how to publish it.
