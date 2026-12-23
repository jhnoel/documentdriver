// The backend over the WebAssembly build: each call runs in an instance
// of its own, on the caller's thread, and leaves nothing behind.

import { unlessAborted } from "./abort.js";
import { EngineFailure } from "./errors.js";
import { execute } from "./wasi.js";

/** The code the program ends with when it lacks a font, as for any crash. */
const CRASHED = 2;

/**
 * @param {() => Promise<WebAssembly.Module>} compile  Called once, when first needed; again after a failure.
 * @param {() => Promise<Array<[string, Uint8Array]>>} loadFonts  Called when the program first asks for a font.
 * @returns {import("./core.js").Backend}
 */
export function wasmBackend(compile, loadFonts) {
  /** @type {Promise<WebAssembly.Module> | undefined} */ let compiled;
  /** @type {Array<[string, Uint8Array]>} */ let fonts = [];
  return async ({ args, stdin, files, out, max, signal }) => {
    signal?.throwIfAborted();
    const module = await unlessAborted(compiled ??= compile().catch((e) => {
      compiled = undefined;
      throw e instanceof EngineFailure ? e : new EngineFailure(`the WebAssembly build cannot be loaded: ${e}`, { cause: e });
    }), signal);
    signal?.throwIfAborted();
    /** @type {import("./wasi.js").WasmRequest} */
    const request = { args: [], files: [], dirs: ["/doc", "/tmp"], dir: "/work", stdin: typeof stdin === "string" ? new TextEncoder().encode(stdin) : stdin, max };
    request.args = args.map((a, i) => {
      if (typeof a === "string") return a;
      request.files.push([`/doc/${i}`, a]);
      return `/doc/${i}`;
    });
    for (const [name, bytes] of files) request.files.push([`/work/${name}`, bytes]);
    if (out) {
      request.out = "/doc/out";
      request.args.splice(request.args.indexOf("--"), 0, `--out=${request.out}`);
    }
    const run = async () => {
      try {
        return await execute(module, { ...request, files: [...request.files, ...fonts] });
      } catch (e) {
        throw new EngineFailure(`the program broke: ${e}`, { cause: e });
      }
    };
    const ended = await run();
    if (!ended.fonts || ended.code !== CRASHED || fonts.length) return ended;
    // Only the program knows which calls measure or draw text, so the first of them runs twice.
    try {
      fonts = await unlessAborted(loadFonts(), signal);
    } catch (e) {
      signal?.throwIfAborted();
      return refusal(`read the fonts: ${/** @type {any} */ (e)?.message ?? e}`);
    }
    return run();
  };
}

/** The answer to a call whose fonts cannot be read, in the form the program refuses in. Only vsdx has fonts. @param {string} message */
function refusal(message) {
  const errors = [{ code: "io", message, hint: "install @documentdriver/wasm, or give the engine its fonts option" }];
  return { code: 1, stdout: "", stderr: JSON.stringify({ format: "vsdx", errors }) };
}
