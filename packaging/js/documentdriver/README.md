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

`await docx.help()` says how to work with a format, for a person or an
agent: the order of work, an example, the methods and the common
operations. `docx.help("read")` explains a method and its options,
`docx.help("ops")` lists every operation and
`docx.help("text.replace")` explains one. Where an agent writes JavaScript
in a tool of yours, put the first text in the tool's description.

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
one (native: macOS arm64, Linux x64 and arm64, with glibc or musl). Install it too:

```sh
npm install @documentdriver/wasm
```

A bundler that knows `new URL("…", import.meta.url)` (Vite, webpack 5)
finds the file; otherwise say where it is:

```js
const engine = new Engine({ wasm: "/assets/documentdriver.wasm", fonts: "/assets/fonts" });
const doc = await docx.open(file, { engine }); // a File from an input
```

It is about 3.5 MB compressed, and compiled once per engine: keep the
engine. Drawing a Visio page loads its fonts, once, another 3.3 MB; nothing
else needs them. Each call then runs on the calling thread until it is done, tens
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

### Keeping the bytes in the host

Scripts seldom look at a document's bytes, and copying them into a small
interpreter is slow and may not fit. The host can keep them: wherever it
would give bytes it may give a handle, `{ $handle: "<a name it makes up>" }`,
and it gets that back. In place of `run` above, for one script:

```js
import { createHash, randomUUID } from "node:crypto";

const kept = new Map();
let room = 256 << 20; // bytes this script may hold
const keep = (bytes) => {
  if (bytes.length > room) throw new Error("the script holds too many bytes");
  room -= bytes.length;
  const $handle = randomUUID(); // not to be guessed, and never a path
  kept.set($handle, bytes);
  return { $handle };
};
const bytesOf = (content) => {
  if (content?.$handle === undefined) return content; // the script's own bytes
  const bytes = kept.get(content.$handle);
  if (!bytes) throw new Error("no such handle");
  return bytes;
};
const host = {
  async run(request) {
    const args = request.args.map(bytesOf), files = request.files.map(([name, content]) => [name, bytesOf(content)]);
    const { out, ...ended } = await engine.run({ ...request, args, files });
    return out ? { ...ended, out: keep(out) } : ended;
  },
  readFile: async (path) => keep(await yourFiles.read(path)),
  writeFile: (path, content) => yourFiles.write(path, bytesOf(content)),
  sha256: (content) => createHash("sha256").update(bytesOf(content)).digest("hex"), // needed with handles
  toBytes: bytesOf, // optional: lets a script have the bytes
  release({ $handle }) { // optional: frees them before the script ends
    room += kept.get($handle)?.length ?? 0;
    kept.delete($handle);
  },
};
```

Drop `kept` when the script ends. The checks are the host's to make: a
script can invent handles and call these functions itself (`Handle` in
`embed.d.ts` lists what a host must do).

In the script everything works as before, `files` and `diff` with handles
and bytes mixed, except that `toBytes()` of a document the host keeps
gives a promise: `await doc.toBytes()` is right everywhere. `content`, of
`render` and `media`, is then a handle. For it, and for long scripts,
`embed.js` has three functions more, which take bytes too:

```js
const { content } = await deck.render({ slide: "slide1" });
await documentdriver.save("slide1.png", content);
const bytes = await documentdriver.toBytes(content);

const { document } = await doc.apply(plan);
await documentdriver.release(doc); // done with it; document stays good
```

## Bundling for Node

Leave `documentdriver` and `@documentdriver/*` out of a server bundle
(esbuild `--external:documentdriver`, or your bundler's list of external
packages): the program is a file of those packages, and has to be
installed beside the bundle.

Node 20 or later. ES modules; `require()` works from Node 22.12.
