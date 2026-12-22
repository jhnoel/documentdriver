// What embed.js is given by the program that embeds a JavaScript engine
// (docs/js-sdk-design.md, section 6): a way to run documentdriver and, if
// it likes, files and a fast hash. Nothing else of a platform is used.

import { handlesOf } from "./handles.js";
import { sha256 } from "./sha256.js";

/** @param {import("../embed.js").Host<any>} given */
export function embeddedHost(given) {
  if (typeof given?.run !== "function") throw new TypeError("the host is an object with a run function");
  const handles = handlesOf(given);
  return {
    handles,
    /** @param {any} source @returns {Promise<import("./core.js").Content>} */
    async readFile(source) {
      if (!given.readFile) throw new TypeError(`${JSON.stringify(String(source))} is a path, and there are no files here: pass the document's bytes`);
      const bytes = await given.readFile(String(source));
      const handle = handles.from(bytes);
      if (handle) return handle;
      if (!ArrayBuffer.isView(bytes)) throw new TypeError("the host's readFile gives a Uint8Array or a handle");
      return new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    },
    /** @param {any} path @param {import("./core.js").Content} bytes */
    async writeFile(path, bytes) {
      if (!given.writeFile) throw new TypeError(`cannot save to ${JSON.stringify(String(path))}: there are no files here; use toBytes()`);
      await given.writeFile(String(path), bytes);
    },
    /** @param {import("./core.js").Content} bytes @returns {Promise<string>} */
    async sha256(bytes) {
      if (given.sha256) return given.sha256(bytes);
      if (handles.from(bytes)) throw new TypeError("a host that gives handles needs a sha256 function");
      return sha256(bytes);
    },
    /** @type {((path: string) => string) | undefined} */
    absolute: undefined,
    /** @param {import("./core.js").Settings} options @returns {import("./core.js").Backend} */
    createBackend(options) {
      if (options.wasm || options.fonts) throw new TypeError("wasm and fonts are no settings here: the host runs the program");
      return async ({ signal, ...request }) => {
        signal?.throwIfAborted();
        const { over, code, stdout, stderr, out } = await given.run(request);
        return { over, code, stdout, stderr, out: handles.from(out) ?? out };
      };
    },
  };
}
