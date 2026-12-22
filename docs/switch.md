# From the Go program to the Rust one

The program that is built, tested and released is the Rust one (`crates/`).
The Go program (`cmd/`, `internal/`) stays in the repository as the
reference it is compared with. It is no longer shipped.

## For users

Nothing in the contract changes: the same commands, plans, results,
errors, exit codes and output bytes. `docs/rust-port.md` (Known
differences) lists the three exceptions. The packages keep their names
and what they need, and carry the licences of what they contain. Hashing
large media is slower (about 0.35 s for each 100 MB).

## For the maintainer

Install once on the Mac:

```sh
xcode-select --install     # Apple's linker, if it is not there
# rustup from https://rustup.rs; it installs the compiler that
# rust-toolchain.toml pins by itself
rustup target add wasm32-wasip1 x86_64-unknown-linux-musl aarch64-unknown-linux-musl
make hooks                 # the git hooks, once per clone
```

Go, Node 20 or later and `uv` are needed as before: the release tool and
the generators are still Go.

| Command | What |
| --- | --- |
| `make build`, `make install` | `bin/documentdriver`; the program on `PATH` |
| `make check` | the quick gate |
| `make ci` | the whole gate; `git push` needs its pass |
| `make parity`, `make fuzz` | compare the Go and the Rust program |
| `make go-check` | every check of the Go side |
| `make release`, `make ship` | as before, but on a Mac only (`RELEASING.md`, On the owner's Mac) |

A pass of `make ci` recorded before the switch does not count.

## Going back

```sh
git restore --source=aa121652 --staged --worktree -- Makefile .githooks AGENTS.md RELEASING.md tools packaging
```

and commit. `aa121652` is the last commit before the Rust port. The
Makefile, hooks, release tool and packages are then those of the Go
program, whose sources have not changed; `crates/` stays, unused. Work
done since in the named files is undone too, so look at the diff first. Releases
already published stay as they are; publish the next version from Go.
