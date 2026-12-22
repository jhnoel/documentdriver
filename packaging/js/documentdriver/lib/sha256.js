/** The SHA-256 of bytes in hexadecimal, for where the platform has no crypto.subtle. @param {Uint8Array} bytes */
export function sha256(bytes) {
  // The constants are the fractions of the roots of the first primes.
  const k = new Int32Array(64), h = new Int32Array(8), w = new Int32Array(64);
  for (let n = 2, i = 0; i < 64; n++) {
    let prime = true;
    for (let d = 2; d * d <= n; d++) if (n % d === 0) prime = false;
    if (!prime) continue;
    if (i < 8) h[i] = (Math.sqrt(n) % 1) * 0x100000000;
    k[i++] = (Math.cbrt(n) % 1) * 0x100000000;
  }
  const size = bytes.length, whole = size - (size % 64);
  const tail = new Uint8Array(size % 64 < 56 ? 64 : 128);
  tail.set(bytes.subarray(whole));
  tail[size - whole] = 0x80;
  const end = new DataView(tail.buffer);
  end.setUint32(tail.length - 8, Math.floor(size / 0x20000000));
  end.setUint32(tail.length - 4, (size % 0x20000000) * 8);
  const blocks = (/** @type {Uint8Array} */ b, /** @type {number} */ to) => {
    for (let at = 0; at < to; at += 64) {
      for (let i = 0; i < 16; i++) w[i] = (b[at + 4 * i] << 24) | (b[at + 4 * i + 1] << 16) | (b[at + 4 * i + 2] << 8) | b[at + 4 * i + 3];
      for (let i = 16; i < 64; i++) {
        const x = w[i - 15], y = w[i - 2];
        w[i] = (((x >>> 7) | (x << 25)) ^ ((x >>> 18) | (x << 14)) ^ (x >>> 3)) + (((y >>> 17) | (y << 15)) ^ ((y >>> 19) | (y << 13)) ^ (y >>> 10)) + w[i - 16] + w[i - 7];
      }
      let [a, b1, c, d, e, f, g, z] = h;
      for (let i = 0; i < 64; i++) {
        const one = (z + (((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7))) + ((e & f) ^ (~e & g)) + k[i] + w[i]) | 0;
        const two = ((((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10))) + ((a & b1) ^ (a & c) ^ (b1 & c))) | 0;
        z = g; g = f; f = e; e = (d + one) | 0; d = c; c = b1; b1 = a; a = (one + two) | 0;
      }
      h[0] += a; h[1] += b1; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += z;
    }
  };
  blocks(bytes, whole);
  blocks(tail, tail.length);
  return Array.from(h, (n) => (n >>> 0).toString(16).padStart(8, "0")).join("");
}

/** The SHA-256 of bytes, by the platform where it has one (a page not served over HTTPS has none). @param {Uint8Array} bytes @returns {Promise<string>} */
export async function platformSha256(bytes) {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) return sha256(bytes);
  const digest = await subtle.digest("SHA-256", /** @type {any} */ (bytes));
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
}
