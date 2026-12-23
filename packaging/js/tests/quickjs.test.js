// embed.js inside QuickJS compiled to WebAssembly: an engine with the
// language and no platform, in which the package's modules could not
// load. The host is this process.

import assert from "node:assert/strict";
import { createHash, randomBytes, randomUUID } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import { Engine, docx, xlsx } from "../documentdriver/index.js";
import { sha256 } from "../documentdriver/lib/sha256.js";

const modules = new URL("../../../bin/jssdk/node_modules/quickjs-wasi/", import.meta.url);
const { QuickJS } = await import(new URL("dist/index.js", modules).href);
const guest = await WebAssembly.compile(await readFile(new URL("quickjs.wasm", modules)));
const script = await readFile(new URL("../documentdriver/embed.js", import.meta.url), "utf8");
const deck = await readFile(new URL("../../../testdata/soffice/diagram.pptx", import.meta.url));

/**
 * Runs an async function body in a fresh QuickJS, with the SDK as dd, and gives its value.
 * @param {Record<string, (...args: any[]) => unknown>} host @param {string} body
 * @param {{ glue?: string, memory?: number }} [options]  glue is the expression of the SDK's host, in QuickJS.
 */
async function inside(host, body, { glue = "host", memory = 64 << 20 } = {}) {
  const vm = await QuickJS.create({ wasm: guest, memoryLimit: memory });
  try {
    const object = vm.newObject();
    for (const [name, f] of Object.entries(host)) {
      vm.setProp(object, name, vm.newFunction(name, (/** @type {any[]} */ ...args) => vm.hostToHandle(f(...args.map((a) => vm.dump(a))))));
    }
    vm.setProp(vm.global, "host", object);
    vm.setProp(vm.global, "embed", vm.evalCode(script, "embed.js"));
    const promise = vm.evalCode(`(async () => { const dd = embed(${glue}); const { docx, pptx, vsdx, xlsx } = dd; ${body} })()`, "script.js");
    vm.executePendingJobs();
    const ended = await vm.resolvePromise(promise);
    if ("error" in ended) throw new Error(`in QuickJS: ${ended.error.toString()}\n${ended.error.getProp("stack").toString()}`);
    return vm.dump(ended.value);
  } finally {
    vm.dispose();
  }
}

/** The SDK's host in QuickJS over one function that takes and gives JSON, bytes in it as { $bytes: base64 }. */
const overJSON = `(() => {
  const each = (f) => function walk(v) {
    const done = f(v);
    return done !== undefined ? done : Array.isArray(v) ? v.map(walk) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, walk(x)])) : v;
  };
  const pack = each((v) => v instanceof Uint8Array ? { $bytes: v.toBase64() } : undefined);
  const unpack = each((v) => typeof v?.$bytes === "string" ? Uint8Array.fromBase64(v.$bytes) : undefined);
  const call = (name) => async (...args) => unpack(JSON.parse(await host.cross(name, JSON.stringify(pack(args)))));
  return globalThis.given = Object.fromEntries(host.names().map((name) => [name, call(name)]));
})()`;

/**
 * A host that keeps the bytes: what embed.js is given, over JSON, and what crossed.
 * @param {Engine} engine @param {string[]} [without]  Optional functions it lacks.
 */
function keeper(engine, without = []) {
  /** @type {Map<string, Uint8Array>} */ const kept = new Map();
  /** @type {string[]} */ const crossed = [];
  /** Names of functions that fail the next time. */ const busy = new Set();
  const keep = (/** @type {Uint8Array} */ bytes) => {
    const $handle = randomUUID();
    kept.set($handle, bytes);
    return { $handle };
  };
  /** The bytes behind a handle, or bytes as they are. @param {any} v @returns {any} */
  const bytesOf = (v) => {
    if (v?.$handle === undefined) return v;
    const bytes = kept.get(v.$handle);
    if (!bytes) throw new Error("no such handle: " + v.$handle);
    return bytes;
  };
  /** @type {Record<string, (...args: any[]) => any>} */
  const given = {
    async run(/** @type {any} */ request) {
      const { out, ...ended } = await engine.run({ ...request, args: request.args.map(bytesOf), files: request.files.map((/** @type {any[]} */ [name, v]) => [name, bytesOf(v)]) });
      return out ? { ...ended, out: keep(out) } : ended;
    },
    readFile: async (path) => keep(await readFile(join(dir, path))),
    writeFile: async (path, v) => { await writeFile(join(dir, path), bytesOf(v)); return null; },
    sha256: (v) => createHash("sha256").update(bytesOf(v)).digest("hex"),
    toBytes: bytesOf,
    release: (v) => {
      if (busy.delete("release")) throw new Error("busy");
      if (!kept.delete(v.$handle)) throw new Error("released twice");
      return null;
    },
  };
  for (const name of without) delete given[name];
  const pack = (/** @type {any} */ _, /** @type {any} */ v) => (v?.type === "Buffer" ? { $bytes: Buffer.from(v.data).toString("base64") } : ArrayBuffer.isView(v) ? { $bytes: Buffer.from(/** @type {Uint8Array} */ (v)).toString("base64") } : v);
  const unpack = (/** @type {any} */ _, /** @type {any} */ v) => (typeof v?.$bytes === "string" ? new Uint8Array(Buffer.from(v.$bytes, "base64")) : v);
  const host = {
    names: () => Object.keys(given),
    async cross(/** @type {string} */ name, /** @type {string} */ args) {
      const answer = JSON.stringify(await given[name](...JSON.parse(args, unpack)), pack);
      crossed.push(name + args, answer);
      return answer;
    },
  };
  return {
    kept, crossed, busy,
    /** @param {string} body @param {number} [memory] */
    run: (body, memory) => inside(host, body, { glue: overJSON, memory }),
  };
}

