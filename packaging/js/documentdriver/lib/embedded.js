// What embed.js has beside the package's own functions: what to do with
// contents that may be the host's.

import * as host from "#host";
import { BaseDocument, contentBytes, isBytes } from "./core.js";

/** The documents released, each of which counts once. @type {WeakSet<BaseDocument>} */ const released = new WeakSet();

/** A content as it is or as its handle. @param {any} v @returns {import("./core.js").Content} */
function content(v) {
  const found = isBytes(v) ? v : host.handles?.from(v);
  if (!found) throw new TypeError("a content is bytes or a handle of the host's");
  return /** @type {any} */ (found);
}

/** A copy of a content's bytes. @param {any} v */
export function toBytes(v) {
  return contentBytes(content(v));
}

/** Writes a content to a file. @param {string} path @param {any} v */
export async function save(path, v) {
  await host.writeFile(path, content(v));
}

/** Lets the host free what a document or a content holds. @param {any} v */
export async function release(v) {
  const document = v instanceof BaseDocument;
  if (document && released.has(v)) return;
  if (document) released.add(v);
  try {
    await host.handles?.release(document ? BaseDocument._bytes(v) : content(v), document);
  } catch (e) {
    released.delete(v); // it can be tried again
    throw e;
  }
}
