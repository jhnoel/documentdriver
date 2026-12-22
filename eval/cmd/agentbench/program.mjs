// Runs the WebAssembly build of the program on the files of one directory:
//   node program.mjs documentdriver.wasm fonts-directory directory [arguments]
// It is given that directory as /work, its working directory, the fonts as
// /fonts, and nothing else: no other file, no variable, no network, no process.

import { readFileSync } from "node:fs";
import { WASI } from "node:wasi";

const [build, fonts, work, ...args] = process.argv.slice(2);
const wasi = new WASI({
  version: "preview1",
  args: ["documentdriver", ...args],
  env: { PWD: "/work" },
  preopens: { "/work": work, "/fonts": fonts },
  returnOnExit: true,
});
const { instance } = await WebAssembly.instantiate(readFileSync(build), wasi.getImportObject());
process.exitCode = wasi.start(instance);
