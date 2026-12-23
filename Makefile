# The program is Rust (crates/). The Go program (cmd/, internal/) is
# deprecated and frozen; docs/switch.md says how to build and test it. The
# tool that packs a release and the evaluation harness are Go too.
.PHONY: build install fmt clippy test scaling check ci repro parity fuzz corpus freeze go-tools go-fmt norequire recipes pysdk pysdk-gen jssdk jssdk-gen jssdk-smoke release release-check release-smoke publish ship hooks powerpoint-smoke word-smoke excel-smoke conformance vsdx-schema vsdx-schema-check ooxml-strict-schema

# Go builds use no cgo.
export CGO_ENABLED := 0

TARGET = $(or $(CARGO_TARGET_DIR),target)

MYPY_VERSION = 2.5.0
BIN = $(CURDIR)/bin

build:
	cargo build --release --locked -p documentdriver
	@mkdir -p $(BIN) && install -m 755 "$(TARGET)/release/documentdriver" $(BIN)/documentdriver

# install puts the program where cargo puts programs (~/.cargo/bin).
install:
	cargo install --locked --path crates/documentdriver

fmt clippy test:
	tools/rust-check.sh $@

# check is the quick gate, for every commit.
check: recipes go-tools
	tools/rust-check.sh fmt clippy deps sdkgen test

# ci is the whole gate, before a merge to main and a push (tools/ci.sh).
ci:
	tools/ci.sh

# repro builds the committed HEAD twice, in two directories, and compares.
repro:
	tools/rust-check.sh repro

# scaling holds time to the size of the document (LAWS_TIME_VERDICT=1,
# one test at a time; crates/laws/src/scaling.rs). make test holds memory
# to it, on Linux. A debug build takes ten times as long.
SCALING_CRATES := $(shell grep -rl -w --include='*.rs' time_scales crates | grep -v '^crates/laws/' | cut -d/ -f2 | sort -u)

scaling:
	LAWS_TIME_VERDICT=1 cargo test --release --locked $(SCALING_CRATES:%=-p %) scaling -- --test-threads=1

# parity replays the recorded cases (crates/parity/README.md says how to
# record one).
parity:
	tools/rust-check.sh parity

# fuzz sends FUZZ_COUNT mutated inputs from FUZZ_SEED on to each parser, and
# half as many documents and plans to the program (crates/fuzz). make ci has
# a short run of it. A crash it finds is reported to the maintainer, not
# committed.
FUZZ_COUNT ?= 100000
FUZZ_SEED ?= 1

fuzz:
	FUZZ_COUNT=$(FUZZ_COUNT) FUZZ_SEED=$(FUZZ_SEED) tools/rust-check.sh fuzz

# corpus runs the pptx laws on the corpus decks, the one suite the crates
# have there. SHARD=i/n runs one shard.
SHARD ?=

corpus:
	@d="$${PPTX_CORPUS:-$$(go run ./tools/corpusdir)}"; \
	[ -f "$$d/manifest.jsonl" ] || { echo "corpus: no manifest.jsonl in $$d (set PPTX_CORPUS, or run eval/corpus/fetch.sh)"; exit 2; }; \
	PPTX_CORPUS="$$d" CORPUS_SHARD="$(SHARD)" cargo test --release --locked -p pptx_apply corpus -- --nocapture

# go-tools checks the Go that a release runs (tools/release).
go-tools: norequire go-fmt
	go vet ./tools/release
	go test ./tools/release

go-fmt:
	@out="$$(gofmt -l tools eval)"; if [ -n "$$out" ]; then echo "$$out"; exit 1; fi

# Standard library only: go.mod must not require any module.
norequire:
	@if grep -Eq '^[[:space:]]*require([[:space:](]|$$)' go.mod; then echo "go.mod has a require line; the module is stdlib only"; exit 1; fi

# freeze records the staged cmd/ and internal/ as the state the Go program is
# frozen in. docs/switch.md says when that may move.
freeze:
	for d in cmd internal; do t="$$(git write-tree --prefix=$$d/)" && echo "$$d $$t" || exit 1; done > tools/frozen-go.txt

