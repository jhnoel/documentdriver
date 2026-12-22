// The backend over the WebAssembly build: each call runs in an instance
// of its own, on the caller's thread, and leaves nothing behind.

import { unlessAborted } from "./abort.js";
import { EngineFailure } from "./errors.js";
import { execute } from "./wasi.js";

/**
 * @param {() => Promise<WebAssembly.Module>} compile  Called once, when first needed; again after a failure.
 * @returns {import("./core.js").Backend}
 */
export function wasmBackend(compile) {
  /** @type {Promise<WebAssembly.Module> | undefined} */ let compiled;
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
    try {
      return await execute(module, request);
    } catch (e) {
      throw new EngineFailure(`the program broke: ${e}`, { cause: e });
    }
  };
}
