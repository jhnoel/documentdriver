// Runs a WebAssembly build of the program as a command, for parity:
//   node wasm.mjs documentdriver.wasm [arguments]
// It is given the files, the environment and the streams of this process.

import { readFileSync } from "node:fs";
import { WASI } from "node:wasi";

const [build, ...args] = process.argv.slice(2);
const wasi = new WASI({
  version: "preview1",
  args: ["documentdriver", ...args],
  env: { ...process.env, PWD: process.cwd() }, // WASI has no working directory: the program enters $PWD
  preopens: { "/": "/" },
  returnOnExit: true,
});
const { instance } = await WebAssembly.instantiate(readFileSync(build), wasi.getImportObject());
process.exitCode = wasi.start(instance);
