// What only the native engine has: processes, private files and paths.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmod, mkdtemp, mkdir, readdir, readFile, readlink, rm, stat, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import { pathToFileURL } from "node:url";
import { Engine, EngineFailure, EngineTimeout, docx } from "../documentdriver/index.js";

describe("native", () => {
  /** @type {string} */ let dir;
  /** @type {string} */ let scratch;
  before(async () => {
    dir = await mkdtemp(join(tmpdir(), "jssdk-test-"));
    await mkdir((scratch = join(dir, "scratch")));
  });
  after(async () => {
    assert.deepEqual(await readdir(scratch), [], "a call left files behind");
    await rm(dir, { recursive: true });
  });
  /** An engine whose program is a shell script. @param {string} name @param {string} script @param {object} [options] */
  const fake = async (name, script, options) => {
    const binary = join(dir, name);
    await writeFile(binary, `#!/bin/sh\n${script}\n`, { mode: 0o755 });
    return new Engine({ binary, scratch, ...options });
  };
  const alive = (/** @type {number} */ pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };

  it("stops a call at its time limit, and what holds its pipes does not delay it", async () => {
    const pidFile = join(dir, "pid");
    const engine = await fake("slow", `echo $$ > '${pidFile}'\nsleep 5 &\nexec sleep 60`, { timeout: 300 });
    const start = performance.now();
    await assert.rejects(engine.version(), EngineTimeout);
    assert(performance.now() - start < 3000);
    assert.equal(alive(Number(await readFile(pidFile, "utf8"))), false);
  });

  it("stops a call when its signal aborts, with the signal's reason", async () => {
    const engine = await fake("slow2", "exec sleep 60");
    const reason = new Error("changed my mind");
    const controller = new AbortController();
    const call = engine.version({ signal: controller.signal });
    setTimeout(() => controller.abort(reason), 50);
    await assert.rejects(call, (e) => e === reason);
    await assert.rejects(engine.version({ signal: AbortSignal.abort(reason) }), (e) => e === reason);
    await assert.rejects(docx.create("<p>a</p>", { signal: AbortSignal.abort() }), { name: "AbortError" });
  });

  it("reports a program that breaks, cannot run or prints no JSON", async () => {
    for (const script of ["echo oops >&2; exit 3", "kill -9 $$", "echo not json"]) {
      await assert.rejects((await fake("broken", script)).version(), EngineFailure, script);
    }
    await assert.rejects((await fake("chatty", "yes", { maxResult: 100_000 })).version(), /maxResult/);
    await assert.rejects(new Engine({ binary: join(dir, "absent"), scratch }).version(), EngineFailure);
  });

  it("gives the program only the environment it is told to", async () => {
    process.env.JSSDK_SECRET = "x";
    const engine = await fake("env", `printf '{"env":"%s"}' "$(/usr/bin/env | /usr/bin/cut -d= -f1 | /usr/bin/sort | /usr/bin/tr '\\n' ' ')"`, { inherit: ["HOME"], env: { MINE: "1" } });
    const names = /** @type {any} */ (await engine.version()).env.split(" ").filter((/** @type {string} */ n) => !["PWD", "SHLVL", "_", "OLDPWD", ""].includes(n));
    assert.deepEqual(names, ["HOME", "MINE", "TMPDIR"]);
  });

  it("saves over a file at once, keeping its mode and a link to it", async () => {
    const { document: doc } = await docx.create("<p>a</p>");
    const path = join(dir, "a.docx"), link = join(dir, "link.docx");
    await doc.save(path);
    await chmod(path, 0o640);
    await symlink("a.docx", link);
    const { document: next } = await docx.create("<p>b</p>");
    await next.save(pathToFileURL(link));
    assert.equal(await readlink(link), "a.docx");
    assert.equal((await stat(path)).mode & 0o777, 0o640);
    assert.equal((await docx.open(path)).base, next.base);
    assert.deepEqual((await readdir(dir)).filter((n) => n.startsWith(".a")), []);
    await assert.rejects(doc.save(join(dir, "none", "a.docx")), { code: "ENOENT" });
    await assert.rejects(doc.save(dir), { code: "EISDIR" });
  });

  it("does not keep a process running, and works from CommonJS", { skip: !process.features.require_module && "this Node cannot require() a module" }, () => {
    const script = `const { docx } = require(${JSON.stringify(new URL("../documentdriver/index.js", import.meta.url).pathname)});
      docx.create("<p>a</p>").then(({ document }) => document.read()).then((r) => console.log(r.format));`;
    assert.equal(execFileSync(process.execPath, ["--no-warnings", "-e", script], { timeout: 20_000, encoding: "utf8" }), "docx\n");
  });
});
