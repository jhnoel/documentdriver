# JavaScript SDK design

Status: built, 2026-12-22. The npm package `documentdriver`
(`packaging/js/documentdriver`) is the JavaScript counterpart of the
Python SDK (`docs/python-sdk-design.md`): the same commands, operations,
results and errors, from the same tables. This page says where it
differs, and why.

## 1. Decisions

1. **Stateless** (owner decision). A `Document` is an immutable value:
   its bytes and their base. A call runs the program once and leaves no
   process, file or connection. So nothing has to be closed, and
   parallelism, pooling and placing calls in workers are the
   application's. A long-lived worker process was measured and turned
   down: it takes a small read from about 13 ms to 2 ms and off the event
   loop, but it puts a pool, its limits and its lifetime inside a library.
   An application that needs that can hold calls in its own workers;
   `toBytes()` and `open()` carry a document between them.
2. **Two engines, one behaviour.** In Node (and Bun) a call is a process
   of the native program. Elsewhere (browsers, platforms without a
   native package) it is an instance of the WebAssembly build, the
   program compiled for `wasip1`. Every SDK test runs on both.
3. **Plans are data.** A plan is the contract's JSON as an object
   literal. TypeScript has an interface per operation, joined in the
   union `Op` that `op` tells apart, so an editor completes the fields and
   the compiler refuses a wrong one, with no builder and no code at run
   time. `with`, `as` and `from` need no other spelling.
4. **One naming rule.** What is JavaScript (methods, options) is
   camelCase: `doc.find("x", { ignoreCase: true })`. What is the
   program's JSON (plans, results) keeps its keys: `change_mode`,
   `new_base`.
5. **Asynchronous only**, and every call takes a `signal`.
6. **One error class with a `code`**, typed as the union of the
   contract's codes: JavaScript has no `catch` by class.
7. **ES modules, no dependencies, no build step.** The published files
   are the sources: JavaScript checked by `tsc`, and `.d.ts` files.
8. **`help()` speaks JavaScript.** Without a topic a format's `help`
   gives an overview for the SDK: the order of work, an example that a
   test runs, the methods (generated) and the common operations. Its text
   is in `packaging/js/overview`, and the generators put it into
   `<format>.js` and `embed.js`. With a method it is what the method does
   and its options, and with another topic or an operation the program's
   help with the calls and options in place of its command lines. Nothing
   of this is written by hand per command: the generators derive it from
   the command and operation tables, and
   `packaging/sdk-phrases.txt` says what stands for the sentences about
   files, standard input and `-o`. Generation fails on a command line it
   has no words for, and on a phrase no help has any more. The JSON Schema
   (`docx.help("schema")`) and `engine.help` are the program's text. The
   comments of the `.d.ts` files, and the docstrings and `help()` of the
   Python SDK, are made the same way. Agents were measured with both (18 tasks, two models, no
   files or types at hand): with only the program's overview, which says
   `-o` and not `document.save`, the smaller model solved 34 of 42 and
   needed about four times the calls; with this one it solved 42 of 42. The
   other topics in JavaScript words made no difference that could be
   measured there; they are translated because they named flags the methods
   refuse (`--pretty`, `--dry-run`, `-o`).
   A document also prints as something that has `save()` and `toBytes()`:
   without the overview, agents listed its properties, did not find a way
   to save, and gave up.
9. **Generated surface**: `crates/sdkgen` writes `<format>.js`,
   `<format>.d.ts` and `lib/codes.d.ts` from the program's tables;
   `TestCommittedOutputs` fails on drift. Hand-written JavaScript names
   no command's options, operation or plan field.

## 2. Layout

| File | Holds |
| --- | --- |
| `index.js` | The formats, `open`, `recognise`, `help`, `version`, `Engine`, the errors |
| `<format>.js` | Generated: the format's methods as a table, and its overview |
| `lib/core.js` | `Engine`, documents, and the one function that makes a call from a table row |
| `lib/host-node.js`, `lib/host-web.js` | What the platform has; `package.json` `imports` chooses one as `#host` |
| `lib/native.js` | A call as a process |
| `lib/wasm.js`, `lib/wasi.js` | A call as a WebAssembly instance, over a file system in memory |
| `lib/fonts.js` | The fonts of a WebAssembly build that has them in files |
| `embed.js` | Generated: the package as one script for an embedded engine (section 6) |
| `lib/host-embed.js`, `embed.d.ts` | What `embed.js` asks of its host |
| `lib/handles.js`, `lib/embedded.js` | Only in `embed.js`: contents the host keeps, and `save`, `toBytes` and `release` |
| `lib/version.js` | The version, which the release writes; right in a bundle, where package.json is another's |
| `lib/types.d.ts` | The types that are the same for every format |

