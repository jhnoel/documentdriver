// What Node (and Bun and Deno, which offer its modules) provides: files,
// and the native program from the platform's package, or the WebAssembly
// build where there is none.

import { randomUUID } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import * as fs from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { EngineFailure } from "./errors.js";
import { loadFonts } from "./fonts.js";
import { nativeBackend } from "./native.js";
import { VERSION } from "./version.js";
export { platformSha256 as sha256 } from "./sha256.js";
import { wasmBackend } from "./wasm.js";

const require = createRequire(import.meta.url);

/** The bytes of a file. @param {string | URL} source @returns {Promise<Uint8Array>} */
export async function readFile(source) {
  return new Uint8Array(await fs.readFile(source));
}

/**
 * Writes a file: a regular one is replaced at once and keeps its mode, so no reader sees half of it.
 * @param {string | URL} path @param {Uint8Array} bytes
 */
export async function writeFile(path, bytes) {
  let target = path instanceof URL ? fileURLToPath(path) : path;
  const was = await fs.stat(target).catch((e) => { if (e.code === "ENOENT") return undefined; throw e; });
  if (was && !was.isFile()) return fs.writeFile(target, bytes); // a pipe or a device; a directory fails here
  // A link stays, and the file it names is replaced; one that names nothing is written through.
  const link = await fs.lstat(target).catch(() => undefined);
  if (link?.isSymbolicLink()) {
    if (!was) return fs.writeFile(target, bytes);
    target = await fs.realpath(target);
  }
  const temp = join(dirname(target), `.documentdriver-${randomUUID()}`);
  try {
    await fs.writeFile(temp, bytes, { flag: "wx" });
    if (was) await fs.chmod(temp, was.mode & 0o7777);
    await fs.rename(temp, target);
  } catch (e) {
    await fs.rm(temp, { force: true });
    throw e;
  }
}

/** The absolute form of a path setting of the native program, which runs in a directory of its own. @type {((path: string) => string) | undefined} */
export const absolute = (path) => resolve(path);

/** Content is always bytes here. @type {import("./handles.js").Handles | undefined} */
export const handles = undefined;

/** @param {import("./core.js").Settings} options @returns {import("./core.js").Backend} */
export function createBackend(options) {
  const binary = options.wasm ? undefined : (options.binary ?? findBinary());
  if (!binary) return wasmBackend(() => compile(options.wasm), () => loadFonts(options.fonts, readAsset));
  return nativeBackend(binary, {
    inherit: options.inherit ?? ["PATH", "DD_SOFFICE", "PPTX_SOFFICE", "HOME"],
    env: options.env ?? {},
    scratch: options.scratch,
  });
}

/**
 * The native program: that of the platform's package, which must be of
 * this package's version. In a source checkout, which has version 0.0.0,
 * it is $DOCUMENTDRIVER_BINARY or the checkout's bin/documentdriver.
 * @returns {string | undefined}
 */
function findBinary() {
  if (/^0\.0\.0$/.test(VERSION)) {
    const built = process.env.DOCUMENTDRIVER_BINARY ? resolve(process.env.DOCUMENTDRIVER_BINARY) : fileURLToPath(new URL("../../../../bin/documentdriver", import.meta.url));
    if (!existsSync(built)) throw new EngineFailure(`${built} does not exist: run make build, or set DOCUMENTDRIVER_BINARY`);
    return built;
  }
  let name = `@documentdriver/${process.platform}-${process.arch}`;
  let manifest;
  // On Linux there may be two: one that needs glibc, and so its loader, and
  // a static one for musl, which runs on any system.
  const loader = process.platform === "linux" ? LOADERS.get(process.arch) : undefined;
  if (!loader || existsSync(loader)) manifest = resolved(name);
  if (!manifest && loader) manifest = resolved((name += "-musl"));
  if (!manifest) return undefined;
  const found = JSON.parse(readFileSync(manifest, "utf8")).version;
  if (found !== VERSION) throw new EngineFailure(`${name} is version ${found}, and documentdriver is ${VERSION}: install both at one version`);
  return join(dirname(manifest), "bin", "documentdriver");
}

/** Where a Linux system has glibc's loader, by processor. */
const LOADERS = new Map([["x64", "/lib64/ld-linux-x86-64.so.2"], ["arm64", "/lib/ld-linux-aarch64.so.1"]]);

/** The manifest of a package, where it is installed. @param {string} name @returns {string | undefined} */
function resolved(name) {
  try {
    return require.resolve(`${name}/package.json`);
  } catch {
    return undefined;
  }
}

/** Compiles the build an engine's wasm option gives, or that of @documentdriver/wasm. @param {any} source @returns {Promise<WebAssembly.Module>} */
async function compile(source) {
  if (source === undefined || source === true) {
    // @ts-ignore: an optional package
    source = (await import("@documentdriver/wasm").catch((e) => {
      throw new EngineFailure(`there is no native program that runs on this ${process.platform} ${process.arch} system and no WebAssembly build: install documentdriver with its optional dependencies, or @documentdriver/wasm`, { cause: e });
    })).default;
  }
  if (source instanceof WebAssembly.Module) return source;
  if (typeof source === "string" || source instanceof URL) source = await readAsset(source);
  if (source instanceof Response) source = await body(source);
  return WebAssembly.compile(source);
}

/** The bytes at a path or a URL. @param {string | URL} from @returns {Promise<Uint8Array>} */
async function readAsset(from) {
  if (typeof from === "string" && /^(https?|file):/i.test(from)) from = new URL(from);
  return from instanceof URL && from.protocol !== "file:" ? body(await fetch(from)) : readFile(from);
}

/** The bytes of an answer, which must be a good one. @param {Response} response */
async function body(response) {
  if (!response.ok) throw new TypeError(`${response.url}: HTTP status ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}
