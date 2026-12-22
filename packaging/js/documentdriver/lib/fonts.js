// The fonts of the WebAssembly build, which are files beside it: only
// Visio drawings are measured and drawn with them, so nothing else has to
// wait for them (3.3 MB compressed).

/** Every font the program knows; it checks that a file is the one it was built for. */
export const FONTS = [
  "Carlito-Bold.ttf",
  "Carlito-BoldItalic.ttf",
  "Carlito-Italic.ttf",
  "Carlito-Regular.ttf",
  "DejaVuSans.ttf",
  "LiberationSans-Bold.ttf",
  "LiberationSans-BoldItalic.ttf",
  "LiberationSans-Italic.ttf",
  "LiberationSans-Regular.ttf",
  "LiberationSerif-Bold.ttf",
  "LiberationSerif-BoldItalic.ttf",
  "LiberationSerif-Italic.ttf",
  "LiberationSerif-Regular.ttf",
];

/** By source, the fonts of this process or page: read once, however many engines there are. @type {Map<string, Promise<Array<[string, Uint8Array]>>>} */
const loaded = new Map();

/**
 * The fonts as files for the program.
 * @param {string | URL | undefined} source  The directory that has them; without one, those of @documentdriver/wasm.
 * @param {(from: string | URL) => Promise<Uint8Array>} read
 */
export function loadFonts(source, read) {
  const key = source === undefined ? "" : String(source);
  let fonts = loaded.get(key);
  if (!fonts) {
    fonts = load(source, read);
    loaded.set(key, fonts);
    fonts.catch(() => loaded.delete(key)); // the next call tries again
  }
  return fonts;
}

/** @param {string | URL | undefined} source @param {(from: string | URL) => Promise<Uint8Array>} read @returns {Promise<Array<[string, Uint8Array]>>} */
async function load(source, read) {
  /** @type {Record<string, URL> | undefined} */ let own;
  if (source === undefined) {
    // @ts-ignore: an optional package
    own = (await import("@documentdriver/wasm/fonts.js")).default;
  }
  const dir = String(source).replace(/\/*$/, "/");
  return Promise.all(FONTS.map(async (name) => {
    const from = own ? own[name] : dir + name;
    const bytes = await read(from);
    // A server may answer a wrong address with a page.
    if (bytes.length < 4 || new DataView(bytes.buffer, bytes.byteOffset).getUint32(0) !== 0x00010000) throw new TypeError(`${from} is no font`);
    return /** @type {[string, Uint8Array]} */ ([`/fonts/${name}`, bytes]);
  }));
}
