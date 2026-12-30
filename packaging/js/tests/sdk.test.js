// The SDK over each engine: the native program and the WebAssembly
// build must behave the same, so every test here runs on both.

import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import { describe, it } from "node:test";
import { inspect } from "node:util";
import { Engine, EngineError, EngineFailure, docx, help, open, pptx, recognise, version, vsdx, xlsx } from "../documentdriver/index.js";

const deckPath = new URL("../../../testdata/soffice/diagram.pptx", import.meta.url);
const wasm = process.env.DOCUMENTDRIVER_WASM;
if (!wasm) throw new Error("set DOCUMENTDRIVER_WASM to the WebAssembly build (make jssdk does)");
const fonts = new URL("../../../crates/render_fonts/fonts", import.meta.url);
const engines = { native: new Engine(), wasm: new Engine({ wasm, fonts }) };

/** @param {string} code @param {string} [path] */
const refusal = (code, path) => (/** @type {any} */ e) => {
  assert(e instanceof EngineError, String(e));
  assert.equal(e.code, code);
  if (path !== undefined) assert.equal(e.path, path);
  return true;
};

for (const [name, engine] of Object.entries(engines)) {
  describe(name, { concurrency: 2 }, () => {
    const report = async () => (await docx.create({ html: "<h1>Report</h1><p>A draft of a draft.</p><p>-draft end</p>", engine })).document;

    it("says what to use for a method that only other formats have", async () => {
      const doc = /** @type {any} */ (await report());
      await assert.rejects(doc.render("page0"), { name: "TypeError", message: /^a docx document has no render\(\): .*PDF/ });
      const deck = /** @type {any} */ (await pptx.open(deckPath, { engine }));
      await assert.rejects(deck.diff(deck), { name: "TypeError", message: /no diff\(\): compare what `read\(\)` shows/ });
      assert.equal(deck.nothing, undefined);
    });

    it("creates a Word document from HTML, a plan, both or neither", async () => {
      const plan = (/** @type {string} */ at) => /** @type {any} */ ({ ops: [{ op: "paragraph.replace", at, html: "<p>café 報</p>" }] });
      const html = "<p>Ünïcode</p><table><tr><td>b</td></tr></table>";
      const both = await docx.create(plan("table:1/row:1/cell:1"), { html, engine });
      assert.equal(both.change_mode, "direct");
      assert.equal((await both.document.find("Ünïcode")).matches.length, 1);
      assert.equal((await both.document.find("café 報")).matches.length, 1);
      const planned = await docx.create(plan("00000001"), { engine });
      assert.equal((await planned.document.find("café 報")).matches.length, 1);
      const { changed, contents } = await docx.create({ engine });
      assert.deepEqual([changed, contents], [[], { paragraphs: 1, tables: 0, pictures: 0 }]);
      await assert.rejects(docx.create(/** @type {any} */ ({ op: "x", engine })), { name: "TypeError" });
    });

    it("edits a Word document and leaves the original as it was", async () => {
      const doc = await report();
      const { matches } = await doc.find("draft");
      assert.equal(matches.length, 2);
      /** @type {docx.Op[]} */
      const ops = matches.map((/** @type {any} */ m) => ({ op: "text.replace", at: m.at, select: "draft", with: "final", all: true }));
      ops.push({ op: "paragraph.insert", at: matches[1].at, position: "after", html: "<p>Reviewed.</p>", as: "note" });
      ops.push({ op: "comment.add", at: "$note", text: "Check the date" });
      const plan = /** @type {docx.Plan} */ ({ change_mode: "track", author: "Ada", base: doc.base, ops });

      const dry = await doc.applyDryRun(plan);
      assert.deepEqual([dry.dry_run, dry.written, "document" in dry], [true, false, false]);
      const before = doc.toBytes();
      const result = await doc.apply(plan, { changed: "ids" });
      assert.equal(result.written, true);
      assert.equal(result.saved, undefined);
      const edited = result.document;
      assert(edited instanceof docx.Document);
      assert.equal(edited.base, result.new_base);
      assert(result.aliases?.note);
      assert.deepEqual(doc.toBytes(), before);
      assert.equal((await edited.find("draft", { limit: 1 })).matches.length, 0);
      assert.equal((await edited.read({ kind: "comments" })).comments[0].root.text, "Check the date");
      assert.equal((await edited.validate({ against: doc })).valid, true);
      assert.deepEqual((await doc.diff(edited, { changed: "ids" })).changed, result.changed);
      assert.equal((await docx.open(edited.toBytes(), { engine })).base, edited.base);
      await assert.rejects(edited.apply(plan), refusal("stale_base", "base"));
    });

    it("takes a query that looks like a flag, and a boolean flag", async () => {
      const doc = await report();
      assert.equal((await doc.find("-draft")).matches.length, 1);
      assert.equal((await doc.find("DRAFT", { ignoreCase: true })).matches.length, 2);
      assert.equal((await doc.find("DRAFT", { ignoreCase: false })).matches.length, 0);
    });

    it("gives a document of the same bytes for a plan that changes nothing", async () => {
      const deck = await pptx.open(deckPath, { engine });
      const result = await deck.apply({ ops: [{ op: "object.move", at: "slide1/s4", dx: 0 }] });
      assert.equal(result.written, false);
      assert.equal(result.document.base, deck.base);
      assert.deepEqual(result.document.toBytes(), deck.toBytes());
    });

    it("reads and edits a deck, with a file the plan names", async () => {
      const deck = await pptx.open(await readFile(deckPath), { engine });
      const [first] = (await deck.read()).slides;
      assert.equal(first.id, "slide1");
      const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
      const plan = /** @type {const} */ ({ ops: [
        { op: "object.add", at: "slide1", kind: "shape", name: "Box", geom: "rect", box: [10, 10, 100, 50], fill: { hex: "#FF0000" }, as: "b" },
        { op: "text.set", at: "$b", html: "<p>Hi</p>" },
        { op: "object.add", at: "slide1", kind: "picture", name: "Logo", image: "logo.png", box: [0, 0, 100, 100] },
      ] });
      const { document: edited, aliases } = await deck.apply(plan, { files: { "logo.png": png } });
      const at = /** @type {string} */ (aliases?.b);
      assert.match(await edited.xml(at), /^<p:sp>/);
      assert.deepEqual(await edited.xmlBytes(at), new TextEncoder().encode(await edited.xml(at)));
      assert.match(await edited.readSvg({ slide: "slide1" }), /^<svg /);
      assert.deepEqual(await edited.read("slide1"), await edited.read({ slide: "slide1" }));
      const near = await edited.read({ slide: "slide1", region: [0, 0, 120, 70], units: "pt" });
      assert(near.objects.length < (await edited.read({ slide: "slide1" })).objects.length);
      await assert.rejects(deck.apply(plan), EngineError); // no logo.png this time
    });

    it("creates and reads a workbook", async () => {
      const made = await xlsx.create({ ops: [
        { op: "range.set", at: "Sheet1!A1", values: [[1, 2, "=A1+B1"], ["x", null, true]] },
        { op: "sheet.add", name: "Data", as: "d" },
        { op: "cell.set", at: "Data!A1", value: "=SUM(Sheet1!A1:B1)" },
      ] }, { engine });
      assert.deepEqual(made.aliases, { d: "sheet:Data" });
      const { cells } = await made.document.read({ range: "Sheet1!A1:C2" });
      assert.deepEqual((await made.document.read("Sheet1!A1:C2")).cells, cells);
      assert.equal(typeof cells, "object");
      assert.deepEqual((await made.document.find("SUM", { view: "formulas", limit: 5 })).matches, [
        { at: "Data!A1", text: "=SUM(Sheet1!A1:B1)", value: "=SUM(Sheet1!A1:B1)", not_replaceable: "formula" },
      ]);
      assert((await xlsx.create(undefined, { engine })).document instanceof xlsx.Document);
      assert.equal((await xlsx.createDryRun(undefined, { engine })).dry_run, true);
    });

    it("creates a deck", async () => {
      const plan = { ops: [{ op: "slide.add", layout: "slideLayout2", as: "s" }, { op: "text.set", at: "$s/s2", html: "Agenda" }] };
      const { document: deck, aliases } = await pptx.create(/** @type {any} */ (plan), { size: "4:3", accents: "#C0392B", fonts: ["Georgia", "Arial"], engine });
      assert.deepEqual(aliases, { s: "slide1" });
      const slide = await deck.read({ slide: "slide1" });
      assert.deepEqual([slide.size, slide.fonts], [[720, 540], { "+mj-lt": "Georgia", "+mn-lt": "Arial" }]);
      assert.equal((await pptx.createDryRun(undefined, { engine })).dry_run, true);
      await assert.rejects(pptx.create(undefined, { accents: "red", engine }), { path: "--accents" });
    });

    it("draws, and renders to bytes", async () => {
      const { document: drawing } = await vsdx.create({ ops: [
        { op: "object.add", at: "page0", geom: "rect", box: [72, 72, 144, 72], name: "A", html: "<p>Start</p>", as: "a" },
        { op: "prop.add", at: "$a", name: "Cost", type: "number", value: 12.5 },
      ] }, { engine });
      assert.deepEqual(await drawing.read("page0", { units: "in" }), await drawing.read({ page: "page0", units: "in" }));
      assert.deepEqual(await drawing.read(undefined), await drawing.read());
      assert.equal(await drawing.readSvg("page0"), await drawing.readSvg({ page: "page0" }));
      await assert.rejects(drawing.read("page0", { page: "page0" }), /given twice/);
      await assert.rejects(drawing.read(/** @type {any} */ (0)), { name: "TypeError", message: "pageOrMaster is a string, not 0: read() shows the addresses" });
      const picture = await drawing.render({ page: "page0", renderer: "svg", overlay: ["ids"] });
      assert.deepEqual(picture.px, [918, 1188]);
      assert.equal(String.fromCharCode(...picture.content.subarray(1, 4)), "PNG");
    });

    it("opens a document of any format, from any source", async () => {
      const bytes = (await report()).toBytes();
      async function* chunks() { yield bytes.subarray(0, 100); yield bytes.subarray(100); }
      /** @type {any[]} */
      const sources = [bytes, bytes.buffer, new DataView(bytes.buffer), new Blob([bytes]), new Response(bytes), new Blob([bytes]).stream(), chunks()];
      for (const source of sources) assert((await open(source, { engine })) instanceof docx.Document);
      assert((await open(deckPath, { engine })) instanceof pptx.Document);
      assert.equal(await recognise(bytes, { engine }), "docx");
      await assert.rejects(open(new Uint8Array([1, 2, 3]), { engine }), refusal("invalid_document"));
      await assert.rejects(open(new Response("gone", { status: 404 }), { engine }), TypeError);
    });

    it("stops reading a source when the signal aborts, and cancels it", async () => {
      let cancelled = 0;
      const web = new ReadableStream({ cancel() { cancelled++; } });
      const node = new Readable({ read() {} });
      const never = { arrayBuffer: () => new Promise(() => {}) };
      const reason = new Error("enough");
      for (const source of /** @type {any[]} */ ([web, node, never])) {
        const controller = new AbortController();
        setTimeout(() => controller.abort(reason), 20);
        await assert.rejects(docx.open(source, { engine, signal: controller.signal }), (e) => e === reason);
      }
      assert.deepEqual([cancelled, node.destroyed], [1, true]);
      await assert.rejects(docx.open("/nonexistent", { engine, signal: AbortSignal.abort(reason) }), (e) => e === reason);
    });

    it("takes any bytes a stream gives, and nothing else", async () => {
      const bytes = (await report()).toBytes();
      for (const chunk of [new DataView(bytes.buffer), bytes.buffer]) {
        const web = new ReadableStream({ start(c) { c.enqueue(chunk); c.close(); } });
        async function* one() { yield chunk; }
        for (const source of /** @type {any[]} */ ([web, one()])) assert.deepEqual((await docx.open(source, { engine })).toBytes(), bytes);
      }
      async function* text() { yield "PK"; }
      await assert.rejects(docx.open(/** @type {any} */ (text()), { engine }), TypeError);
      assert.equal(await recognise({ arrayBuffer: async () => bytes.buffer }, { engine }), "docx");
      if (name === "native") assert.equal(await recognise({ arrayBuffer: async () => bytes.buffer }), "docx");
    });

    it("does not see a change the caller makes to bytes after opening them", async () => {
      const bytes = (await report()).toBytes();
      const doc = await docx.open(bytes, { engine });
      bytes.fill(0);
      doc.toBytes().fill(0);
      assert.equal((await doc.find("draft")).matches.length, 2);
    });

    it("reports every fault of a plan at once", async () => {
      const doc = await report();
      const wrong = /** @type {any} */ ({ change_mode: "direct", ops: [{ op: "text.replace", at: "00000000" }, { op: "nope" }] });
      await assert.rejects(doc.apply(wrong), (/** @type {any} */ e) => {
        assert(e.errors.length > 1);
        assert.equal(e.format, "docx");
        assert.match(e.path, /^ops\[0\]/);
        return true;
      });
      await assert.rejects(doc.xml("nope"), refusal("not_found"));
      await assert.rejects(doc.apply("{"), refusal("invalid_json"));
    });

    it("names the call to make in a hint", async () => {
      const doc = await report();
      const hint = (/** @type {string} */ text) => (/** @type {any} */ e) => e.hint.includes(text) && e.message.includes(text);
      await assert.rejects(docx.help("text.set", { engine }), hint('run `docx.help("ops")` for the list'));
      await assert.rejects(doc.xml("nope"), hint("run `doc.xml()` for the parts; `doc.read()` gives"));
      await assert.rejects(xlsx.help("freeze", { engine }), hint("run `xlsx.help(operation)`"));
    });

    it("answers help and version", async () => {
      assert.deepEqual((await version({ engine })).formats, ["docx", "pptx", "vsdx", "xlsx"]);
      assert.match(await help("docx", "text.replace", { engine }), /^text\.replace/);
      assert.match(await docx.help("ops", { engine }), /text\.replace/);
      const doc = await report();
      assert.equal(await doc.help(), await docx.help());
      assert.equal(await doc.help("find", "row.insert"), await docx.help("find", "row.insert", { engine }));
      for (const format of [docx, pptx, vsdx, xlsx]) {
        const name = format.Document.format;
        assert.equal((await import(`../documentdriver/${name}.js`))[name].open, format.open);
      }
      assert.match(await help({ engine }), /usage: documentdriver/);
      assert.equal(await help("docx", { engine }), await docx.help());
      for (const [name, format] of /** @type {const} */ ([["word", docx], ["excel", xlsx], ["powerpoint", pptx], ["visio", vsdx]])) {
        assert.equal(await help(name, "read", { engine }), await format.help("read", { engine }));
        assert.equal(await engine.help(name), await engine.help(format.Document.format));
      }
      assert.equal(await help("docx", "find", { engine }), await docx.help("find", { engine }));
      await assert.rejects(help("odt", { engine }), refusal("usage"));
      await assert.rejects(docx.help("nope", { engine }), refusal("usage"));
      const both = `${await docx.help("find", { engine })}\n${await docx.help("row.insert", { engine })}`;
      assert.equal(await docx.help("find", "row.insert", { engine }), both);
      assert.equal(await help("docx", "find", "row.insert", { engine }), both);
      await assert.rejects(docx.help("rows.insert", "row.delete", { engine }), (/** @type {any} */ e) => {
        const [{ name, usage, caption }] = e.suggestions;
        return e.errors.length === 1 && name === "row.insert" && caption && e.message.includes(`\n  row.insert: ${usage}: `);
      });
      await assert.rejects(docx.help("nope", "neither", { engine }), (/** @type {any} */ e) => e.errors.length === 2);
    });

    it("says nothing in help() that only a command line takes", async () => {
      for (const [format, sdk] of /** @type {[string, any][]} */ (Object.entries({ docx, pptx, vsdx, xlsx }))) {
        const methods = (await sdk.help()).match(/^ {2}(?:doc|\w+)\.\w+(?=\()/gm).map((/** @type {string} */ m) => m.split(".")[1]);
        const ops = (await sdk.help("ops", { engine })).match(/^\w+\.\w+/gm);
        assert(methods.length > 4 && ops.length > 4, format);
        for (const topic of [undefined, "ops", ...methods, ...ops]) {
          const text = await sdk.help(topic, { engine });
          assert.doesNotMatch(text, /(?<![\w-])(?<!var\()--[a-z]|\s-o\b|\bdocumentdriver \w|\bstdin\b/, `${format} ${topic}`);
        }
      }
    });

    it("finds text in a deck, at the address text.replace takes", async () => {
      const deck = await pptx.open(deckPath, { engine });
      const { text } = (await deck.find("")).matches.find((/** @type {any} */ m) => /^[A-Za-z]+$/.test(m.text));
      const { matches } = await deck.find(text.toUpperCase(), { ignoreCase: true, slide: "slide1", limit: 1 });
      assert.deepEqual(matches, [{ at: matches[0].at, text }]);
      const { document } = await deck.apply({ ops: [{ op: "text.replace", at: matches[0].at, select: text, with: "Found" }] });
      assert.deepEqual((await document.find("Found")).matches, [{ at: matches[0].at, text: "Found" }]);
    });

    it("says in help() how to work, with an example that runs and operations that exist", async () => {
      const rename = /** @type {xlsx.Op} */ ({ op: "sheet.rename", at: "sheet:Sheet1", name: "Budget" });
      const box = /** @type {vsdx.Op} */ ({ op: "object.add", at: "page0", geom: "rect", box: [60, 60, 100, 50], name: "Web" });
      const deck = await pptx.open(deckPath, { engine }), { objects } = await deck.read({ slide: "slide1" });
      const shape = objects.find((/** @type {any} */ o) => o.kind === "shape" && o.html).id;
      const inputs = {
        docx: (await docx.create({ html: "<p>Mend teh roof.</p>", engine })).document,
        pptx: (await deck.apply({ ops: [{ op: "object.set", at: shape, name: "API" }] })).document,
        vsdx: (await vsdx.create({ ops: [box] }, { engine })).document,
        xlsx: (await xlsx.create({ ops: [rename] }, { engine })).document,
      };
      const plans = /** @type {Record<string, any>} */ ({
        pptx: { ops: [{ op: "slide.add", layout: "slideLayout7", as: "s" }, { op: "object.add", at: "$s", kind: "shape", name: "API", geom: "rect", box: [90, 120, 120, 48], html: "<p>API</p>" }] },
        vsdx: { ops: [box] },
        xlsx: { ops: [rename] },
      });
      const dir = await mkdtemp(join(tmpdir(), "documentdriver-help-"));
      try {
        for (const [format, sdk] of /** @type {[keyof typeof inputs, any][]} */ (Object.entries({ docx, pptx, vsdx, xlsx }))) {
          const text = await sdk.help();
          const example = text.match(/^const doc = [^]*?\n\n/m)[0];
          const file = example.match(/open\("(.*?)"\)/)[1];
          await inputs[format].save(join(dir, file));
          const code = example.replace(/"(\w+\.\w+)"(?=\))/g, (/** @type {string} */ _, /** @type {string} */ f) => JSON.stringify(join(dir, f)));
          // What the comment on the first line gives as the other way to a document runs too.
          const made = example.match(/\/\/ or (\(.*)/)?.[1];
          assert.equal(made !== undefined, format in plans, format);
          for (const start of made ? [code, code.replace(/await \w+\.open\(.*?\);/, () => `${made};`)] : [code]) {
            const run = new (/** @type {any} */ (async () => {}).constructor)(format, "plan", `${start}\nreturn r;`);
            const own = { open: (/** @type {string} */ path) => sdk.open(path, { engine }), create: (/** @type {any} */ plan) => sdk.create(plan, { engine }) };
            const r = await run({ ...sdk, ...own }, plans[format]);
            assert.equal(r.written, true, format);
            assert.equal((await sdk.open(join(dir, `out.${format}`), { engine })).base, r.new_base);
          }
          const listed = await sdk.help("ops", { engine });
          const named = text.split("Common operations:")[1].match(/\b[a-z]+\.[a-z_]+\b/g).filter((/** @type {string} */ n) => !n.startsWith(format));
          assert(named.length > 5);
          for (const op of named) assert(new RegExp(`^${op.replace(".", "\\.")}\\b`, "m").test(listed), `${format}: ${op}`);
        }
      } finally {
        await rm(dir, { recursive: true });
      }
    });

    it("limits what a call may print", async () => {
      const small = new Engine({ ...(name === "wasm" ? { wasm } : {}), maxResult: 1000 });
      await assert.rejects(docx.help("ops", { engine: small }), (/** @type {any} */ e) => e instanceof EngineFailure && /maxResult/.test(e.message));
    });

    it("runs calls side by side", async () => {
      const doc = await report();
      const counts = await Promise.all(Array.from({ length: 12 }, async (_, i) => (await doc.find(i % 2 ? "draft" : "Report")).matches.length));
      assert.deepEqual(counts, Array.from({ length: 12 }, (_, i) => (i % 2 ? 2 : 1)));
    });
  });
}

describe("both engines", () => {
  it("make the same document, byte for byte", async () => {
    const plan = { ops: [{ op: "range.set", at: "Sheet1!A1", values: [[1, "x"]] }] };
    const source = (await xlsx.create(undefined, { engine: engines.native })).document;
    const [a, b] = await Promise.all(Object.values(engines).map(async (engine) => (await (await xlsx.open(source.toBytes(), { engine })).apply(/** @type {any} */ (plan))).document));
    assert.equal(a.base, b.base);
  });

  it("take each other's documents", async () => {
    const one = (await docx.create({ html: "<p>a</p>", engine: engines.native })).document;
    const two = (await docx.create({ html: "<p>b</p>", engine: engines.wasm })).document;
    assert((await one.diff(two)).changed.length > 0);
    assert((await two.diff(one)).changed.length > 0);
  });
});

describe("a malformed call", () => {
  it("may give the address by name", async () => {
    const deck = /** @type {any} */ (await pptx.open(deckPath));
    const shape = "slide1/s4";
    for (const place of [{ slide: "slide1" }, { at: "slide1" }]) assert.deepEqual(await deck.read({ ...place, ids: [shape] }), await deck.read("slide1", { ids: [shape] }));
    for (const place of [{ address: shape }, { at: shape }]) assert.equal(await deck.xml(place), await deck.xml(shape));
    assert.deepEqual(await deck.find({ query: "a", ignoreCase: true }), await deck.find("a", { ignoreCase: true }));
    const doc = /** @type {any} */ ((await docx.create({ html: "<p>a</p>" })).document);
    await assert.rejects(doc.read({ at: "x" }), /no option "at": it has kind, view, limit, offset, around, ids, layout, signal/);
    assert.equal(await doc.xml({ signal: undefined }), await doc.xml());
  });

  it("says what to write", async () => {
    const deck = /** @type {any} */ (await pptx.open(deckPath));
    /** @type {Array<[() => Promise<unknown>, string]>} */
    const calls = [
      [() => deck.find({ ignoreCase: true }), "find takes query before the options: find(query, { ... })"],
      [() => deck.find("a", { ignore_case: true }), 'find has no option "ignore_case": write ignoreCase'],
      [() => deck.find("a", { regex: true }), 'find has no option "regex": it looks for the text as it is, not for a pattern'],
      [() => deck.read({ pretty: true }), 'read has no option "pretty": a result is an object: JSON.stringify(result, null, 1) prints it'],
      [() => deck.read("slide1", { at: "slide1" }), 'read has no option "at": it has slide, detail, ids, region, units, signal'],
      ...["o", "-o", "out", "output"].map((name) => /** @type {[() => Promise<unknown>, string]} */ ([() => deck.apply({ ops: [] }, { [name]: "x" }), `apply has no option "${name}": the result's document has save(path)`])),
      [() => deck.apply({ ops: [] }, { dryRun: true }), 'apply has no option "dryRun": applyDryRun() makes no document'],
      [() => pptx.create({ ops: [] }, /** @type {any} */ ({ "dry-run": true })), 'create has no option "dry-run": createDryRun() makes no document'],
    ];
    for (const [call, message] of calls) await assert.rejects(call, { name: "TypeError", message });
  });

  it("is a TypeError, before the program runs", async () => {
    const doc = (await docx.create({ html: "<p>a</p>" })).document;
    const deck = await pptx.open(deckPath);
    /** @type {Array<() => Promise<unknown>>} */
    const calls = [
      () => doc.find(/** @type {any} */ (1)),
      () => doc.find("a", /** @type {any} */ ({ ignorecase: true })),
      () => doc.find("a", /** @type {any} */ ({ ignoreCase: "yes" })),
      () => doc.find("a", /** @type {any} */ ({ engine: new Engine() })),
      () => doc.find("a\0b"),
      () => doc.read(/** @type {any} */ ({ view: "final\0" })),
      () => deck.apply({ ops: [] }, { files: { ["x".repeat(256)]: new Uint8Array() } }),
      () => doc.diff(/** @type {any} */ (deck)),
      () => doc.apply(/** @type {any} */ ([])),
      () => doc.apply(/** @type {any} */ (undefined)),
      () => deck.read({ slide: "slide1", ids: [] }), // an empty filter is not "no filter"
      () => deck.read({ slide: "slide1", region: /** @type {any} */ ([0, NaN, 1, 1]) }),
      () => deck.apply({ ops: [] }, { files: { "../x": new Uint8Array() } }),
      () => docx.open(/** @type {any} */ (5)),
      () => docx.open(new Uint8Array(), /** @type {any} */ ({ timeout: 5 })),
    ];
    for (const call of calls) await assert.rejects(call, TypeError, String(call));
    for (const options of [{ timeout: 0 }, { timeout: "1" }, { maxResult: -1 }, { workers: 2 }, { wasm: true, binary: "x" }]) {
      assert.throws(() => new Engine(/** @type {any} */ (options)), TypeError, JSON.stringify(options));
    }
    assert.throws(() => new /** @type {any} */ (docx.Document)(), TypeError);
    // A mistake in a plan is the program's to report, not the SDK's.
    assert.equal(JSON.stringify(doc), JSON.stringify({ format: "docx", base: doc.base, methods: "await document.save(path), document.toBytes()" }));
  });
});

it("a printed document names the methods that give its bytes", async () => {
  const made = await docx.create({ html: "<p>a</p>" });
  assert.equal(Object.keys(made)[0], "document");
  assert.match(inspect(made), /docx document sha256:\w+, with the methods save\(\), toBytes\(\), help\(\), read\(\)[^\n]*xmlBytes\(\),\n/);
  assert(Object.getOwnPropertyNames(Object.getPrototypeOf(made.document)).includes("save"));
});
