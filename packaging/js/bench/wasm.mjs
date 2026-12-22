// Measures WebAssembly builds of the program in Node, for
// docs/rust-sdk-wasm.md: size, compiling, the first call and later calls.
//
//   node packaging/js/bench/wasm.mjs [--size] [--fonts=DIR] BUILD.wasm...
//
// --size also compresses each build, which takes up to a minute.
// --fonts gives a build with external fonts its directory of fonts. A
// build that can be called again is also measured in one kept instance,
// whose answers must equal those of a fresh one.

import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { basename, join } from "node:path";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";
import { execute } from "../documentdriver/lib/wasi.js";

const given = process.argv.slice(2);
const fontsDir = given.find((a) => a.startsWith("--fonts="))?.slice(8);
const fonts = fontsDir ? readdirSync(fontsDir).map((n) => [`/fonts/${n}`, new Uint8Array(readFileSync(join(fontsDir, n)))]) : [];
const first = given.includes("--first");
const builds = given.filter((a) => !a.startsWith("--"));

const median = (a) => a.sort((x, y) => x - y)[a.length >> 1];
const text = (b) => new TextDecoder().decode(b);

/** Runs one command; "<doc>" in args is the document's path. */
async function call(module, args, { doc, stdin = "", kept } = {}) {
  const files = [...(doc ? [["/doc/0", doc]] : []), ...(args[0] === "vsdx" ? fonts : [])];
  const r = await execute(module, { args: args.map((a) => (a === "<doc>" ? "/doc/0" : a)), files, dirs: ["/doc", "/tmp", "/fonts"], dir: "/work", stdin: new TextEncoder().encode(stdin), max: 1 << 30, out: "/doc/out" }, kept);
  if (r.code) throw new Error(`${args.join(" ")}: ${text(r.stderr)}`);
  return r;
}

const paragraphs = (n) => Array.from({ length: n }, (_, i) => `<p>${"The parties agree to the terms of schedule ".repeat(1 + (i * 7) % 6)}<b>${i}</b>.</p>`).join("\n");
const shapes = JSON.stringify({ ops: [{ op: "object.add", at: "page0", geom: "rect", box: [72, 72, 144, 72], name: "A", html: "<p>Start</p>" }] });

if (first) { // in a process of its own: what a page or a new process waits for
  const bytes = readFileSync(builds[0]), start = performance.now();
  const module = await WebAssembly.compile(bytes), compiled = performance.now();
  await call(module, ["docx", "create", "--dry-run", "--", "-"], { stdin: "<p>a</p>" }).catch(() => call(module, ["help"]));
  console.log(JSON.stringify([compiled - start, performance.now() - compiled]));
} else for (const build of builds) {
  const bytes = readFileSync(build), module = await WebAssembly.compile(bytes);
  const starts = Array.from({ length: 5 }, () => JSON.parse(execFileSync(process.execPath, [import.meta.filename, "--first", build], { encoding: "utf8" })));
  const mb = (n) => (n / 1e6).toFixed(2);
  const row = { MB: mb(bytes.length), "compile ms": median(starts.map((s) => s[0])).toFixed(0), "first call ms": median(starts.map((s) => s[1])).toFixed(0) };
  if (given.includes("--size")) Object.assign(row, { gzip: mb(gzipSync(bytes, { level: 9 }).length), brotli: mb(brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_LGWIN]: 24 } }).length) });
  const formats = JSON.parse(text((await call(module, ["--version"])).stdout)).formats;
  const measured = [];
  if (formats.includes("docx")) {
    const [small, large] = await Promise.all([1, 5000].map(async (n) => (await call(module, ["docx", "create", "--out=/doc/out", "--", "-"], { stdin: paragraphs(n) })).out));
    measured.push(["read small", 60, ["docx", "read", "--", "<doc>"], { doc: small }], ["read 5,000", 7, ["docx", "read", "--", "<doc>"], { doc: large }]);
  }
  if (formats.includes("vsdx")) measured.push(["draw page", 7, ["vsdx", "render", "--page=page0", "--renderer=svg", "--out=/doc/out", "--", "<doc>"], { doc: (await call(module, ["vsdx", "create", "--out=/doc/out", "--", "-"], { stdin: shapes })).out }]);
  const again = WebAssembly.Module.exports(module).some((e) => e.name === "__main_void");
  for (const [name, n, args, request] of measured) {
    const want = text((await call(module, args, request)).stdout);
    for (const kept of again ? [undefined, {}] : [undefined]) {
      const times = [];
      for (let i = 0; i < n + 3; i++) {
        const start = performance.now(), r = await call(module, args, { ...request, kept });
        if (i >= 3) times.push(performance.now() - start);
        if (text(r.stdout) !== want) throw new Error(`${name}: another answer on call ${i}`);
      }
      row[`${name}${kept ? " (kept)" : ""} ms`] = median(times).toFixed(1);
    }
  }
  console.log(basename(build), JSON.stringify(row));
}