# recipes syntax-checks the shell of these targets: make -n prints each
# recipe after make's own $ expansion, and bash -n parses it without
# running anything. A target whose recipe runs $(MAKE) cannot be listed:
# make -n would run it.
RECIPE_TARGETS = build install clippy ci repro scaling parity fuzz corpus go-tools go-fmt norequire pysdk jssdk release release-check release-smoke jssdk-smoke publish conformance
recipes:
	@for t in $(RECIPE_TARGETS); do \
		out=$$($(MAKE) -s -n --no-print-directory $$t) || { echo "make recipes: make -n $$t failed"; exit 1; }; \
		printf '%s\n' "$$out" | bash -n || { echo "make recipes: $$t: shell syntax error in its recipe"; exit 1; }; \
	done

# pysdk-gen regenerates the per-format modules of the Python SDK
# (packaging/python/documentdriver) from the command and operation tables
# (crates/sdkgen, which writes both SDKs and the skills). make check fails
# while they are stale.
pysdk-gen:
	cargo run --locked -p sdkgen

# pysdk tests the Python SDK from the checkout against the program built
# here: its unittest suite (packaging/python/tests) under Python 3.8, the
# oldest it supports, and under the newest installed Python that uv
# finds, and mypy --strict under the newest. mypy no longer targets 3.8,
# so the 3.8 run is what proves 3.8. The three run at once, each into its
# own log in bin/pysdk; every log is printed, and the target fails with
# the names of the parts that failed. Needs uv, and the network once
# (Python 3.8, mypy, and a newer Python when none from 3.10 on is
# installed). It writes only into the gitignored bin/: no bytecode, and
# mypy's cache is there too.
PYSDK_TESTS = python -m unittest discover -s packaging/python/tests -t packaging/python
PYSDK_LOGS = $(BIN)/pysdk

pysdk: build
	@command -v uv >/dev/null || { echo "uv is required (Python runs through uv run)"; exit 1; }
	@mkdir -p "$(PYSDK_LOGS)"
	@newest="$$(uv python list --only-installed | sed -nE 's/^cpython-(3\.[1-9][0-9]+\.[0-9]+)-.*/\1/p' | sort -t. -k2,2nr -k3,3nr | head -n 1)"; \
	newest="$${newest:->=3.10}"; \
	export PYTHONDONTWRITEBYTECODE=1 DOCUMENTDRIVER_BINARY="$(BIN)/documentdriver"; \
	PYTHONPATH=packaging/python uv run --no-project --python 3.8 $(PYSDK_TESTS) >"$(PYSDK_LOGS)/tests-3.8.log" 2>&1 & old=$$!; \
	PYTHONPATH=packaging/python uv run --no-project --python "$$newest" $(PYSDK_TESTS) >"$(PYSDK_LOGS)/tests-newest.log" 2>&1 & new=$$!; \
	MYPYPATH=packaging/python uv run --no-project --python "$$newest" --with mypy==$(MYPY_VERSION) mypy --strict --cache-dir "$(PYSDK_LOGS)/mypy-cache" \
		packaging/python/documentdriver packaging/python/tests/typed.py >"$(PYSDK_LOGS)/mypy.log" 2>&1 & types=$$!; \
	failed=""; \
	wait $$old || failed="$$failed tests-3.8"; \
	wait $$new || failed="$$failed tests-newest"; \
	wait $$types || failed="$$failed mypy"; \
	for part in tests-3.8 tests-newest mypy; do echo "--- pysdk $$part"; cat "$(PYSDK_LOGS)/$$part.log"; done; \
	if [ -n "$$failed" ]; then echo "make pysdk FAILED:$$failed"; exit 1; fi; \
	echo "make pysdk OK: Python 3.8, Python $$newest, mypy $(MYPY_VERSION)"

# jssdk-gen regenerates the per-format modules of the JavaScript SDK
# (packaging/js/documentdriver) from the command and operation tables
# (crates/sdkgen). make check fails while they are stale.
jssdk-gen: pysdk-gen

