// embed.js inside QuickJS compiled to WebAssembly: an engine with the
// language and no platform, in which the package's modules could not
// load. The host is this process.

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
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
 */
async function inside(host, body) {
  const vm = await QuickJS.create({ wasm: guest, memoryLimit: 64 << 20 });
  try {
    const object = vm.newObject();
    for (const [name, f] of Object.entries(host)) {
      vm.setProp(object, name, vm.newFunction(name, (/** @type {any[]} */ ...args) => vm.hostToHandle(f(...args.map((a) => vm.dump(a))))));
    }
    vm.setProp(vm.global, "host", object);
    vm.setProp(vm.global, "embed", vm.evalCode(script, "embed.js"));
    const promise = vm.evalCode(`(async () => { const dd = embed(host); const { docx, pptx, vsdx, xlsx } = dd; ${body} })()`, "script.js");
    vm.executePendingJobs();
    const ended = await vm.resolvePromise(promise);
    if ("error" in ended) throw new Error(`in QuickJS: ${ended.error.toString()}\n${ended.error.getProp("stack").toString()}`);
    return vm.dump(ended.value);
  } finally {
    vm.dispose();
  }
}

/** @type {string} */ let dir;
before(async () => { dir = await mkdtemp(join(tmpdir(), "jssdk-test-")); });
after(() => rm(dir, { recursive: true }));

for (const [name, engine] of Object.entries({ native: new Engine(), wasm: new Engine({ wasm: process.env.DOCUMENTDRIVER_WASM }) })) {
  describe(`in QuickJS, over the ${name} engine`, { concurrency: 2 }, () => {
    const host = {
      run: (/** @type {any} */ request) => engine.run(request),
      sha256: (/** @type {Uint8Array} */ b) => createHash("sha256").update(b).digest("hex"),
      readFile: async (/** @type {string} */ path) => new Uint8Array(await readFile(join(dir, path))),
      writeFile: (/** @type {string} */ path, /** @type {Uint8Array} */ b) => writeFile(join(dir, path), b),
    };

    it("edits a document read and saved by path, as the package does", async () => {
      const { document } = await docx.create("<p>Ünïcode 報 draft</p><p>other</p>", { engine });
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
        const { document } = await docx.create("<p>a</p>");
        const said = [];
        for (const call of [() => document.xml("nope"), () => document.apply("{"), () => document.save("a"), () => docx.open("a"), () => document.find("a", { ignorecase: true }), () => docx.open(new Uint8Array(3), { engine: new dd.Engine({ wasm: true }) }).then((d) => d.read())]) {
          await call().then(() => said.push("ok"), (e) => said.push(e instanceof dd.EngineError ? e.code : e.name));
        }
        return said;`), ["not_found", "invalid_json", "TypeError", "TypeError", "TypeError", "TypeError"]);
    });
  });
}

describe("the parts of embed.js", () => {
  it("hash as SHA-256 does, at every length around a block's", () => {
    for (const n of [0, 1, 55, 56, 63, 64, 65, 119, 120, 1000, 100_003]) {
      const bytes = Uint8Array.from({ length: n }, (_, i) => (i * 31) & 255);
      assert.equal(sha256(bytes), createHash("sha256").update(bytes).digest("hex"), String(n));
    }
  });

  it("run only requests of the right form", async () => {
    const engine = new Engine({ maxResult: 1000 });
    const run = (/** @type {any} */ r) => engine.run(r);
    await assert.rejects(run({ args: ["--version"], files: [["../x", new Uint8Array()]] }), TypeError);
    await assert.rejects(run({ args: [5] }), TypeError);
    assert.equal((await run({ args: ["docx", "help", "ops"], max: 1e9 })).over, true);
    assert.equal(JSON.parse(/** @type {string} */ ((await run({ args: ["--version"] })).stdout)).tool, "documentdriver");
  });
});
