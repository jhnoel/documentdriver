// The fonts of the WebAssembly build: files that only calls that measure
// or draw a Visio page load, once. A build that holds its fonts (Go's)
// never asks for them.

import assert from "node:assert/strict";
import { once } from "node:events";
import { readFile, readdir } from "node:fs/promises";
import { createServer } from "node:http";
import { after, before, describe, it } from "node:test";
import { Engine, EngineError, docx, vsdx } from "../documentdriver/index.js";
import { FONTS } from "../documentdriver/lib/fonts.js";
import urls from "../wasm/fonts.js";

const directory = new URL("../../../crates/render_fonts/fonts/", import.meta.url);
const wasm = process.env.DOCUMENTDRIVER_WASM;
if (!wasm) throw new Error("set DOCUMENTDRIVER_WASM to the WebAssembly build (make jssdk does)");
const module = await WebAssembly.compile(await readFile(wasm));
const page = /** @type {const} */ ({ page: "page0", renderer: "svg" });

/** @param {Engine} engine */
const drawing = async (engine) => (await vsdx.create({ ops: [{ op: "object.add", at: "page0", geom: "rect", box: [72, 72, 144, 72], name: "A", html: "<p>Start <b>here</b></p>" }] }, { engine })).document;

const inside = await drawing(new Engine({ wasm: module, fonts: new URL("none/", directory) })).then((d) => d.render(page)).then(() => true, () => false);

/** @param {string} message */
const unread = (message) => (/** @type {any} */ e) => {
  assert(e instanceof EngineError, String(e));
  assert.deepEqual([e.format, e.code], ["vsdx", "io"]);
  assert(e.message.includes("read the fonts: ") && e.message.includes(message), e.message);
  assert.match(String(e.hint), /fonts option/);
  return true;
};

it("are the same in the package, the SDK and the program's sources", async () => {
  const files = (await readdir(directory)).filter((n) => n.endsWith(".ttf")).sort();
  assert.deepEqual(FONTS, files);
  assert.deepEqual(Object.entries(urls).map(([name, url]) => [name, url.href]), files.map((n) => [n, new URL(`../wasm/fonts/${n}`, import.meta.url).href]));
});

describe("fonts outside the program", { skip: inside && "this build has its fonts inside" }, () => {
  /** @type {string[]} */ let asked = [];
  /** What the server does with a font: gives it, or something else. @type {"give" | "refuse" | "page" | "wait"} */ let mode = "give";
  const server = createServer(async (request, response) => {
    asked.push(String(request.url));
    if (mode === "wait") return;
    if (mode === "refuse") return void response.writeHead(404).end();
    response.end(mode === "page" ? "<!doctype html><title>App</title>" : await readFile(new URL(String(request.url).split("/").at(-1) ?? "", directory)));
  });
  let base = "";
  before(async () => {
    await once(server.listen(0, "127.0.0.1"), "listening");
    base = `http://127.0.0.1:${/** @type {any} */ (server.address()).port}`;
  });
  after(() => { server.closeAllConnections(); server.close(); });

  /** An engine whose fonts no other test has loaded. @param {string} path */
  const engine = (path) => { asked = []; return new Engine({ wasm: module, fonts: `${base}/${path}` }); };

  it("are not loaded for anything that needs none", async () => {
    const e = engine("unused");
    const { document } = await docx.create("<p>a</p>", { engine: e });
    await document.read();
    assert.equal((await (await drawing(e)).find("Start")).matches.length, 1);
    assert.deepEqual(asked, []);
  });

  it("are loaded once, by however many calls and engines", async () => {
    const e = engine("once"), same = new Engine({ wasm: module, fonts: `${base}/once` });
    const made = await drawing(e);
    const [a, b, c] = await Promise.all([made.render(page), made.render(page), (await vsdx.open(made.toBytes(), { engine: same })).render(page)]);
    assert.deepEqual(asked.sort(), FONTS.map((n) => `/once/${n}`));
    await made.render(page);
    assert.equal(asked.length, FONTS.length);
    const native = await (await vsdx.open(made.toBytes())).render(page);
    for (const { content } of [a, b, c]) assert.deepEqual(content, native.content);
  });

  it("are an io error when they cannot be read, and are tried again", async () => {
    const e = engine("again"), made = await drawing(e);
    mode = "refuse";
    await assert.rejects(made.render(page), unread("404"));
    mode = "page";
    await assert.rejects(made.render(page), unread("is no font"));
    mode = "give";
    assert.equal(String.fromCharCode(...(await made.render(page)).content.subarray(1, 4)), "PNG");
  });

  it("stop loading for a call that is aborted", async () => {
    const made = await drawing(engine("slow")), controller = new AbortController(), reason = new Error("enough");
    mode = "wait";
    setTimeout(() => controller.abort(reason), 50);
    await assert.rejects(made.render({ ...page, signal: controller.signal }), (e) => e === reason);
    mode = "give";
  });

  it("come from a directory, or from @documentdriver/wasm, which may be missing", async () => {
    const made = await drawing(new Engine({ wasm: module, fonts: directory }));
    assert((await made.render(page)).content.length > 0);
    const lone = await vsdx.open(made.toBytes(), { engine: new Engine({ wasm: module }) });
    await assert.rejects(lone.render(page), unread("@documentdriver/wasm"));
    assert.throws(() => new Engine({ wasm: module, fonts: /** @type {any} */ (true) }), TypeError);
  });
});