/** @type {string} */ let dir;
before(async () => { dir = await mkdtemp(join(tmpdir(), "jssdk-test-")); });
after(() => rm(dir, { recursive: true }));

for (const [name, engine] of Object.entries({ native: new Engine(), wasm: new Engine({ wasm: process.env.DOCUMENTDRIVER_WASM, fonts: new URL("../../../crates/render_fonts/fonts", import.meta.url) }) })) {
  describe(`in QuickJS, over the ${name} engine`, { concurrency: 2 }, () => {
    const host = {
      run: (/** @type {any} */ request) => engine.run(request),
      sha256: (/** @type {Uint8Array} */ b) => createHash("sha256").update(b).digest("hex"),
      readFile: async (/** @type {string} */ path) => new Uint8Array(await readFile(join(dir, path))),
      writeFile: (/** @type {string} */ path, /** @type {Uint8Array} */ b) => writeFile(join(dir, path), b),
    };

    it("edits a document read and saved by path, as the package does", async () => {
      const { document } = await docx.create({ html: "<p>Ünïcode 報 draft</p><p>other</p>", engine });
      await document.save(join(dir, `${name}.docx`));
      const plan = `{ change_mode: "direct", ops: [{ op: "text.replace", at, select: "draft", with: "final 🎉" }] }`;
      const out = await inside(host, `
        const doc = await docx.open("${name}.docx");
        const { matches: [{ id: at, text }] } = await doc.find("draft");
        const { document, written } = await doc.apply(${plan});
        await document.save("${name}-out.docx");
        return { base: doc.base, next: document.base, written, text, xml: (await document.xmlBytes()).length };`);
      const saved = await docx.open(join(dir, `${name}-out.docx`), { engine });
      assert.deepEqual([out.base, out.next, out.written, out.text], [document.base, saved.base, true, "Ünïcode 報 draft"]);
      assert.equal((await saved.find("final 🎉")).matches.length, 1);
      assert.equal(out.xml, (await saved.xmlBytes()).length);
    });

    it("works with bytes alone, in every format", async () => {
      const out = await inside({ run: host.run, deck: () => new Uint8Array(deck) }, `
        const deck = await dd.open(await host.deck());
        const png = Uint8Array.fromBase64("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==");
        const pictured = await deck.apply({ ops: [{ op: "object.add", at: "slide1", kind: "picture", name: "L", image: "l.png", box: [0, 0, 9, 9] }] }, { files: { "l.png": png } });
        const book = (await xlsx.create({ ops: [{ op: "range.set", at: "Sheet1!A1", values: [[1, "x"]] }] })).document;
        const drawing = (await vsdx.create()).document;
        const picture = await drawing.render({ page: "page0", renderer: "svg" });
        return { deck: [deck.format, deck.base], changed: pictured.written, book: book.toBytes(), png: picture.content.slice(1, 4),
          ops: (await docx.help("ops")).includes("text.replace"), formats: (await dd.version()).formats };`);
      assert.deepEqual(out.deck, ["pptx", "sha256:" + createHash("sha256").update(deck).digest("hex")]);
      assert.deepEqual([out.changed, out.ops, out.formats.length, String.fromCharCode(...out.png)], [true, true, 4, "PNG"]);
      assert.equal((await (await xlsx.open(out.book, { engine })).read({ range: "Sheet1!A1:B1" })).cells.B1, "x");
    });

    it("refuses as the package does", async () => {
      assert.deepEqual(await inside({ run: host.run }, `
        const { document } = await docx.create({ html: "<p>a</p>" });
        const said = [];
        for (const call of [() => document.xml("nope"), () => document.apply("{"), () => document.save("a"), () => docx.open("a"), () => document.find("a", { ignorecase: true }), () => docx.open(new Uint8Array(3), { engine: new dd.Engine({ wasm: true }) }).then((d) => d.read())]) {
          await call().then(() => said.push("ok"), (e) => said.push(e instanceof dd.EngineError ? e.code : e.name));
        }
        return said;`), ["not_found", "invalid_json", "TypeError", "TypeError", "TypeError", "TypeError"]);
    });

    it("edits by handle, and no document crosses", async () => {
      const { document } = await docx.create({ html: "<p>Ünïcode 報 draft</p><p>other</p>", engine });
      await document.save(join(dir, `${name}-h.docx`));
      const { kept, crossed, run } = keeper(engine);
      const out = await run(`
        const first = await docx.open("${name}-h.docx");
        const bases = [first.base];
        let doc = first;
        for (const [select, put] of [["draft", "second 🎉"], ["second", "third"], ["third", "final"], ["other", "last"]]) {
          const { matches: [{ id: at }] } = await doc.find(select);
          const plan = { change_mode: "direct", ops: [{ op: "text.replace", at, select, with: put }] };
          if ((await doc.applyDryRun(plan)).written) throw new Error("a dry run wrote");
          ({ document: doc } = await doc.apply(plan));
          bases.push(doc.base);
        }
        await doc.save("${name}-h-out.docx");
        const again = await dd.open("${name}-h-out.docx");
        return { bases, format: again.format, base: again.base, matches: (await again.find("final 🎉")).matches.length,
          read: typeof (await again.read()).base, valid: typeof await again.validate({ against: first }), diff: typeof await again.diff(first), json: JSON.stringify(again) };`);
      const saved = new Uint8Array(await readFile(join(dir, `${name}-h-out.docx`)));
      const real = await docx.open(saved, { engine });
      assert.deepEqual([out.bases[0], out.bases[4], out.base, new Set(out.bases).size], [document.base, real.base, real.base, 5]);
      assert.deepEqual([out.format, out.matches, out.read, out.valid, out.diff], ["docx", 1, "string", "object", "object"]);
      assert.equal((await real.find("last")).matches.length, 1);
      // What crossed, both ways: handles, and nothing that is bytes or could spell them.
      assert.equal(kept.size, 6);
      assert.equal(crossed.filter((s) => /\$handle/.test(s)).length > 20, true);
      for (const s of crossed) assert.doesNotMatch(s, /\$bytes|UEsDB|PK\u0003|"0":\d/);
      for (const bytes of kept.values()) {
        const some = Buffer.from(bytes).toString("base64").slice(40, 80);
        assert.equal(crossed.some((s) => s.includes(some)), false);
      }
    });

    it("gives the bytes of a handle when asked, and only then", async () => {
      await writeFile(join(dir, `${name}.pptx`), deck);
      const { crossed, run } = keeper(engine);
      const out = await run(`
        const doc = await dd.open("${name}.pptx");
        const promise = doc.toBytes();
        const bytes = await promise;
        const own = await pptx.open(bytes);
        return { bytes, promised: promise instanceof Promise, sync: own.toBytes().length, same: own.base === doc.base, copy: own.toBytes() !== own.toBytes() };`);
      assert.deepEqual(new Uint8Array(out.bytes), new Uint8Array(deck));
      assert.deepEqual([out.promised, out.sync, out.same, out.copy], [true, deck.length, true, true]);
      assert.equal(crossed.filter((s) => s.includes("$bytes")).length, 2); // the answer of toBytes, and sha256 of the script's own

      const bare = keeper(engine, ["toBytes", "release"]);
      assert.match(await bare.run(`
        const doc = await dd.open("${name}.pptx");
        await dd.release(doc);
        try { doc.toBytes(); } catch (e) { return e.name + ": " + e.message; }`), /^TypeError: the host keeps these bytes and has no toBytes/);
      assert.match(await keeper(engine, ["sha256"]).run(`return dd.open("${name}.pptx").catch((e) => e.name + ": " + e.message)`), /^TypeError: a host that gives handles needs a sha256/);
    });

    it("mixes handles and bytes, in every format", async () => {
      await writeFile(join(dir, `${name}-m.pptx`), deck);
      const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
      await writeFile(join(dir, `${name}.png`), png);
      const { crossed, run } = keeper(engine);
      const out = await run(`
        const png = Uint8Array.fromBase64("${png.toString("base64")}");
        const picture = (image) => ({ ops: [{ op: "object.add", at: "slide1", kind: "picture", name: "L", image, box: [0, 0, 9, 9] }] });
        const kept = await dd.open("${name}-m.pptx"), own = await pptx.open(await kept.toBytes());
        const wrote = [
          (await kept.apply(picture("l.png"), { files: { "l.png": png } })).written,
          (await kept.apply(picture("l.png"), { files: { "l.png": "${name}.png" } })).written,
          (await own.apply(picture("l.png"), { files: { "l.png": png } })).written,
        ];
        const word = (await docx.create({ html: "<p>one</p>" })).document, other = (await docx.create({ html: "<p>two</p>" })).document;
        const theirs = await docx.open(await other.toBytes());
        const diffs = [await word.diff(other), await word.diff(theirs), await theirs.diff(word), await word.diff(await other.toBytes())].map((d) => d.format);
        const book = (await xlsx.create({ ops: [{ op: "range.set", at: "Sheet1!A1", values: [[1, "x"]] }] })).document;
        const drawing = (await vsdx.create()).document;
        const { content } = await drawing.render({ page: "page0", renderer: "svg" });
        await dd.save("${name}-page.png", content);
        const formats = [];
        for (const d of [kept, own, word, theirs, book, drawing]) formats.push(await dd.recognise(await d.toBytes()), (await dd.open(await d.toBytes())).format);
        return { wrote, diffs, cell: (await book.read({ range: "Sheet1!A1:B1" })).cells.B1, content, bytes: await dd.toBytes(content), own: dd.toBytes(png).length, formats };`);
      assert.deepEqual([out.wrote, out.diffs, out.cell, out.own], [[true, true, true], ["docx", "docx", "docx", "docx"], "x", png.length]);
      assert.deepEqual(out.formats, ["pptx", "pptx", "pptx", "pptx", "docx", "docx", "docx", "docx", "xlsx", "xlsx", "vsdx", "vsdx"]);
      assert.deepEqual(Object.keys(out.content), ["$handle"]);
      assert.deepEqual(new Uint8Array(await readFile(join(dir, `${name}-page.png`))), new Uint8Array(out.bytes));
      assert.equal(crossed.some((s) => s.startsWith("writeFile") && s.includes("$bytes")), false);
    });

    it("reports a handle the host refuses", async () => {
      const { run } = keeper(engine);
      assert.deepEqual(await run(`
        const { document } = await docx.create({ html: "<p>a</p>" });
        const made = { $handle: "../../etc/passwd" };
        const said = [];
        const calls = [() => docx.open(made), () => dd.open(made), () => document.diff(made), () => document.apply({ change_mode: "direct", ops: [] }, { files: { a: made } }),
          () => dd.save("x", made), () => dd.toBytes(made), async () => { await dd.release(document); return document.read(); }, () => dd.save("x", "path"), () => docx.open({ $handle: 5 })];
        for (const call of calls) await call().then(() => said.push("ok"), (e) => said.push(/no such handle|a content is|a document is/.exec(e.message)?.[0] ?? e.message));
        return said;`), [...Array(7).fill("no such handle"), "a content is", "a document is"]);
    });

    it("frees what the script releases, once nothing has it", async () => {
      const { kept, run } = keeper(engine);
      const out = await run(`
        let { document: doc } = await docx.create({ html: "<p>0</p>" });
        const written = [];
        for (const [select, put] of [["0", "1"], ["1", "1"], ["1", "2"], ["2", "2"]]) {
          const { matches: [{ id: at }] } = await doc.find(select);
          const next = await doc.apply({ change_mode: "direct", ops: [{ op: "text.replace", at, select, with: put }] });
          await dd.release(doc);
          await dd.release(doc); // counts once
          doc = next.document;
          written.push(next.written);
        }
        const { content } = await (await vsdx.create()).document.render({ page: "page0", renderer: "svg" });
        await dd.release(content);
        await dd.release(new Uint8Array(1));
        return { written, matches: (await doc.find("2")).matches.length };`);
      assert.deepEqual(out, { written: [true, false, true, false], matches: 1 });
      assert.equal(kept.size, 2); // the document at the end, and the drawing
    });

    it("lets go of what a call read by path, and of nothing in use", async () => {
      const { document } = await docx.create({ html: "<p>a</p>", engine });
      await document.save(join(dir, `${name}-p.docx`));
      await writeFile(join(dir, `${name}-p.pptx`), deck);
      const { kept, busy, run } = keeper(engine);
      busy.add("release");
      const out = await run(`
        const path = "${name}-p.docx", none = { change_mode: "direct", ops: [{ op: "text.replace", select: "a", with: "a" }] };
        const { document: made } = await docx.create({ html: "<p>a</p>" });
        const busy = await dd.release(made).catch((e) => e.message);
        const [doc, content] = [await dd.open(path), await given.readFile(path)];
        none.ops[0].at = (await doc.find("a")).matches[0].id;
        await doc.diff(path);
        await doc.validate({ against: path });
        await dd.recognise(path);
        await doc.applyDryRun(none, { files: { a: path, b: content } });
        const failed = [await xlsx.open("nowhere").catch(() => "no file"), await doc.apply(none, { files: { a: path, b: "nowhere", "c/d": path } }).catch(() => "no file")];
        await pptx.open("${name}-p.pptx").then((d) => dd.release(d));
        await docx.open(content).then((d) => d.read()); // the script's own handle, still held
        await dd.release(made);
        // Released while a call that changes nothing runs: its result is another document of the handle.
        const running = doc.apply(none);
        await dd.release(doc);
        const { document: same, written } = await running;
        return { busy, failed, written, found: (await same.find("a")).matches.length };`);
      assert.deepEqual(out, { busy: "busy", failed: ["no file", "no file"], written: false, found: 1 });
      await new Promise((resolve) => setTimeout(resolve, 50)); // a read of the failed call may still have been under way
      assert.equal(kept.size, 2); // same, and content
    });

    it("edits a document larger than the script's memory", async () => {
      const png = Buffer.concat([Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64"), randomBytes(24 << 20)]);
      const { document } = await docx.create({ html: `<p>draft</p><p><img src="data:image/png;base64,${png.toString("base64")}" alt="x"></p>`, engine });
      await document.save(join(dir, `${name}-big.docx`));
      const { run } = keeper(engine);
      await run(`
        const doc = await docx.open("${name}-big.docx");
        const { matches: [{ id: at }] } = await doc.find("draft");
        const { document } = await doc.apply({ change_mode: "direct", ops: [{ op: "text.replace", at, select: "draft", with: "final" }] });
        await document.save("${name}-big-out.docx");`, 16 << 20);
      const saved = await docx.open(join(dir, `${name}-big-out.docx`), { engine });
      assert.equal(saved.toBytes().length > 24 << 20, true);
      assert.equal((await saved.find("final")).matches.length, 1);
    });
  });
}

describe("the parts of embed.js", () => {
  it("take any response object, and give a copy of a handle's bytes", async () => {
    const embed = (0, eval)(script), engine = new Engine();
    /** @type {any} */ let kept;
    class Response {
      /** @param {any} ended */ constructor(ended) { this.ended = ended; }
      get code() { return this.ended.code; }
      get stdout() { return this.ended.stdout; }
      get stderr() { return this.ended.stderr; }
      get out() { kept = this.ended.out ?? kept; return this.ended.out && { $handle: "one", more: 1 }; }
    }
    const dd = embed({
      run: async (/** @type {any} */ r) => new Response(await engine.run({ ...r, args: r.args.map((/** @type {any} */ a) => (a.$handle ? kept : a)) })),
      toBytes: () => kept,
    });
    const { document } = await dd.docx.create({ html: "<p>a</p>" });
    (await document.toBytes()).fill(0);
    assert.equal((await document.find("a")).matches.length, 1);
  });

  it("hash as SHA-256 does, at every length around a block's", () => {
    for (const n of [0, 1, 55, 56, 63, 64, 65, 119, 120, 1000, 100_003]) {
      const bytes = Uint8Array.from({ length: n }, (_, i) => (i * 31) & 255);
      assert.equal(sha256(bytes), createHash("sha256").update(bytes).digest("hex"), String(n));
    }
  });

  it("run only requests of the right form", async () => {
    const engine = new Engine({ maxResult: 1000 });
    const run = (/** @type {any} */ r) => engine.run(r);
    await assert.rejects(run({ args: ["--version"], files: [["x", { $handle: "x" }]] }), TypeError);
    await assert.rejects(run({ args: ["--version"], files: [["../x", new Uint8Array()]] }), TypeError);
    await assert.rejects(run({ args: [5] }), TypeError);
    assert.equal((await run({ args: ["docx", "help", "ops"], max: 1e9 })).over, true);
    assert.equal(JSON.parse(/** @type {string} */ ((await run({ args: ["--version"] })).stdout)).tool, "documentdriver");
  });
});
