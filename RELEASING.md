# Releasing documentdriver

A release is built locally by `make release` (the tool
`crates/release`) and published by the owner: the wheels with
`make publish`, which uploads to PyPI with a token the owner gives it.
Nothing uploads, tags remotely or pushes on its own: there is no hosted
CI.

## What a release contains

`make release VERSION=x.y.z` writes into `dist/` (gitignored):

| File | What |
| --- | --- |
| `documentdriver-<version>-<platform>` | The program, for `linux-amd64`, `linux-arm64`, `linux-amd64-musl`, `linux-arm64-musl` and `darwin-arm64`: built from the Rust sources by `tools/rust-release.sh`. The first two use the system's glibc, 2.17 or later; the musl ones are static and run on any Linux, Alpine and empty images too. Each has the version stamped into `--version` |
| `docx-<version>-<platform>`, `pptx-…`, `xlsx-…`, `vsdx-…` | The same program with one format, named after it (`docx read in.docx`), for the same five platforms. They are downloads only: no wheel or npm package carries them |
| `documentdriver-<pep440>-py3-none-<tag>.whl` | One Python wheel per platform carrying that platform's `documentdriver` in its scripts directory (`documentdriver-<pep440>.data/scripts/documentdriver`), which pip, `uv tool install` and `uvx` install as the `documentdriver` command. There are four for Linux, of which pip takes the right one: `manylinux2014_x86_64` and `manylinux2014_aarch64` with the glibc programs, `musllinux_1_1_x86_64` and `musllinux_1_1_aarch64` with the static ones; the Mac's is `macosx_11_0_arm64`. The `WHEEL` file lists one `Tag:` line per expanded tag, in a fixed order |
| `documentdriver-<version>.tgz`, `documentdriver-<platform>-<arch>-<version>.tgz`, `documentdriver-wasm-<version>.tgz` | The npm packages: the JavaScript SDK `documentdriver`; the program for `linux-x64`, `linux-arm64`, `linux-x64-musl`, `linux-arm64-musl` and `darwin-arm64` as `@documentdriver/<platform>-<arch>`; and its WebAssembly build, `@documentdriver/wasm` (`tools/build-wasm.sh`), which carries the fonts of Visio pages as files. All have the release's version as given |
| `SHA256SUMS` | The SHA-256 of every file above, in `sha256sum -c` format |

Every wheel and npm package carries the licence of this repository, those
of the fonts and the notices of what a Rust build contains
(`packaging/licenses`). `crates/release` refuses to build or check a release
when a crate in `Cargo.lock` or the pinned compiler has none:
`tools/licenses.sh` writes them.

The wheel's import package (`packaging/python/documentdriver`, standard
library only, Python 3.8 and later) is a typed SDK over the program.
`documentdriver.docx`, `pptx`, `vsdx` and `xlsx` each have a `Document`
(`open`, `save`, and one method per command), a `Plan` (one method per
operation) and, where the format has it, `create`; `documentdriver.errors`
has one `EngineError` subclass per error code, and `py.typed` marks the
package as typed. These modules are generated from the program's tables
(`crates/sdkgen`), so a wheel's SDK has exactly the commands and
operations of its program; `docs/python-sdk-design.md` describes it.
Below it is the low-level API:

- `documentdriver.run(tool, args, files=None, *, stdin=None, output=None,
  parse=True, raw=False, timeout=60)` runs one command in a new private
  directory and returns `Run(result, output)`. `parse=False` gives the
  result as text (svg, xml, help) and `raw=True` as the stdout bytes, for
  `docx xml` of a part stored in another encoding than UTF-8. `files` (`{name: bytes}`) are written
  there first and `args` name them; `stdin` (str, bytes, or a dict or
  list sent as JSON) feeds a `-` argument; `output` names the `-o` file
  whose bytes come back. `tool` is a format (`"docx"`), checked against
  the four, and the program is then told that format whatever the file
  is. `run(None, args, …)` leaves it out: the program takes the format
  from the document, which comes first after the command, and the
  result's `format` says which it was. The program runs from argv with an empty
  environment, stdout and stderr go to files (capped at 64 MiB and
  1 MiB), and past `timeout` it is killed. Exit 1 or 2 with the
  contract's errors object raises `EngineError` (a `ValueError` with
  `errors`, `exit_code`, `code` and `path`); anything else the contract
  does not allow raises `RuntimeError`. It knows the contract's streams
  and exit codes, not its commands or operations: those are the SDK's,
  and in `help`.