A backend is one function from a request (arguments, with bytes where a
file's path goes, input, named files, limits) to the exit code, what was
printed and the file made.

## 3. How a call runs

- **Native.** A new private directory (removed on every path) holds the
  document, the `files` in the working directory, and a `TMPDIR`.
  Argv, never a shell; flags as `--name=value` before `--`. The
  environment is the names in `inherit` and `env`, nothing else. Past
  `timeout`, on abort or over `maxResult` the program is killed. A plan
  can still name an absolute path, as the contract allows.
- **WebAssembly.** A fresh instance per call; the compiled module is kept
  by the `Engine`. The program sees only the call's files. It runs on the
  calling thread, so `timeout` has no effect and `signal` is looked at
  only before it starts. LibreOffice is out of reach (`recalc`, rendering
  without `renderer: "svg"`). A build with its fonts in files gets them when
  a call first needs one (`docs/rust-sdk-wasm.md`, section 6).
- **The program** is in `@documentdriver/<platform>-<arch>`, an optional
  dependency of the same exact version, so an install fetches one binary
  and runs no script. npm's lockfile holds its hash. In a checkout
  (version 0.0.0) it is `$DOCUMENTDRIVER_BINARY` or `bin/documentdriver`.
- **What the SDK checks itself** is what it must convert: sources, option
  names and kinds, file names, and that no argument holds a NUL. Those are `TypeError`s, as is an empty
  list for a filter, which the program would read as no filter. The
  program checks everything else.
- **Forms taken.** An address may stand among the options, under its
  argument's name or as `at`. The refusal of an option a method has not says
  what to write or do, when that is known, and an `EngineError`'s hint and
  `suggestions` name calls and options where the program's name command lines
  and flags. Its message has a line for each suggestion.
- `saved`, the path of a private file, is left out of results; `written`
  says whether a new document was made.

Measured on a 4-core Linux x64 machine, Node 22, medians, `docx read`:

| Document | Bare process | SDK, native | SDK, WebAssembly |
| --- | --- | --- | --- |
| one paragraph | 13.2 ms | 13.6 ms | 24.6 ms |
| 3,000 paragraphs | 56.2 ms | 55.0 ms | 193.8 ms |

Starting a process holds Node's event loop for about 7 of the 13 ms.

## 4. The generator's tables

As in the Python generator, each is closed: a fact outside it fails
generation. Shapes: `apply` and `create` (with `applyDryRun`,
`createDryRun`), `file` (a command with `-o`: `render`, `media`), `text`
(with a `…Bytes` method) and `json` (with a method per other `--format`:
`readSvg`). Arguments and flag values are in `crates/sdkgen/src/js.rs`,
the type words of plan fields in `words.rs`, read once for both SDKs; the table is in `docs/python-sdk-design.md`, section 4. An
object with several forms is a union in which the keys of the other forms
are `never`, so `{ scheme, rgb }` is refused. A flag the command needs
(`render`'s `slide`, `page`) is a key the options must have. The argument
  after the file of `read` and `render` may stand before the options, or in
  their stead: `doc.read("page0", { units: "in" })`.

## 5. Tests and release

- `make jssdk` (a `make ci` step): the tests on both engines (the WebAssembly one built from Rust, as it ships), `embed.js` in
  QuickJS compiled to WebAssembly, over a host of bytes and one that keeps
  them behind JSON (what crosses is recorded), and `tsc`
  over the sources, the tests and `tests/types.ts`, which holds what the
  types must refuse. Needs Node 20 or later.
- `make release` also writes the npm packages; `make jssdk-smoke` installs
  them offline and runs them. Not automated: a browser. The Vite build of
  the packed packages was run in Chromium by hand, on a page and in a Web
  Worker. Untested: Windows, macOS, Deno, Safari and Firefox.

## 6. Inside an embedded engine

Agents' scripts often run in small sandboxed interpreters, of
which QuickJS, native or compiled for WASI, is the one this is built for.
It has the language and none of a platform, and no WebAssembly, so the
engine cannot run inside it: the host runs it.

- **The seam is the backend.** What `lib/native.js` and `lib/wasm.js`
  implement is what `embed.js` asks of its host as `run`: a command line
  with bytes (or handles, below) in place of paths, and the exit code, the
  output and the file back. A host in another language needs no table of commands.
  `Engine.run` answers it in JavaScript.
- **Text stays text.** Plans, HTML and JSON results cross as strings;
  only documents, files and `xmlBytes` as bytes (`binary` in the
  request). An interpreter has no fast UTF-8 decoder of its own.
- **Optional host functions** are files (`readFile`, `writeFile`), which
  make paths work, and `sha256`: `base` is needed only when a document is
  opened, since a result carries the base of the document it made.
- **One script.** `crates/sdkgen` joins the modules and the tables
  without comments; its value is a function, so it needs neither a module
  loader nor a global. It uses nothing outside ECMAScript
  except, for `xmlBytes` from a host that ignores `binary`, `TextEncoder`.
- **Trust.** The guest chooses the command line. Over the native engine it
  can name any path the host process can read, so a host of untrusted
  scripts runs the WebAssembly build, which has only the call's files.

### Handles

A host may keep the bytes of documents and files, and give the script a
handle in their place. The host's functions then take and give handles
wherever they carried the content of a file: `readFile`, `writeFile`,
`sha256`, and `args`, `files` and `out` of a run. Bytes of the script's own
still go anywhere a handle does. `stdin` and `stdout` stay text or bytes.

- **A handle is `{ $handle: string }`**, plain data, so it crosses a
  boundary that carries only JSON; no source has such a key. The SDK
  passes on that one key, and never looks into the string. A class or a
  symbol would not survive JSON, and a bare string is a path.
- **`toBytes()` gives a promise for a handle**, and bytes at once for
  bytes. A host's function may be asynchronous, and an embedded engine
  cannot wait for it. `await` is right for both. The types follow the
  host: `Embed`, over a `Host` (bytes), has the package's own, and
  `EmbedWithHandles`, over a `Host<Uint8Array | Handle>`, has
  `Embedded<…>`, in which the result
  is `Uint8Array | Promise<Uint8Array>`. A promise in every case would
  have broken hosts of bytes, and a second method would have left
  `toBytes()` to fail on some documents. If the host has no `toBytes`,
  the call throws a `TypeError` at once.
- **`content` of `render` and `media` is a handle too.** `save(path,
  content)` and `toBytes(content)` are functions of `embed.js`, and take
  bytes as well, so a script need not know its host. A handle with
  methods would not be the plain data it has to be.
- **`release(document or content)`** frees early. Each edit of a chain
  makes a whole new document, which a limit on a script's bytes would soon
  refuse. An edit that changes nothing gives a document of the same
  handle, so the SDK counts: the host hears of a handle once no document
  of it is left, and a document counts once however often it is
  released. A call counts too, so a release does not pull a handle from
  under it, and the SDK itself lets go of the files a call read by path.
  A document is still only a value, and nothing has to be
  released: the host frees everything when the script ends.
  `FinalizationRegistry` is not used: when it calls back, if at all, is
  up to the engine.
- **A host that gives handles needs `sha256`**: the SDK will not fetch the
  bytes to hash them.
- **Security.** The script is untrusted, and the SDK in it is no check: a
  script can make up handles and call the host's functions itself. The
  host must look up every handle among those it gave to this script and
  refuse any other; never use one as a path, or make one that another
  script could guess; limit the bytes it keeps for a script; and run the
  WebAssembly build, as above.

Measured with quickjs-wasi in Node 22 (Linux x64, 4 cores), 64 MiB of
memory for the script, the native engine, and a host behind JSON with bytes
as base64; medians of 9 whole scripts, a fresh interpreter each:

| | Bytes in the script | Handles |
| --- | --- | --- |
| Open 8 MB | 250 ms | 15 ms |
| Open 16 MB | out of memory | 26 ms |
| Open 40 MB | out of memory | 61 ms |
| Find, edit and save, 5,000 paragraphs (48 KB) | 215 ms | 207 ms |

The last document is small as a file; its time is the program's.
