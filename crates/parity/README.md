# parity

Replays recorded `documentdriver` command lines against a binary and
compares everything a caller can observe: stdout, stderr, the exit code and
the bytes of every file written. The expected values are the program's own,
recorded after someone read them: a case holds a behaviour, it does not say
that it is right. No dependencies.

## The committed cases

`crates/parity/cases` is a small set covering every command, operation and
flag. `cargo test -p parity` replays it against the `documentdriver` built in
the same target directory and profile, and skips with a message when there is
none:

    cargo build -p documentdriver && cargo test -p parity

`PARITY_BIN=<path>` tests another binary. These cases keep only the hash of
each written file, so a mismatch there says that it differs, not where.

## Recording

A new case, from a directory that holds the files the command line names:

    cargo build --release -p documentdriver -p parity
    target/release/parity --bin target/release/documentdriver --cases crates/parity/cases \
      --record --files <dir> -- docx apply in.docx plan.json -o out.docx --clock 2000-01-01T00:00:00Z

It prints the case's id and what the program answered. It runs the command
twice and refuses one that does not repeat: an `apply` or `create` that makes
ids or dates needs `--seed` or `--clock`. `--stdin <file>` feeds a file.

After a change of behaviour, `make parity` lists the cases that differ. When
every difference is meant, record those again:

    target/release/parity --bin target/release/documentdriver --cases crates/parity/cases \
      --update --filter <id>

`--filter` is required, takes what it takes below and may be repeated.
`--update` shows the old and the new answer of each; read them all before
committing. Contents no case uses any more are removed.

## Replaying

    cargo build --release -p parity
    target/release/parity --bin target/release/documentdriver --cases crates/parity/cases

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
created or changed), `ops` and `soffice`. An empty argument is `arg` alone.
Values escape `\\`, `\n`, `\r`, `\t` and, at their end, a space as `\s`, so
that no line ends in white space. Content is in `blobs/<first two digits>/<sha256>`. A case runs in an
empty directory holding its inputs, with a fixed environment in which
LibreOffice is out of reach unless the case says `soffice`. In the streams the
working directory reads `{WORK}` and the temporary one `{TMP}`.

The id of a case is any 12 hex digits not in use.
