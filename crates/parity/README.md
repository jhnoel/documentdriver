# parity

Replays recorded `documentdriver` command lines against a binary and
compares everything a caller can observe: stdout, stderr, the exit code and
the bytes of every file written. The expected values come from the Go
program. No dependencies.

## The committed cases

`crates/parity/cases` is a small set covering every command, operation and
flag. `cargo test -p parity` replays it against the `documentdriver` built in
the same target directory and profile, and skips with a message when there is
none:

    cargo build -p documentdriver && cargo test -p parity

`PARITY_BIN=<path>` tests another binary. These cases keep only the hash of
each written file, so a mismatch there says that it differs, not where; the
full set does.

## The full set

    tools/parityrec/record.sh <outdir> [docx|pptx|xlsx|vsdx|engine]...

records it from a checkout (Go, `git`, `patch` and `tar`; about ten
minutes and ten thousand cases a format on four cores). It copies the tracked
files, adds recording hooks (`hooks.patch`, `_overlay/`), runs the Go tests of
the areas named, turns what they ran into command lines, makes up more
(every flag, help topic, operation rule and bad command line, damaged
packages), runs each twice with the Go binary, and drops the ones that do not
repeat. `engine` is the shared packages and the program's own command line.
`PARITY_WORK=<dir>` keeps the raw record for a later run; `JOBS` and `GO_P`
bound the parallelism. Keep `<outdir>` out of the repository. Cases that
crash the program or time out are written to `<outdir>-unusable`, never
to the set: treat them as private reports, not as something to commit.

## Replaying

    cargo build --release -p parity
    target/release/parity --bin target/release/documentdriver --cases <outdir>

| option | meaning |
|---|---|
| `--filter text` | only cases whose id, command line or operations contain the text; repeat to narrow |
| `--limit N` | at most N cases, spread over the selection |
| `--shard i/n` | the i-th of n disjoint parts |
| `--jobs N` | cases at once (default: every core) |
| `--show K` | explain the first K failures (default 10) |
| `--skip id` | leave out one case; repeat for more |
| `--failed file` | write the failing ids to a file |
| `--list` | print the cases instead of running them |
| `--soffice` | also run the cases that start LibreOffice |
| `--extract id --to dir` | write one case's inputs and expected results to a directory, and print its command line |

It prints passes and totals per `<format>/<command>` and per operation, and
exits 1 when a case fails. For a package it names the member that
differs and shows the first differing bytes; when all content is equal, it
names the header field or says that the compressed bytes differ.

The WebAssembly build runs the committed cases too, through `wasm.mjs` in
Node: `tools/rust-check.sh wasm`.

Start narrow: `--filter docx/read --limit 200`, then
`--filter text.replace`. `render/` holds the commands that draw pictures.

## Format

`<format>/<command>/<id>/case` is text, one `key value` per line: `arg`
(one per argument), `in <sha256> <name>`, `dir <name>`, `stdin <sha256>`,
`exit`, `stdout <sha256>`, `stderr <sha256>`, `out <sha256> <name>` (a file
created or changed), `ops` and `soffice`. Values escape `\\`, `\n`, `\r` and
`\t`. Content is in `blobs/<first two digits>/<sha256>`. A case runs in an
empty directory holding its inputs, with a fixed environment in which
LibreOffice is out of reach unless the case says `soffice`. In the streams the
working directory reads `{WORK}` and the temporary one `{TMP}`.

To refresh the committed set, record everything, then in the scratch copy
`PARITY_WORK` names:

    paritycases -out <outdir> -subset crates/parity/cases

`-only <file>` adds just the cases the file names by id. To find those that
show a change of the Go program, replay the new record against a binary from
before it: `parity --bin <old> --cases <outdir> --failed <file>`.

## Cases the Go program does not have

`pptx create` exists only here, so the cases below `pptx/create`, that of
`pptx help create`, the help texts that name the command (`--help`,
`pptx --help`) and `pptx help html`, which says more here, are recorded
from this program, after reading what it wrote.
A refresh from Go must not replace them. To add one, write a `case` file by
hand in the format above, with `--clock` so that the deck's bytes repeat
(`--seed` is 0 without the flag), and put its contents in `blobs`; the id
is any 12 hex digits not in use.