- Installing the wheel puts the program on PATH as `documentdriver`
  (since 0.4.2; before, it was only inside the package), and
  `python -m documentdriver` runs it.
- `documentdriver.binary()` returns the program's path after checking it
  against the SHA-256 recorded at build time (it raises `RuntimeError` on
  a mismatch); `documentdriver.command("docx")` is `[path, "docx"]`, the
  start of an argv; and `documentdriver.names()` lists the formats.

Earlier releases carried four programs in the wheel, and four files per
platform, named `docx`, `pptx`, `xlsx` and `vsdx`. Those commands no
longer exist: `docx read f` is `documentdriver docx read f`, and
`binary("docx")`, now a `ValueError`, is `command("docx")`. Calls of
`run("docx", …)` keep their arguments; every result gains `"format"` as
its first key. Two docx results changed shape in the same release:
`find` gives a match's `selectable_text` only when it differs from its
`text` (read it as `match.get("selectable_text", match["text"])`; it can
be empty), and `read` gives `selections.paragraphs` as `[address, text]`
pairs instead of objects with `at` and `selectable_text`. The release note of the first version with one
program says so.

`packaging/python/smoke.py` (`make release-smoke`) checks the SDK and the
low-level API on the installed wheel.

Versions are `MAJOR.MINOR.PATCH`, optionally with one pre-release label.
The program reports the version as given; the wheel uses its PEP 440
spelling:

| `VERSION` | `--version` | wheel |
| --- | --- | --- |
| `0.1.0` | `0.1.0` | `0.1.0` |
| `0.1.0-dev`, `0.1.0-dev3` | as given | `0.1.0.dev0`, `0.1.0.dev3` |
| `0.1.0-a1`, `-b1`, `-rc1` | as given | `0.1.0a1`, `0.1.0b1`, `0.1.0rc1` |

A plain `make build` reports `0.0.0`.

Everything is reproducible: two releases of one commit give byte-identical files, so identical `SHA256SUMS`. The
programs are built by the compiler `rust-toolchain.toml` pins, with this
machine's paths and compiler settings kept out; the wheels are zips with
sorted entries, one fixed time and fixed modes.

A release needs `rustup` and a Mac: only Apple's linker makes the macOS program. Elsewhere
`make release` stops at once. To put a release together from programs built
on several machines, run `tools/rust-release.sh VERSION DIR TARGET...` on
each, collect the files in one directory, and run
`cargo run --release -p release -- -version VERSION -out dist -programs DIR`.

### On the owner's Mac

