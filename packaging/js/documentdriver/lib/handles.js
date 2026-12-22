// Handles: how a program that embeds a JavaScript engine keeps the bytes
// of documents and files to itself (docs/js-sdk-design.md, section 6).
// Only embed.js has them.

/** @typedef {import("./core.js").Content} Content @typedef {ReturnType<typeof handlesOf>} Handles */

/** What the host's functions do with handles. @param {import("../embed.js").Host<any>} given */
export function handlesOf(given) {
  /** By handle, how many documents of it are not released. @type {Map<string, number>} */ const held = new Map();
  const id = (/** @type {any} */ v) => /** @type {string} */ (v.$handle);
  /** The handle a value is, without what else it has. @param {any} v @returns {Content | undefined} */
  const from = (v) => (typeof v?.$handle === "string" ? /** @type {any} */ (Object.freeze({ $handle: v.$handle })) : undefined);
  return {
    from,
    /** Counts a document of the content. @param {Content} content */
    hold(content) {
      if (from(content)) held.set(id(content), (held.get(id(content)) ?? 0) + 1);
    },
    /** The bytes of a handle, from the host; nothing for what is bytes already. @param {Content} content @returns {any} */
    toBytes(content) {
      if (!from(content)) return undefined;
      if (!given.toBytes) throw new TypeError("the host keeps these bytes and has no toBytes function that gives them");
      return (async () => {
        const bytes = await given.toBytes?.(/** @type {any} */ (content));
        if (!ArrayBuffer.isView(bytes)) throw new TypeError("the host's toBytes gives a Uint8Array");
        return new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      })();
    },
    /** Tells the host that a handle is done with, once no document has it. @param {Content} content @param {boolean} document  Whether a document of it goes. */
    async release(content, document) {
      if (!from(content)) return;
      const left = (held.get(id(content)) ?? 0) - Number(document);
      if (left > 0) return void held.set(id(content), left);
      held.delete(id(content));
      await given.release?.(/** @type {any} */ (content));
    },
  };
}
