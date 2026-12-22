// What a browser, a web worker or an edge runtime provides: no files and
// no processes, so the engine is the WebAssembly build.

export { platformSha256 as sha256 } from "./sha256.js";
import { loadFonts } from "./fonts.js";
import { wasmBackend } from "./wasm.js";

/** The bytes of a source that names a file: none can be, here. @param {string | URL} source @returns {Promise<Uint8Array>} */
export async function readFile(source) {
  throw new TypeError(`${JSON.stringify(String(source))} is a path, and there are no files here: pass the document's bytes, a Blob or a Response`);
}

/** @param {string | URL} path @param {Uint8Array} _bytes @returns {Promise<void>} */
export async function writeFile(path, _bytes) {
  throw new TypeError(`cannot save to ${JSON.stringify(String(path))}: there are no files here; use toBytes()`);
}

/** There is no native program here, nor settings of it. @type {((path: string) => string) | undefined} */
export const absolute = undefined;

/** Content is always bytes here. @type {import("./handles.js").Handles | undefined} */
export const handles = undefined;

/** @param {import("./core.js").Settings} options @returns {import("./core.js").Backend} */
export function createBackend(options) {
  return wasmBackend(() => compile(options.wasm), () => loadFonts(options.fonts, readAsset));
}

/** Compiles the build an engine's wasm option gives, or that of @documentdriver/wasm. @param {any} source @returns {Promise<WebAssembly.Module>} */
async function compile(source) {
  if (source === undefined || source === true) {
    // @ts-ignore: an optional package
    source = (await import("@documentdriver/wasm").catch((e) => {
      throw new TypeError("install @documentdriver/wasm, or give the engine its wasm option", { cause: e });
    })).default;
  }
  if (source instanceof WebAssembly.Module) return source;
  if (typeof source === "string" || source instanceof URL) source = await fetch(source);
  if (source instanceof Response) {
    if (!source.ok) throw new TypeError(`${source.url}: HTTP status ${source.status}`);
    if (source.headers.get("content-type")?.startsWith("application/wasm")) return WebAssembly.compileStreaming(source);
    source = await source.arrayBuffer();
  }
  return WebAssembly.compile(source);
}

/** The bytes at a URL. @param {string | URL} from */
async function readAsset(from) {
  const response = await fetch(from);
  if (!response.ok) throw new TypeError(`${response.url}: HTTP status ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}
