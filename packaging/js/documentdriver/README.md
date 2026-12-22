# documentdriver

Read, edit and create Word, PowerPoint, Excel and Visio documents from
JavaScript. An edit is a plan applied all or nothing, and everything it
did not target stays byte for byte.

```sh
npm install documentdriver
```

```js
import { docx } from "documentdriver";

const doc = await docx.open("report.docx"); // a path, bytes, a Blob, a Response or a stream
const { matches } = await doc.find("draft");
const { document } = await doc.apply({
  change_mode: "track",
  author: "Ada",
  ops: matches.map((m) => ({ op: "text.replace", at: m.id, select: "draft", with: "final", all: true })),
});
await document.save("report-edited.docx"); // or document.toBytes(); doc never changes
```

`docx`, `pptx`, `vsdx` and `xlsx` each have `open`, `help` and, but for
pptx, `create`. A document has one method per command. A plan is the
program's own JSON, and TypeScript knows every operation and field of it.
Results are the program's JSON. A refusal throws an `EngineError` with
`code`, `path`, `message` and `hint`:

```js
try {
  await doc.apply(plan);
} catch (e) {
  if (e instanceof EngineError && e.code === "stale_base") { /* the document changed: read it again */ }
  else throw e;
}
```

## Stateless

A document is its bytes, and nothing is open between calls: there is no
connection, no process and nothing to close. In Node each call runs the
native program once, in a process of its own; start as many side by side
as suits your app, or run them in your own workers. Starting a process
takes about 10 ms, most of it on the event loop, so put a server's calls
in a worker thread when that matters. Every call takes a `signal`.

```js
import { Engine } from "documentdriver";
const engine = new Engine({ timeout: 30_000 }); // settings only; pass it to open or create
const book = await xlsx.open(bytes, { engine });
await book.read({ range: "Sheet1!A1:C9", signal: AbortSignal.timeout(5000) });
```

## Browsers, edge runtimes and other platforms

The same package runs on the WebAssembly build where there is no native
one (native: macOS arm64, Linux x64 and arm64). Install it too:

```sh
npm install @documentdriver/wasm
```

A bundler that knows `new URL("…", import.meta.url)` (Vite, webpack 5)
finds the file; otherwise say where it is:

```js
const engine = new Engine({ wasm: "/assets/documentdriver.wasm" });
const doc = await docx.open(file, { engine }); // a File from an input
```

It is about 11 MB compressed, and compiled once per engine: keep the
engine. Each call then runs on the calling thread until it is done, tens
of milliseconds for a small document, and nothing can stop it: call it
from a Web Worker to keep a page live. It has no file system and no
network, so a plan cannot name a file but those you pass in `files`. That
makes it the engine for plans you do not trust, in Node as well:
`new Engine({ wasm: true })`. It cannot run LibreOffice, which `recalc`
and most rendering need.

## Inside another JavaScript engine

A sandbox such as QuickJS, itself often compiled to WebAssembly, has the
language and nothing else: no modules, `fetch`, `crypto` or
`WebAssembly`. For it there is `documentdriver/embed.js`, the same
package as one script. Its text evaluates to a function of a host object
that you provide; `run` is all it needs:

```js
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { Engine } from "documentdriver";
import { QuickJS } from "quickjs-wasi";

const file = async (name) => readFile(createRequire(import.meta.url).resolve(name));
const engine = new Engine({ wasm: true }); // reaches nothing but what a call is given

const vm = await QuickJS.create({ wasm: await file("quickjs-wasi/quickjs.wasm") });
const run = vm.newFunction("run", (request) => vm.hostToHandle(engine.run(vm.dump(request))));
vm.setProp(vm.global, "run", run);
vm.evalCode(`globalThis.documentdriver = (${await file("documentdriver/embed.js")}\n)({ run })`);
// Scripts now have documentdriver.docx.open(bytes), and the rest.
```

`readFile(path)` and `writeFile(path, bytes)` in the host make
`open("a.docx")` and `save("b.docx")` work, on whatever files you mean by
that. `sha256(bytes)`, giving hexadecimal, spares the interpreter the
hash of each document opened (about a second per megabyte). The types
are in `embed.d.ts`. Where the host is not JavaScript, write `run`
yourself: it is one command line, with bytes where the paths of files go.

With the native engine as `run`, a script can read any document or image
the host process can, by naming its path in a request or a plan. For
scripts you do not trust use the WebAssembly build.

## Bundling for Node

Leave `documentdriver` and `@documentdriver/*` out of a server bundle
(esbuild `--external:documentdriver`, or your bundler's list of external
packages): the program is a file of those packages, and has to be
installed beside the bundle.

Node 20 or later. ES modules; `require()` works from Node 22.12.
