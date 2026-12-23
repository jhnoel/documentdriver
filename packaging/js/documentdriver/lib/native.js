// The backend over the native program: one process per call, in a
// private directory that is gone when the call ends.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve as absolute } from "node:path";
import { EngineFailure, EngineTimeout } from "./errors.js";

/**
 * @param {string} binary
 * @param {{inherit: readonly string[], env: Record<string, string>, scratch?: string}} options
 * @returns {import("./core.js").Backend}
 */
export function nativeBackend(binary, { inherit, env, scratch }) {
  return async ({ args, stdin, files, out, ...limits }) => {
    limits.signal?.throwIfAborted();
    const dir = await mkdtemp(join(absolute(scratch ?? tmpdir()), "documentdriver-")).catch(noFiles);
    try {
      const work = join(dir, "work"), temp = join(dir, "tmp"), made = join(dir, "out");
      await all([mkdir(work), mkdir(temp)]);
      /** @type {Promise<unknown>[]} */ const writes = [];
      const put = (/** @type {string} */ path, /** @type {Uint8Array} */ bytes) => {
        writes.push(writeFile(path, bytes, { mode: 0o600, flag: "wx" }));
        return path;
      };
      const argv = args.map((a, i) => (typeof a === "string" ? a : put(join(dir, `doc${i}`), a)));
      for (const [name, bytes] of files) put(join(work, name), bytes);
      await all(writes);
      if (out) argv.splice(argv.indexOf("--"), 0, `--out=${made}`);
      /** @type {Record<string, string>} */ const whole = {};
      for (const name of inherit) {
        const value = process.env[name];
        if (value !== undefined) whole[name] = value;
      }
      const ended = await run(binary, argv, { cwd: work, env: { ...whole, ...env, TMPDIR: temp } }, stdin, limits);
      return { ...ended, out: out && ended.code === 0 ? await readIfMade(made) : undefined };
    } finally {
      await rm(dir, { recursive: true, force: true, maxRetries: 10 });
    }
  };
}

/** Reports a private file that could not be made, as when too many files are open. @param {any} e @returns {never} */
function noFiles(e) {
  throw new EngineFailure(`the call's private files cannot be written: ${e.message}`, { cause: e });
}

/** Waits for every write, failed or not, so that none is under way when the directory goes. @param {Promise<unknown>[]} writes */
async function all(writes) {
  for (const w of await Promise.allSettled(writes)) if (w.status === "rejected") noFiles(w.reason);
}

/** The file's bytes, or undefined when a plan that changes nothing made none. @param {string} path */
async function readIfMade(path) {
  try {
    return await readFile(path);
  } catch (e) {
    if (/** @type {any} */ (e).code === "ENOENT") return undefined;
    throw e;
  }
}

/**
 * Runs the program to its end, which comes early past a limit.
 * @param {string} binary @param {string[]} args @param {{cwd: string, env: Record<string, string>}} place @param {string | Uint8Array} stdin
 * @param {{max: number, timeout: number, signal?: AbortSignal}} limits
 * @returns {Promise<{over: boolean, code: number, stdout: Uint8Array, stderr: Uint8Array}>}
 */
function run(binary, args, place, stdin, { max, timeout, signal }) {
  return new Promise((resolve, reject) => {
    signal?.throwIfAborted();
    // A program that is there is "not found" when the loader it names is not.
    const cannotRun = (/** @type {any} */ e) => new EngineFailure(`the program cannot run: ${e.message}${process.platform === "linux" && e.code === "ENOENT" && existsSync(binary) && existsSync(place.cwd) ? " (it is there, but this system lacks the glibc it needs: use the package of the static program, such as @documentdriver/linux-x64-musl)" : ""}`, { cause: e });
    /** @type {import("node:child_process").ChildProcessWithoutNullStreams} */ let child;
    try {
      child = spawn(binary, args, { ...place, stdio: "pipe", windowsHide: true });
    } catch (e) { // such as arguments longer than the system takes
      return reject(cannotRun(e));
    }
    /** @type {any} */ let timer;
    /** @type {(() => void) | undefined} */ let failed;
    let over = false;
    // The first reason to stop is the one reported, once the process has ended.
    const stop = (/** @type {() => void} */ why) => {
      failed ??= why;
      kill();
    };
    // Something the program started may hold its pipes open: a program that is stopped is not waited on for them.
    const kill = () => {
      const release = () => { child.stdout.destroy(); child.stderr.destroy(); };
      if (child.exitCode !== null || child.signalCode !== null) return release();
      child.once("exit", release);
      child.kill("SIGKILL");
    };
    const abort = () => stop(() => reject(signal?.reason));
    const collect = (/** @type {import("node:stream").Readable} */ stream) => {
      /** @type {Buffer[]} */ const chunks = [];
      let size = 0;
      stream.on("data", (chunk) => {
        size += chunk.length;
        if (size <= max) return void chunks.push(chunk);
        over = true;
        chunks.length = 0;
        kill();
      });
      return () => Buffer.concat(chunks);
    };
    child.on("error", (e) => {
      failed ??= () => reject(cannotRun(e));
      if (child.pid === undefined) end(null, null);
    });
    if (!child.stdout) return; // no pipes could be made: the error event follows
    const stdout = collect(child.stdout), stderr = collect(child.stderr);
    child.on("close", end);
    if (Number.isFinite(timeout)) timer = setTimeout(() => stop(() => reject(new EngineTimeout(timeout))), Math.min(timeout, 0x7fffffff));
    signal?.addEventListener("abort", abort, { once: true });
    child.stdin.on("error", () => {}); // the program may end without reading its input
    child.stdin.end(stdin);

    function end(/** @type {number | null} */ code, /** @type {string | null} */ killed) {
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
      if (failed) failed();
      else if (over) resolve({ over, code: 0, stdout: new Uint8Array(0), stderr: new Uint8Array(0) });
      else if (code === null) reject(new EngineFailure(`the program was ended by ${killed}`));
      else resolve({ over, code, stdout: stdout(), stderr: stderr() });
    }
  });
}