# jssdk tests the JavaScript SDK from the checkout: its tests
# (packaging/js/tests), each on the native program and on the
# WebAssembly build, both built here (the second from Rust, as it ships:
# tools/build-wasm.sh, which needs cargo), and embed.js in QuickJS compiled to
# WebAssembly (quickjs-wasi), and tsc over the package and the
# tests, which so also check the published types. Both parts run at
# once, each into its log in bin/jssdk. Needs Node 20 or later, and the
# network once for the pinned npm tools. It writes only into the
# gitignored bin/.
TYPESCRIPT_VERSION = 6.0.2
NODE_TYPES_VERSION = 22.19.1
QUICKJS_WASI_VERSION = 3.10.0
JSSDK = $(BIN)/jssdk

jssdk: build
	@command -v node >/dev/null && command -v npm >/dev/null || { echo "node and npm are required"; exit 1; }
	@mkdir -p "$(JSSDK)"
	tools/build-wasm.sh "$(JSSDK)/documentdriver.wasm"
	@[ "$$(cat "$(JSSDK)/tools" 2>/dev/null)" = "$(TYPESCRIPT_VERSION) $(NODE_TYPES_VERSION) $(QUICKJS_WASI_VERSION)" ] || { \
		npm install --silent --no-save --no-audit --no-fund --ignore-scripts --prefix "$(JSSDK)" typescript@$(TYPESCRIPT_VERSION) @types/node@$(NODE_TYPES_VERSION) quickjs-wasi@$(QUICKJS_WASI_VERSION) && \
		echo "$(TYPESCRIPT_VERSION) $(NODE_TYPES_VERSION) $(QUICKJS_WASI_VERSION)" >"$(JSSDK)/tools"; }
	@export DOCUMENTDRIVER_BINARY="$(BIN)/documentdriver" DOCUMENTDRIVER_WASM="$(JSSDK)/documentdriver.wasm"; \
	node --test --test-reporter=spec packaging/js/tests/*.test.js >"$(JSSDK)/tests.log" 2>&1 & tests=$$!; \
	{ "$(JSSDK)/node_modules/.bin/tsc" -p packaging/js && "$(JSSDK)/node_modules/.bin/tsc" -p packaging/js/tests; } >"$(JSSDK)/types.log" 2>&1 & types=$$!; \
	failed=""; \
	wait $$tests || failed="$$failed tests"; \
	wait $$types || failed="$$failed types"; \
	for part in tests types; do echo "--- jssdk $$part"; cat "$(JSSDK)/$$part.log"; done; \
	if [ -n "$$failed" ]; then echo "make jssdk FAILED:$$failed"; exit 1; fi; \
	echo "make jssdk OK: Node $$(node --version), TypeScript $(TYPESCRIPT_VERSION)"

# jssdk-smoke installs the npm packages of a built release from dist/
# into a fresh directory with npm, offline, and runs
# packaging/js/smoke.js there, on this machine's program and on the
# WebAssembly build. Needs Node.
# Usage: make jssdk-smoke VERSION=0.1.0
jssdk-smoke:
	@if [ -z "$(VERSION)" ]; then echo "usage: make jssdk-smoke VERSION=x.y.z"; exit 2; fi
	@set -e; out="$(CURDIR)/dist"; \
	[ -f "$$out/documentdriver-$(VERSION).tgz" ] || { echo "jssdk-smoke: no npm packages for $(VERSION) in dist/; run make release VERSION=$(VERSION) first"; exit 1; }; \
	d="$$(mktemp -d)"; trap 'rm -r "$$d"' EXIT; \
	platform="$$(node -p 'process.platform + "-" + process.arch')"; \
	cp packaging/js/smoke.js "$$d/smoke.js"; \
	cd "$$d"; echo '{ "private": true, "type": "module" }' >package.json; \
	npm install --silent --offline --no-audit --no-fund --omit=optional \
		"$$out/documentdriver-$$platform-$(VERSION).tgz" "$$out/documentdriver-wasm-$(VERSION).tgz" "$$out/documentdriver-$(VERSION).tgz"; \
	node smoke.js "$(VERSION)"

# release builds a release into dist/ (gitignored) with tools/release:
# the program for linux/amd64, linux/arm64 (each for glibc and musl) and
# darwin/arm64 as documentdriver-<VERSION>-<platform>, built from Rust by
# tools/rust-release.sh (VERSION stamped into --version; the macOS one
# needs a Mac), one documentdriver wheel per platform carrying
# it (packaging/python), and SHA256SUMS. It then checks what it wrote
# (digests, each wheel's RECORD, --version of this machine's binaries).
# It publishes nothing; RELEASING.md has the procedure.
# Usage: make release VERSION=0.1.0
VERSION ?=

release:
	@if [ -z "$(VERSION)" ]; then echo "usage: make release VERSION=x.y.z[-devN|-aN|-bN|-rcN]"; exit 2; fi
	go run ./tools/release -version $(VERSION) -out dist

# release-check is the release's reproducibility check: it runs the
# release twice from `git archive HEAD` in two clean directories (fresh
# build caches, different paths) and fails if the SHA256SUMS differ. Like
# repro, it checks committed work only. Manual (it cross-builds every
# target twice from cold caches), not part of ci.
# Usage: make release-check [VERSION=0.1.0-dev]
release-check:
	@set -e; v="$(or $(VERSION),0.1.0-dev)"; \
	a="$$(mktemp -d)"; b="$$(mktemp -d)"; trap 'rm -r "$$a" "$$b"' EXIT; \
	for d in "$$a" "$$b"; do \
		mkdir "$$d/src"; \
		git archive HEAD | tar -x -C "$$d/src"; \
		(cd "$$d/src" && GOCACHE="$$d/cache" go run ./tools/release -version "$$v" -out "$$d/dist"); \
	done; \
	cat "$$a/dist/SHA256SUMS"; \
	if ! cmp -s "$$a/dist/SHA256SUMS" "$$b/dist/SHA256SUMS"; then diff "$$a/dist/SHA256SUMS" "$$b/dist/SHA256SUMS"; echo "release-check: the two releases differ: not reproducible"; exit 1; fi; \
	echo "release-check: reproducible ($$v)"

# release-smoke installs this machine's wheel from dist/ with pip into a
# fresh venv (made by uv, seeded with pip, as Open WebUI installs a
# tool's requirements) and runs packaging/python/smoke.py there with uv
# run (python -I, so the source package beside it is not imported): every
# bundled binary runs and reports VERSION, run() returns results, outputs
# and the contract's errors, the SDK creates, reads, edits and renders
# documents, and the SHA-256 self-check refuses a mismatch;
# the program is the venv's documentdriver command and python -m
# documentdriver runs it; and uv tool install of the wheel puts the
# command on PATH. SMOKE_DIR is an empty directory
# for the venv (default: a temporary one, removed after). Needs uv.
# Usage: make release-smoke VERSION=0.1.0 [SMOKE_DIR=<empty dir>]
SMOKE_DIR ?=

release-smoke:
	@if [ -z "$(VERSION)" ]; then echo "usage: make release-smoke VERSION=x.y.z [SMOKE_DIR=<empty dir>]"; exit 2; fi
	@command -v uv >/dev/null || { echo "uv is required (Python runs through uv run)"; exit 1; }
	@set -e; \
	whl="$$(go run ./tools/release -version $(VERSION) -out dist -host-wheel)"; \
	[ -f "$$whl" ] || { echo "release-smoke: no $$whl; run make release VERSION=$(VERSION) first"; exit 1; }; \
	d="$(SMOKE_DIR)"; \
	if [ -z "$$d" ]; then d="$$(mktemp -d)"; trap 'rm -r "$$d"' EXIT; fi; \
	if [ -n "$$(ls -A "$$d" 2>/dev/null)" ]; then echo "release-smoke: $$d is not empty"; exit 1; fi; \
	py="$$(basename "$$whl" | cut -d- -f2)"; \
	uv venv --quiet --seed "$$d/venv"; \
	"$$d/venv/bin/python" -m pip install --quiet --no-index --no-deps "$$whl"; \
	uv run --no-project --python "$$d/venv/bin/python" python -I packaging/python/smoke.py "$(VERSION)" "$$py"; \
	UV_TOOL_DIR="$$d/tools" UV_TOOL_BIN_DIR="$$d/toolbin" uv tool install --quiet --offline --no-index "$$whl"; \
	"$$d/toolbin/documentdriver" --version | grep -q '"version":"$(VERSION)"' || { echo "release-smoke: uv tool install gave no documentdriver $(VERSION) command"; exit 1; }; \
	echo "ok uv tool install puts documentdriver $(VERSION) on PATH"

# publish uploads the wheels of a built and checked release from dist/
# to PyPI (PYPI=pypi, the default) or TestPyPI (PYPI=testpypi) with uv
# publish. It is the owner's step (RELEASING.md); nothing runs it
# automatically. The token comes from UV_PUBLISH_TOKEN in the environment
# (a PyPI API token scoped to the documentdriver project), never from a
# file in the repository. Before uploading it re-checks dist/ (go run
# ./tools/release -check: SHA256SUMS, every wheel's RECORD and tags), and
# for PyPI it also wants a clean tree with HEAD tagged vVERSION. Only the
# wheels go up: the raw binaries and SHA256SUMS belong to the download
# host. --check-url makes a rerun skip files already uploaded with the
# same hash. PUBLISH_DRY_RUN=1 passes uv publish --dry-run (no token).
# Usage: make publish VERSION=0.2.0 [PYPI=testpypi] [PUBLISH_DRY_RUN=1]
PYPI ?= pypi
PUBLISH_DRY_RUN ?=

publish:
	@if [ -z "$(VERSION)" ]; then echo "usage: make publish VERSION=x.y.z [PYPI=pypi|testpypi] [PUBLISH_DRY_RUN=1]"; exit 2; fi
	@command -v uv >/dev/null || { echo "uv is required (uv publish uploads the wheels)"; exit 1; }
	@set -e; \
	case "$(PYPI)" in \
		pypi) up=https://upload.pypi.org/legacy/; check=https://pypi.org/simple/ ;; \
		testpypi) up=https://test.pypi.org/legacy/; check=https://test.pypi.org/simple/ ;; \
		*) echo "publish: PYPI must be pypi or testpypi, not $(PYPI)"; exit 2 ;; \
	esac; \
	if [ "$(PYPI)" = pypi ]; then \
		[ -z "$$(git status --porcelain)" ] || { echo "publish: the tree is not clean; publish a committed, tagged release"; exit 1; }; \
		git tag --points-at HEAD | grep -qx 'v$(VERSION)' || { echo "publish: HEAD is not tagged v$(VERSION) (git tag -a v$(VERSION) -m 'documentdriver $(VERSION)')"; exit 1; }; \
	fi; \
	[ -n "$(PUBLISH_DRY_RUN)" ] || [ -n "$$UV_PUBLISH_TOKEN" ] || { echo "publish: set UV_PUBLISH_TOKEN to a $(PYPI) API token for documentdriver"; exit 1; }; \
	go run ./tools/release -version $(VERSION) -out dist -check; \
	py="$$(basename "$$(go run ./tools/release -version $(VERSION) -out dist -host-wheel)" | cut -d- -f2)"; \
	set -- dist/documentdriver-$$py-py3-none-*.whl; \
	{ [ "$$#" = 5 ] && [ -f "$$1" ]; } || { echo "publish: want 5 wheels for $$py in dist/, found: $$*"; exit 1; }; \
	echo "publish: $$* -> $(PYPI)"; \
	uv publish --trusted-publishing never --publish-url "$$up" --check-url "$$check" $(if $(PUBLISH_DRY_RUN),--dry-run) "$$@"

# ship cuts a release in one command, from a clean main: make ci (skipped
# when this tree already passed with these tools), release-check, release,
# release-smoke, the annotated tag vVERSION, publish to PyPI, and git
# push of main and the tag. A rerun after a failure picks up where it
# stopped: a tag already at HEAD is kept, uploaded files are skipped and
# the push is quick once ci passed. The token is UV_PUBLISH_TOKEN, as for
# publish. It publishes and pushes, so it is the owner's command.
# Usage: UV_PUBLISH_TOKEN=<pypi token> make ship VERSION=0.2.1
ship:
	@if [ -z "$(VERSION)" ]; then echo "usage: UV_PUBLISH_TOKEN=<token> make ship VERSION=x.y.z"; exit 2; fi
	@set -e; \
	[ -n "$$UV_PUBLISH_TOKEN" ] || { echo "ship: set UV_PUBLISH_TOKEN to a PyPI API token for documentdriver"; exit 1; }; \
	[ "$$(git rev-parse --abbrev-ref HEAD)" = main ] || { echo "ship: check out main (releases are cut from main)"; exit 1; }; \
	[ -z "$$(git status --porcelain)" ] || { echo "ship: the tree is not clean"; exit 1; }; \
	if t="$$(git rev-parse -q --verify 'refs/tags/v$(VERSION)^{commit}')"; then \
		[ "$$t" = "$$(git rev-parse HEAD)" ] || { echo "ship: v$(VERSION) already tags another commit ($$t)"; exit 1; }; \
	fi; \
	if tools/ci.sh passed HEAD; then \
		echo "ship: this tree already passed make ci"; \
	else \
		$(MAKE) --no-print-directory ci; \
	fi; \
	$(MAKE) --no-print-directory release-check VERSION=$(VERSION); \
	$(MAKE) --no-print-directory release VERSION=$(VERSION); \
	$(MAKE) --no-print-directory release-smoke VERSION=$(VERSION); \
	git rev-parse -q --verify 'refs/tags/v$(VERSION)' >/dev/null || git tag -a v$(VERSION) -m "documentdriver $(VERSION)"; \
	$(MAKE) --no-print-directory publish VERSION=$(VERSION) PYPI=pypi; \
	git push origin main v$(VERSION); \
	echo "ship: documentdriver $(VERSION) is on PyPI and v$(VERSION) is pushed"

# hooks points this clone at the committed hooks in .githooks (per clone;
# it writes only to this clone's config). Never bypass them with
# --no-verify.
hooks:
	git config core.hooksPath .githooks

# powerpoint-smoke opens decks in PowerPoint and reports repair prompts. It
# FORCE-QUITS PowerPoint: run it only after the maintainer agrees, never from
# a hook. Usage: make powerpoint-smoke DIR=<directory of decks>
powerpoint-smoke:
	@if [ -z "$(DIR)" ]; then echo "usage: make powerpoint-smoke DIR=<directory of decks> (force-quits PowerPoint; ask the maintainer first)"; exit 2; fi
	go run ./tools/pptoracle smoke $(DIR)

# word-smoke opens a source .docx and its outputs in Microsoft Word and
# reports repair prompts and failed opens, each output judged relative to
# the source. It FORCE-QUITS Word: the maintainer approves every run, never
# from a hook. Usage: make word-smoke SOURCE=<in.docx> OUT="<out.docx> ..."
word-smoke:
	@if [ -z "$(SOURCE)" ] || [ -z "$(OUT)" ]; then echo "usage: make word-smoke SOURCE=<in.docx> OUT=\"<out.docx> ...\" (force-quits Word; the maintainer approves each run)"; exit 2; fi
	sh tools/word-smoke/run.sh $(SOURCE) $(OUT)

# excel-smoke opens a source workbook (.xlsx or .xlsm) and its outputs in
# Microsoft Excel and reports repair prompts and failed opens, each output
# judged relative to the source. It FORCE-QUITS Excel: the maintainer
# approves every run, never from a hook or an agent.
# Usage: make excel-smoke SOURCE=<in.xlsx> OUT="<out.xlsx> ..."
excel-smoke:
	@if [ -z "$(SOURCE)" ] || [ -z "$(OUT)" ]; then echo "usage: make excel-smoke SOURCE=<in.xlsx> OUT=\"<out.xlsx> ...\" (force-quits Excel; the maintainer approves each run)"; exit 2; fi
	sh tools/excel-smoke/run.sh $(SOURCE) $(OUT)

# conformance is the OOXML conformance gate over the pptx test decks: the
# fixture decks (exported by internal/testdeck) and the outputs of applying
# plans to them, and eval/plans to the corpus decks their tasks name. Each
# deck and output is checked against the ECMA-376 schemas, the package
# integrity rules (content types from internal/ooxml/ctypes) and the Open
# XML SDK validator. It is slow and needs uv and dotnet (the validator is
# built into bin/ on first use), so it is manual: not part of check or ci.
# Errors already in an input deck are listed, not failed on. Strict parts
# are validated against the ECMA-376 Strict schemas of the gitignored cache
# `make ooxml-strict-schema` fills, and with DOCX_CORPUS set its Strict
# documents get tools/conformance/docx-strict-plans.json in both modes
# (CONFORMANCE_ARGS=--no-docx-strict leaves them out); without the cache
# one line says Strict validation is skipped and the exit is unaffected.
# CONFORMANCE_CLI names the program to check; without it, the one built
# here. The frozen Go tree exports the fixture decks.
# Usage:
#   make conformance [CONFORMANCE_ARGS="--jobs 4"] [CONFORMANCE_CLI=target/release/documentdriver]
CONFORMANCE_ARGS ?=
CONFORMANCE_CLI ?=

conformance: build
	@command -v uv >/dev/null || { echo "uv is required (Python runs through uv run)"; exit 1; }
	@command -v dotnet >/dev/null || { echo "dotnet (SDK 10 or later) is required for the Open XML SDK validator: brew install dotnet"; exit 1; }
	@set -e; d="$$(mktemp -d)"; trap 'rm -r "$$d"' EXIT; \
	TESTDECK_EXPORT="$$d" go test ./internal/testdeck -run '^TestExport$$' -count=1 >/dev/null; \
	docx=""; if [ -n "$$DOCX_CORPUS" ]; then docx="$$docx --docx-corpus $$DOCX_CORPUS"; fi; \
	uv run --script tools/conformance/ooxml-conformance.py --cli "$(or $(CONFORMANCE_CLI),bin/documentdriver)" --decks "$$d" \
		--repo-plans eval/plans --tasks eval/tasks --corpus "$$(go run ./tools/corpusdir)" \
		--docx $$docx $(CONFORMANCE_ARGS)
	uv run --script tools/conformance/test_ooxml_conformance.py

# ooxml-strict-schema fetches the ECMA-376 Part 1 5th edition Strict
# XML schemas into the gitignored cache ($OOXML_STRICT_SCHEMA, default
# corpus/ooxml-strict-schema of the main checkout), pinned by sha256. The
# schemas are used, never committed (owner, 2026-12-15); the opt-in
# conformance gate validates Strict parts against them. Neither check nor
# ci needs them.
ooxml-strict-schema:
	eval/corpus/fetch-ooxml-strict-schema.sh

# vsdx-schema fetches the Visio VSDX schema (MS-VSDX's XSD) into the
# gitignored cache ($VSDX_SCHEMA, default corpus/vsdx-schema of the main
# checkout), pinned by sha256. The schema is used, never committed (owner,
# 2026-11-17); tools/vsdorder and the opt-in vsdx-schema-check read it.
# Neither check nor ci needs it.
vsdx-schema:
	eval/corpus/fetch-vsdx-schema.sh

# vsdx-schema-check is the opt-in MS-VSDX schema check
# (tools/conformance/vsdx-schema-check.py): it validates the Visio parts
# of an input and its outputs against the gitignored schema cache
# ($VSDX_SCHEMA, or the main checkout's corpus/vsdx-schema) and fails
# only on error kinds an output has that its input did not. Without a
# valid cache it prints "no schema cache: run make vsdx-schema" and
# exits 0. Never part of check or ci. With no arguments it checks the
# V1 fixture page as an input; pass INPUT=/OUTPUT=, ARGS, or
# VSDX_SCHEMA_CHECK_ARGS, e.g.:
#   make vsdx-schema-check INPUT=in.vsdx OUTPUT=out.vsdx
vsdx-schema-check:
	@uv run --script tools/conformance/vsdx-schema-check.py $(if $(INPUT),--input $(INPUT)) $(if $(OUTPUT),--output $(OUTPUT)) $(VSDX_SCHEMA_CHECK_ARGS) $(ARGS)
