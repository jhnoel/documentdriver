// Checks the installed npm packages (make jssdk-smoke): the native
// program and the WebAssembly build are found with no setting, report
// the release's version, and make and edit a document alike.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { rmSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";

const [, , wanted] = process.argv;
const { Engine, docx, version } = await import("documentdriver");
const { open } = await import("documentdriver/docx");

/** @param {any} [engine] */
async function check(engine) {
  assert.equal((await version({ engine })).version, wanted);
  const { document } = await docx.create("<p>A draft.</p>", { engine });
  const { matches: [match] } = await document.find("draft");
  const { document: edited } = await document.apply({ change_mode: "direct", ops: [{ op: "text.replace", at: match.id, select: "draft", with: "final" }] });
  assert.equal((await (await open(edited.toBytes(), { engine })).find("final")).matches.length, 1);
  return document.base;
}

if (process.argv[3]) {
  await check();
  console.log("ok the WebAssembly build where there is no native program");
} else {
  await check();
  console.log("ok the native program");
  await check(new Engine({ wasm: true }));
  console.log("ok the WebAssembly build");
  // Where the platform has no package, the default engine is the WebAssembly build: seen by a new process, as Node remembers where a package was.
  rmSync(dirname(createRequire(import.meta.url).resolve(`@documentdriver/${process.platform}-${process.arch}/package.json`)), { recursive: true });
  execFileSync(process.execPath, [fileURLToPath(import.meta.url), wanted, "again"], { stdio: "inherit" });
}