Once: [rustup](https://rustup.rs), Go, uv and Node 20 or later. The compiler installs itself, and `make release` adds the targets it
builds for. `make ci`, whose pass `make ship` needs, uses one of them: run
`rustup target add wasm32-wasip1` in the checkout. Then, for each release, in a
clean checkout of `main`:

```sh
make release VERSION=0.6.0         # builds all six programs, packs and checks them
make release-check VERSION=0.6.0   # does it twice more and compares
make release-smoke VERSION=0.6.0   # installs and runs this Mac's wheel
make jssdk-smoke VERSION=0.6.0     # and the npm packages
```

0.5.0 was made from two machines: the Linux programs and the WebAssembly build
came from Linux, the macOS programs from the Mac, which packed them all with
`-programs`, as above. `make release`, which builds everything on the Mac, has
not made a published release yet.

## Before the first release from Rust

What Linux without Office cannot check. Not all of it has been run with
the Rust release tool. `VERSION` is the release's, for example `1.0.0`.

1. On the Mac, set up as [above](#on-the-owners-mac), in a clean checkout
   of `main`: `make release VERSION=1.0.0`. If a Linux
   program does not build there, build it on Linux with
   `tools/rust-release.sh VERSION DIR TARGET...` and pack with `-programs`.
   `make release-check` and `make ship` would then stop at the same build,
   so take the remaining steps one by one.
2. `make release-check VERSION=1.0.0`: two clean builds give the same
   `SHA256SUMS`.
3. `make release-smoke VERSION=1.0.0` and `make jssdk-smoke VERSION=1.0.0`:
   the Mac's wheel and npm packages install and run.
4. `make conformance`, on any machine with `uv` and `dotnet` (SDK 10 or
   later). Plans on corpus documents are left out where the corpus is not
   there: `eval/corpus/fetch.sh` and `eval/corpus/fetch-docx.sh` fetch it, and
   `DOCX_CORPUS` names the second.
5. Office opens the outputs without a repair prompt. Make some with the
   new program first, then:

   ```sh
   make powerpoint-smoke DIR=<directory of decks>
   make word-smoke SOURCE=<in.docx> OUT="<out.docx> ..."
   make excel-smoke SOURCE=<in.xlsx> OUT="<out.xlsx> ..."
   ```

   They force-quit the app: save open work and quit it first. Nothing here
   checks Visio.
6. Accounts: a PyPI and a TestPyPI token ([below](#publishing-to-pypi)), the
   npm name `documentdriver` and scope `@documentdriver` (check that both can
   be had). The plain programs go to [GitHub Releases](#publishing-to-github-releases).
7. Rehearse on TestPyPI with a pre-release version, which is then used up
   there: `make release VERSION=1.0.0-rc1`, then
   `UV_PUBLISH_TOKEN=<testpypi token> make publish VERSION=1.0.0-rc1 PYPI=testpypi`.
8. `UV_PUBLISH_TOKEN=<pypi token> make ship VERSION=1.0.0`. It publishes, tags
   and pushes `main`. Then, by hand, what it leaves out: `make jssdk-smoke
   VERSION=1.0.0` and the npm packages ([below](#publishing-to-npm)), and the
   plain programs with `SHA256SUMS`
   ([below](#publishing-to-github-releases)).

## Cutting a release

The short way, on a clean `main` with everything for the release merged:

```sh
UV_PUBLISH_TOKEN=<pypi token> make ship VERSION=0.2.1
```

`make ship` needs a recorded pass of `make ci` for this tree, from here or
from `make ci-sprite` (a Linux Sprite), and stops without one. Then it runs
the steps below in order: `release-check`, `release`, `release-smoke`, the
tag, `make publish` and `git push origin main v0.2.1`. If it stops
partway, fix the cause and run the same command again: a tag already at
HEAD is kept and wheels already on PyPI are skipped. It does not run
`jssdk-smoke`, publish to npm or upload the raw binaries to GitHub Releases
(step 4).

The steps one by one:

1. Merge everything for the release to `main`. Run `make scaling` there, alone
   on an idle machine: `make ci` does not judge time. Then run `make ci`, or `make ci-sprite`. It
   includes `make pysdk`: the SDK's tests under Python 3.8 and the newest
   Python uv has, and `mypy --strict`.
2. Build and check, from a clean checkout of the commit:

   ```sh
   make release VERSION=0.1.0         # build dist/, then check it
   make release-check VERSION=0.1.0   # two clean builds from git archive HEAD: SHA256SUMS identical
   make release-smoke VERSION=0.1.0   # pip-install this machine's wheel into a fresh venv (uv), run binary()
   make jssdk-smoke VERSION=0.1.0     # npm-install the packed npm packages, offline, and run both engines
   ```

   `make release` checks what it wrote: every digest in `SHA256SUMS`, each
   wheel's `RECORD` (every entry's hash and size, nothing missing or
   extra), its import package (`py.typed` and every generated module, and
   nothing but Python files), the `WHEEL` tag, the recorded digests, and `--version` and every
   format's `help` of the program for this machine, raw and unpacked from
   its wheel.
   `cargo run --release -p release -- -version 0.1.0 -check` repeats the check alone.
3. Tag the commit locally: `git tag -a v0.1.0 -m "documentdriver 0.1.0"`.
4. Publish (the owner's call; nothing runs it automatically):
   - the wheels to PyPI with `make publish` (below);
   - the binaries and `SHA256SUMS` to GitHub Releases (below), after step 5.

   Publish the files exactly as built: a rebuild of the same commit gives
   the same bytes only with the same Rust toolchain (`rust-toolchain.toml`).
5. Push the tag: `git push origin v0.1.0`.

## Publishing to GitHub Releases

By hand, by the owner, once the tag is pushed. The twenty plain programs for Linux (`documentdriver`
and the four of one format, each for four platforms; the Mac's are in its wheel) and `SHA256SUMS` go up exactly as built, as a draft first:

```sh
v=0.1.0
(cd dist && sha256sum -c SHA256SUMS)
gh release create "v$v" --repo jhnoel/documentdriver --verify-tag --draft \
  --title "documentdriver $v" --notes "Verify a download with SHA256SUMS." \
  dist/{documentdriver,docx,pptx,xlsx,vsdx}-$v-linux-* dist/SHA256SUMS
```

Read the draft on GitHub, then publish it:

```sh
gh release edit "v$v" --repo jhnoel/documentdriver --draft=false
```

Each file is then at
`https://github.com/jhnoel/documentdriver/releases/download/v<version>/<file>`.
GitHub adds the source of the tag by itself. A release is public: upload
nothing but these 21 files, and never replace one, as consumers pin digests.

## Publishing to npm

By hand, by the owner: no target does it, and `make ship` leaves it out.
The packages need the npm names `documentdriver` and the scope
`@documentdriver`. Publish the packages `documentdriver` depends on
first, then it, each as built. The paths begin with `./`: npm takes
`dist/<file>` for a repository on GitHub.

```sh
npm login
for p in linux-x64 linux-arm64 linux-x64-musl linux-arm64-musl darwin-arm64 wasm; do
  npm publish --access public ./dist/documentdriver-$p-0.1.0.tgz
done
npm publish --access public ./dist/documentdriver-0.1.0.tgz
```

Give a pre-release `--tag next`, or `npm install documentdriver` would get it.

## Publishing to PyPI

`make publish VERSION=x.y.z [PYPI=pypi|testpypi] [PUBLISH_DRY_RUN=1]`
uploads the five wheels in `dist/` with `uv publish`. It re-runs the
`-check` of step 2 first, wants exactly five wheels for the version,
and for `PYPI=pypi` (the default) also a clean tree with HEAD tagged
`vVERSION`. `--check-url` makes a rerun after a partial upload skip the
files already there with the same hash. Only the wheels go to PyPI.

One-time setup:

1. Create accounts on [PyPI](https://pypi.org) and
   [TestPyPI](https://test.pypi.org) (separate sites, separate
   accounts), with two-factor authentication.
2. Where the `documentdriver` project does not exist yet, the first upload
   creates it, so that token has to be account-scoped. After that, replace it with a token
   scoped to the `documentdriver` project (Account settings, API tokens)
   and delete the account-wide one.
3. Keep each token in your password manager. Never put one in the
   repository, a Makefile, `~/.pypirc` or a shell profile. Give it to a
   single command:

   ```sh
   UV_PUBLISH_TOKEN=<testpypi token> make publish VERSION=0.2.0-rc1 PYPI=testpypi
   ```

Each release:

1. Rehearse on TestPyPI with a pre-release version (TestPyPI, like PyPI,
   never accepts the same file name twice, so a rehearsal burns that
   version there), and install from it in a fresh venv:

   ```sh
   d="$(mktemp -d)" && uv venv --seed "$d/venv"
   "$d/venv/bin/python" -m pip install --index-url https://test.pypi.org/simple/ documentdriver==0.2.0rc1
   "$d/venv/bin/python" -c 'import documentdriver as d; print(d.run("docx", ["--version"]).result)'
   ```

2. Cut the real release (steps 1 to 3 above), then
   `UV_PUBLISH_TOKEN=<pypi token> make publish VERSION=0.2.0`.
3. A version on PyPI is permanent: it can be yanked but its files are
   never replaced. A broken release is fixed by the next patch version.

`PUBLISH_DRY_RUN=1` runs everything except the upload and needs no token.

The repository has no hosted CI, so publishing uses an API token, not
PyPI's trusted publishing (which needs a CI identity such as GitHub
Actions).

## Pinning a release as a consumer

### In a Docker build: download and verify

Fetch the binary for the platform and check it against a digest pinned in
the script, copied from the release's `SHA256SUMS`:

```sh
#!/usr/bin/env bash
set -euo pipefail
version=0.1.0
base="https://github.com/jhnoel/documentdriver/releases/download/v$version"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)  platform=linux-amd64-musl; sha=<documentdriver-$version-linux-amd64-musl digest from SHA256SUMS> ;;
  Linux-aarch64) platform=linux-arm64-musl; sha=<documentdriver-$version-linux-arm64-musl digest> ;;
  Darwin-arm64)  platform=darwin-arm64;     sha=<documentdriver-$version-darwin-arm64 digest> ;;
  *) echo 'Unsupported documentdriver platform' >&2; exit 1 ;;
esac
file="documentdriver-$version-$platform"
curl --fail --location --retry 3 "$base/$file" -o "$file.part"
actual=$( (command -v sha256sum >/dev/null && sha256sum "$file.part" || shasum -a 256 "$file.part") | cut -d ' ' -f 1)
if [[ "$actual" != "$sha" ]]; then
  echo "documentdriver SHA-256 mismatch: expected $sha, got $actual" >&2
  exit 1
fi
chmod +x "$file.part" && mv "$file.part" documentdriver
```

Pinning the digest in the script (not fetching `SHA256SUMS` next to the
binary) means a replaced file on the host fails the build. To check a
directory of downloads against the release's list instead, run
`sha256sum -c --ignore-missing SHA256SUMS` (macOS:
`shasum -a 256 -c --ignore-missing SHA256SUMS`). In a Dockerfile, run the
script in a build stage and copy the verified binary into the image. The
`-musl` programs are static, so any base image works (also `scratch` or
Alpine). `linux-amd64` and `linux-arm64` are smaller but need the image's
glibc, 2.17 or later, and `libgcc_s.so.1`.

### Open WebUI tools (Python): `requirements:`

Stock Open WebUI images pip-install a tool's `requirements:` line, so pin
the exact version in the tool's frontmatter; pip picks the wheel for the
image's platform:

```python
"""
title: Word documents
requirements: documentdriver==0.2.0
"""
import documentdriver

def read_docx(data: bytes) -> dict:
    result, _ = documentdriver.run("docx", ["read", "in.docx"], {"in.docx": data})
    return result

def apply_docx(data: bytes, plan: dict) -> bytes:
    _, out = documentdriver.run("docx", ["apply", "in.docx", "-", "-o", "out.docx"],
                                {"in.docx": data}, stdin=plan, output="out.docx")
    return out if out is not None else data  # a no-op plan writes nothing
```

`binary()` hashes the binary on its first call in a process and raises if
it is not the one the wheel recorded. To pin the files as well as the
version, use a requirements file with hashes
(`documentdriver==0.1.0 --hash=sha256:<wheel digest from SHA256SUMS>`, one
`--hash` per platform wheel) and `pip install --require-hashes`.

The linux wheels are tagged `manylinux2014` (glibc 2.17 or later) and
`musllinux_1_1` (musl) for both `x86_64` and `aarch64`, and the darwin wheel
`macosx_11_0` (arm64): pip on a musl system (Alpine) picks the musl one. Of
the plain files, take a `-musl` one for an image without glibc.
