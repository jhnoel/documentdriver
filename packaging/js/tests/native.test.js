// What only the native engine has: processes, private files and paths.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmod, mkdtemp, mkdir, readdir, readFile, readlink, rm, stat, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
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

  it("stops a call whose program ended and left its pipes to another", async () => {
    const engine = await fake("gone", "sleep 5 &\necho '{}'", { timeout: 300 });
    const start = performance.now();
    await assert.rejects(engine.version(), EngineTimeout);
    const reason = new Error("enough");
    const controller = new AbortController();
    setTimeout(() => controller.abort(reason), 200);
    await assert.rejects((await fake("gone2", "sleep 5 &\necho '{}'")).version({ signal: controller.signal }), (e) => e === reason);
    assert(performance.now() - start < 3000);
  });

  it("takes relative paths, from where the engine is made", async () => {
    await fake("near", "echo '{\"near\":true}'");
    const engine = new Engine({ binary: relative(process.cwd(), join(dir, "near")), scratch: relative(process.cwd(), scratch) });
    assert.deepEqual(await engine.version(), { near: true });
    const { document: doc } = await docx.create({ html: "<p>a</p>", engine: new Engine({ scratch: relative(process.cwd(), scratch) }) });
    assert.equal((await doc.read()).format, "docx");
  });

  it("fails each call, not the process, when no more files can be opened", () => {
    const script = `import { docx, EngineFailure } from ${JSON.stringify(new URL("../documentdriver/index.js", import.meta.url).href)};
      const { document } = await docx.create({ html: "<p>a</p>" });
      const all = await Promise.allSettled(Array.from({ length: 120 }, () => document.read()));
      const failed = all.filter((r) => r.status === "rejected");
      const odd = failed.find((r) => !(r.reason instanceof EngineFailure || r.reason.name === "EngineError"));
      if (odd) throw odd.reason;
      console.log(failed.length > 0);`;
    const out = execFileSync("/bin/sh", ["-c", 'ulimit -n 100; exec "$0" --input-type=module -e "$1"', process.execPath, script], { timeout: 50_000, encoding: "utf8", env: { ...process.env, TMPDIR: scratch } });
    assert.equal(out, "true\n");
  });

  it("reports arguments the system does not take", async () => {
    const { document: doc } = await docx.create({ html: "<p>a</p>" });
    // Linux takes 128 KiB in one argument, macOS 1 MiB in all.
    await assert.rejects(doc.find("q".repeat(2_000_000)), (/** @type {any} */ e) => e instanceof EngineFailure || process.platform === "win32");
  });

  it("finds the WebAssembly build by file URL, as text too", async () => {
    const url = pathToFileURL(/** @type {string} */ (process.env.DOCUMENTDRIVER_WASM));
    for (const wasm of [url, url.href]) assert.equal((await new Engine({ wasm }).version()).tool, "documentdriver");
  });

  it("stops a call when its signal aborts, with the signal's reason", async () => {
    const engine = await fake("slow2", "exec sleep 60");
    const reason = new Error("changed my mind");
    const controller = new AbortController();
    const call = engine.version({ signal: controller.signal });
    setTimeout(() => controller.abort(reason), 50);
    await assert.rejects(call, (e) => e === reason);
    await assert.rejects(engine.version({ signal: AbortSignal.abort(reason) }), (e) => e === reason);
    await assert.rejects(docx.create({ html: "<p>a</p>", signal: AbortSignal.abort() }), { name: "AbortError" });
  });

  it("reports a program that breaks, cannot run or prints no JSON", async () => {
    for (const script of ["echo oops >&2; exit 3", "kill -9 $$", "echo not json"]) {
      await assert.rejects((await fake("broken", script)).version(), EngineFailure, script);
    }
    await assert.rejects((await fake("chatty", "yes", { maxResult: 100_000 })).version(), /maxResult/);
    await assert.rejects(new Engine({ binary: join(dir, "absent"), scratch }).version(), (/** @type {any} */ e) => e instanceof EngineFailure && !e.message.includes("glibc"));
    // As a program for glibc is on a system without it: there, but its loader is not.
    const orphan = join(dir, "orphan");
    await writeFile(orphan, "#!/no/such/loader\n", { mode: 0o755 });
    await assert.rejects(new Engine({ binary: orphan, scratch }).version(), process.platform === "linux" ? /lacks the glibc.*-musl/ : EngineFailure);
  });

  it("gives the program only the environment it is told to", async () => {
    process.env.JSSDK_SECRET = "x";
    const engine = await fake("env", `printf '{"env":"%s"}' "$(/usr/bin/env | /usr/bin/cut -d= -f1 | /usr/bin/sort | /usr/bin/tr '\\n' ' ')"`, { inherit: ["HOME"], env: { MINE: "1" } });
    const names = /** @type {any} */ (await engine.version()).env.split(" ").filter((/** @type {string} */ n) => !["PWD", "SHLVL", "_", "OLDPWD", ""].includes(n));
    assert.deepEqual(names, ["HOME", "MINE", "TMPDIR"]);
  });

  it("saves over a file at once, keeping its mode and a link to it", async () => {
    const { document: doc } = await docx.create({ html: "<p>a</p>" });
    const path = join(dir, "a.docx"), link = join(dir, "link.docx");
    await doc.save(path);
    await chmod(path, 0o640);
    await symlink("a.docx", link);
    const { document: next } = await docx.create({ html: "<p>b</p>" });
    await next.save(pathToFileURL(link));
    assert.equal(await readlink(link), "a.docx");
    assert.equal((await stat(path)).mode & 0o777, 0o640);
    assert.equal((await docx.open(path)).base, next.base);
    assert.deepEqual((await readdir(dir)).filter((n) => n.startsWith(".documentdriver-")), []);
    await doc.save(join(dir, "报".repeat(80) + ".docx")); // 245 bytes
    await assert.rejects(doc.save(join(dir, "none", "a.docx")), { code: "ENOENT" });
    await assert.rejects(doc.save(dir), { code: "EISDIR" });
  });

  it("does not keep a process running, and works from CommonJS", { skip: !process.features.require_module && "this Node cannot require() a module" }, () => {
    const script = `const { docx } = require(${JSON.stringify(new URL("../documentdriver/index.js", import.meta.url).pathname)});
      docx.create({ html: "<p>a</p>" }).then(({ document }) => document.read()).then((r) => console.log(r.format));`;
    assert.equal(execFileSync(process.execPath, ["--no-warnings", "-e", script], { timeout: 20_000, encoding: "utf8" }), "docx\n");
  });
});
