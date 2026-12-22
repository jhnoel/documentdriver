// Runs a WebAssembly build of the program as a command, for parity:
//   node wasm.mjs documentdriver.wasm fonts-directory [arguments]
// It is given the fonts as /fonts, and the files, the environment and the streams of this process.

import { readFileSync } from "node:fs";
import { WASI } from "node:wasi";

const [build, fonts, ...args] = process.argv.slice(2);
const wasi = new WASI({
  version: "preview1",
  args: ["documentdriver", ...args],
  env: { ...process.env, PWD: process.cwd() }, // WASI has no working directory: the program enters $PWD
  preopens: { "/": "/", "/fonts": fonts },
  returnOnExit: true,
});
const { instance } = await WebAssembly.instantiate(readFileSync(build), wasi.getImportObject());
process.exitCode = wasi.start(instance);
