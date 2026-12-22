// The little of WASI preview 1 that a Go program needs, over files held
// in memory: the WebAssembly build of the program sees no file system,
// no network and no environment but what one call gives it.

const OK = 0, BADF = 8, EXIST = 20, INVAL = 28, ISDIR = 31, NOENT = 44, NOSYS = 52, NOTDIR = 54, NOTEMPTY = 55, SPIPE = 70;
const DIRECTORY = 3, REGULAR = 4;
const ALL_RIGHTS = 0xffffffffffffffffn;

/** Thrown by proc_exit to leave the program. */
class Exit {
  /** @param {number} code */
  constructor(code) { this.code = code; }
}

/** A file or, with no data, a directory. */
class Node {
  static #count = 0n;
  /** @param {Uint8Array | null} data */
  constructor(data) {
    this.data = data;
    this.size = data ? data.length : 0;
    this.ino = ++Node.#count;
  }
  /** Copies bytes to at, growing the file. @param {Uint8Array} bytes @param {number} at */
  write(bytes, at) {
    const end = at + bytes.length;
    let data = /** @type {Uint8Array} */ (this.data);
    if (end > data.length || !this.owned) {
      const grown = new Uint8Array(Math.max(end, end > data.length ? data.length * 2 : data.length, 1024));
      grown.set(data.subarray(0, this.size));
      this.data = data = grown;
      this.owned = true;
    }
    if (at > this.size) data.fill(0, this.size, at);
    data.set(bytes, at);
    if (end > this.size) this.size = end;
  }
  /** Whether data is this file's own copy; the caller's bytes are never written to. */
  owned = false;
}

/**
 * @typedef {object} WasmRequest
 * @property {string[]} args
 * @property {Array<[string, Uint8Array]>} files  By absolute path.
 * @property {string[]} dirs  Empty directories to make, by absolute path.
 * @property {string} dir  The working directory.
 * @property {Uint8Array} stdin
 * @property {number} max  The most bytes of output taken.
 * @property {string} [out]  The path of the file to return.
 */

/**
 * @typedef {object} EngineResponse
 * @property {boolean} over  Whether the program printed more than the limit.
 * @property {number} code
 * @property {Uint8Array} stdout
 * @property {Uint8Array} stderr
 * @property {Uint8Array} [out]  The file at the request's out path, if the program made it.
 */

/**
 * What a caller keeps between calls that use one instance. A program
 * takes a second call when it exports __main_void, as Rust's does and
 * Go's does not, and when its last call returned: after an exit or a trap
 * the next call makes a new instance. The program frees little, so one
 * that has grown past KEEP is let go as well.
 * @typedef {{exports?: any, wasi?: Record<string, Function>, again?: boolean}} Kept
 */
const KEEP = 64 << 20;

/**
 * Runs the program once, in an instance of its own unless given one, and
 * returns when it has ended.
 * @param {WebAssembly.Module} module
 * @param {WasmRequest} request
 * @param {Kept} [kept]  An instance to use again, when it can be; the package gives none (docs/rust-sdk-wasm.md).
 * @returns {Promise<EngineResponse>}
 */
export async function execute(module, request, kept = {}) {
  /** @type {Map<string, Node>} */
  const nodes = new Map([["", new Node(null)]]);
  for (const d of [request.dir, ...request.dirs]) nodes.set(trim(d), new Node(null));
  for (const [path, data] of request.files) nodes.set(trim(path), new Node(data));
  const printed = [capture(request.max), capture(request.max)];
  /** @type {Array<{node?: Node, path?: string, at: number, append?: boolean, input?: Uint8Array, output?: ReturnType<typeof capture>} | undefined>} */
  const fds = [{ input: request.stdin, at: 0 }, { output: printed[0], at: 0 }, { output: printed[1], at: 0 }, { node: nodes.get(""), path: "", at: 0 }];

  /** @type {WebAssembly.Memory} */ let memory;
  const view = () => new DataView(memory.buffer);
  const bytes = (/** @type {number} */ at, /** @type {number} */ n) => new Uint8Array(memory.buffer, at >>> 0, n >>> 0);
  const text = (/** @type {number} */ at, /** @type {number} */ n) => new TextDecoder().decode(bytes(at, n));
  const encode = (/** @type {string} */ s) => new TextEncoder().encode(s + "\0");

  /** Resolves a path against a directory's; undefined leaves the root. @param {number} fd @param {number} at @param {number} n */
  const resolve = (fd, at, n) => {
    const base = fds[fd]?.path;
    if (base === undefined) return undefined;
    /** @type {string[]} */ const parts = [];
    for (const p of `${base}/${text(at, n)}`.split("/")) {
      if (p === "..") { if (!parts.length) return undefined; parts.pop(); } else if (p && p !== ".") parts.push(p);
    }
    return parts.join("/");
  };
  const parent = (/** @type {string} */ path) => nodes.get(path.slice(0, Math.max(0, path.lastIndexOf("/"))));
  const children = (/** @type {string} */ path) => [...nodes.keys()].filter((k) => k.startsWith(path + "/"));

  /** Writes a list of strings the way args_get and environ_get give one. @param {Uint8Array[]} list */
  const listing = (list) => ({
    get: (/** @type {number} */ table, /** @type {number} */ at) => {
      for (const item of list) {
        view().setUint32(table, at, true);
        bytes(at, item.length).set(item);
        table += 4;
        at += item.length;
      }
      return OK;
    },
    sizes: (/** @type {number} */ count, /** @type {number} */ size) => {
      view().setUint32(count, list.length, true);
      view().setUint32(size, list.reduce((n, item) => n + item.length, 0), true);
      return OK;
    },
  });
  const args = listing(["documentdriver", ...request.args].map(encode));
  const env = listing([`PWD=${request.dir}`, "TMPDIR=/tmp"].map(encode));

  /** @param {number} at @param {Node | undefined} node */
  const filestat = (at, node) => {
    const v = view();
    bytes(at, 64).fill(0);
    v.setBigUint64(at + 8, node?.ino ?? 0n, true);
    v.setUint8(at + 16, node ? (node.data ? REGULAR : DIRECTORY) : 2);
    v.setBigUint64(at + 24, 1n, true);
    v.setBigUint64(at + 32, BigInt(node?.size ?? 0), true);
    return OK;
  };

  /** Reads into, or writes from, each buffer of a scatter list. @param {number} iovs @param {number} n @param {number} done @param {(buffer: Uint8Array) => number} each */
  const scatter = (iovs, n, done, each) => {
    let total = 0;
    for (let i = 0; i < n; i++) {
      const v = view(), want = v.getUint32(iovs + 8 * i + 4, true);
      const got = each(bytes(v.getUint32(iovs + 8 * i, true), want));
      total += got;
      if (got < want) break;
    }
    view().setUint32(done, total, true);
    return OK;
  };
  const read = (/** @type {Uint8Array} */ from, /** @type {number} */ at, /** @type {Uint8Array} */ into) => {
    const part = from.subarray(at, at + into.length);
    into.set(part);
    return part.length;
  };
  const content = (/** @type {Node} */ node) => /** @type {Uint8Array} */ (node.data).subarray(0, node.size);

  /** @type {Record<string, (...a: any[]) => number>} */
  const calls = {
    args_get: args.get,
    args_sizes_get: args.sizes,
    environ_get: env.get,
    environ_sizes_get: env.sizes,
    clock_time_get: (id, _precision, at) => {
      const ms = id === 0 ? Date.now() : performance.now();
      view().setBigUint64(at, BigInt(Math.round(ms * 1e6)), true);
      return OK;
    },
    random_get: (at, n) => {
      for (let i = 0; i < n; i += 65536) crypto.getRandomValues(bytes(at + i, Math.min(65536, n - i)));
      return OK;
    },
    sched_yield: () => OK,
    proc_exit: (code) => { throw new Exit(code); },
    // Nothing here is ever waited for but time: a clock that is due ends the wait.
    poll_oneoff: (subs, events, n, done) => {
      if (n === 0) return INVAL;
      const v = view();
      let wait = Infinity, count = 0;
      for (let i = 0; i < n; i++) {
        const s = subs + 48 * i;
        if (v.getUint8(s + 8) !== 0) { wait = 0; continue; }
        const t = Number(v.getBigUint64(s + 24, true)) / 1e6;
        const now = v.getUint32(s + 16, true) === 0 ? Date.now() : performance.now();
        wait = Math.min(wait, v.getUint16(s + 40, true) & 1 ? t - now : t);
      }
      const start = performance.now(), end = start + wait;
      while (performance.now() < end);
      for (let i = 0; i < n; i++) {
        const s = subs + 48 * i, type = v.getUint8(s + 8);
        if (type === 0) {
          const t = Number(v.getBigUint64(s + 24, true)) / 1e6;
          const now = v.getUint32(s + 16, true) === 0 ? Date.now() : performance.now();
          if (v.getUint16(s + 40, true) & 1 ? t > now : t > performance.now() - start) continue;
        }
        const e = events + 32 * count++;
        bytes(e, 32).fill(0);
        v.setBigUint64(e, v.getBigUint64(s, true), true);
        v.setUint8(e + 10, type);
      }
      v.setUint32(done, count, true);
      return OK;
    },

    fd_close: (fd) => { if (!fds[fd]) return BADF; fds[fd] = undefined; return OK; },
    fd_sync: () => OK,
    fd_fdstat_get: (fd, at) => {
      const f = fds[fd], v = view();
      if (!f) return BADF;
      bytes(at, 24).fill(0);
      v.setUint8(at, f.node ? (f.node.data ? REGULAR : DIRECTORY) : 2);
      v.setBigUint64(at + 8, ALL_RIGHTS, true);
      v.setBigUint64(at + 16, ALL_RIGHTS, true);
      return OK;
    },
    fd_fdstat_set_flags: () => OK,
    fd_filestat_get: (fd, at) => (fds[fd] ? filestat(at, fds[fd]?.node) : BADF),
    fd_filestat_set_size: (fd, size) => {
      const node = fds[fd]?.node;
      if (!node?.data) return BADF;
      if (Number(size) > node.size) node.write(new Uint8Array(Number(size) - node.size), node.size);
      else node.size = Number(size);
      return OK;
    },
    fd_filestat_set_times: () => OK,
    fd_prestat_get: (fd, at) => {
      if (fd !== 3) return BADF;
      view().setUint32(at, 0, true);
      view().setUint32(at + 4, 1, true);
      return OK;
    },
    fd_prestat_dir_name: (fd, at) => { if (fd !== 3) return BADF; bytes(at, 1)[0] = 47; return OK; },
    fd_seek: (fd, offset, whence, at) => {
      const f = fds[fd];
      if (!f) return BADF;
      if (!f.node?.data) return SPIPE;
      const to = Number(offset) + [0, f.at, f.node.size][whence];
      if (!(to >= 0)) return INVAL;
      f.at = to;
      view().setBigUint64(at, BigInt(to), true);
      return OK;
    },
    fd_read: (fd, iovs, n, done) => {
      const f = fds[fd], from = f?.input ?? (f?.node?.data && content(f.node));
      if (!f || !from) return f?.node ? ISDIR : BADF;
      return scatter(iovs, n, done, (b) => { const got = read(from, f.at, b); f.at += got; return got; });
    },
    fd_pread: (fd, iovs, n, offset, done) => {
      const node = fds[fd]?.node;
      if (!node?.data) return BADF;
      let at = Number(offset);
      return scatter(iovs, n, done, (b) => { const got = read(content(node), at, b); at += got; return got; });
    },
    fd_write: (fd, iovs, n, done) => {
      const f = fds[fd];
      if (!f || (!f.output && !f.node?.data)) return BADF;
      return scatter(iovs, n, done, (b) => {
        if (f.output) f.output.add(b);
        else if (f.node) {
          if (f.append) f.at = f.node.size;
          f.node.write(b, f.at);
          f.at += b.length;
        }
        return b.length;
      });
    },
    fd_pwrite: (fd, iovs, n, offset, done) => {
      const node = fds[fd]?.node;
      if (!node?.data) return BADF;
      let at = Number(offset);
      return scatter(iovs, n, done, (b) => { node.write(b, at); at += b.length; return b.length; });
    },
    fd_readdir: (_fd, _at, _n, _cookie, done) => { view().setUint32(done, 0, true); return OK; },

    path_open: (fd, _follow, at, n, oflags, _rights, _inherit, fdflags, out) => {
      const path = resolve(fd, at, n);
      if (path === undefined) return NOENT;
      let node = nodes.get(path);
      if (node && oflags & 1 && oflags & 4) return EXIST;
      if (!node) {
        if (!(oflags & 1) || !parent(path) || parent(path)?.data) return NOENT;
        nodes.set(path, (node = new Node(new Uint8Array(0))));
      }
      if (oflags & 2 && node.data) return NOTDIR;
      if (oflags & 8 && node.data) { node.data = new Uint8Array(0); node.size = 0; node.owned = true; }
      let free = 4;
      while (fds[free]) free++;
      fds[free] = { node, path, at: 0, append: (fdflags & 1) === 1 };
      view().setUint32(out, free, true);
      return OK;
    },
    path_filestat_get: (fd, _follow, at, n, out) => {
      const node = nodes.get(resolve(fd, at, n) ?? "?");
      return node ? filestat(out, node) : NOENT;
    },
    path_filestat_set_times: () => OK,
    path_readlink: (fd, at, n) => (nodes.has(resolve(fd, at, n) ?? "?") ? INVAL : NOENT),
    path_create_directory: (fd, at, n) => {
      const path = resolve(fd, at, n);
      if (path === undefined || !parent(path)) return NOENT;
      if (nodes.has(path)) return EXIST;
      nodes.set(path, new Node(null));
      return OK;
    },
    path_remove_directory: (fd, at, n) => {
      const path = resolve(fd, at, n), node = nodes.get(path ?? "?");
      if (!path || !node) return NOENT;
      if (node.data) return NOTDIR;
      if (children(path).length) return NOTEMPTY;
      nodes.delete(path);
      return OK;
    },
    path_unlink_file: (fd, at, n) => {
      const path = resolve(fd, at, n), node = nodes.get(path ?? "?");
      if (!path || !node) return NOENT;
      if (!node.data) return ISDIR;
      nodes.delete(path);
      return OK;
    },
    path_rename: (fd, at, n, toFd, toAt, toN) => {
      const from = resolve(fd, at, n), to = resolve(toFd, toAt, toN), node = nodes.get(from ?? "?");
      if (!from || !to || !node || !parent(to)) return NOENT;
      if (!node.data || (nodes.get(to) && !nodes.get(to)?.data)) return NOSYS;
      nodes.delete(from);
      nodes.set(to, node);
      return OK;
    },
  };

  // Every other call of the interface answers that it does not exist.
  const wasi = new Proxy(calls, { get: (target, name) => target[/** @type {string} */ (name)] ?? (() => NOSYS) });
  if (!kept.exports) {
    /** @type {Record<string, Function>} */ const imports = {};
    for (const { module: from, name } of WebAssembly.Module.imports(module)) {
      if (from === "wasi_snapshot_preview1") imports[name] = (/** @type {any[]} */ ...a) => kept.wasi?.[name](...a);
    }
    // Browsers refuse to do this at once, on a page, for a build of this size.
    kept.exports = (await WebAssembly.instantiate(module, { wasi_snapshot_preview1: /** @type {any} */ (imports) })).exports;
    kept.again = false;
  }
  const { exports, again } = kept;
  memory = /** @type {WebAssembly.Memory} */ (exports.memory);
  kept.wasi = /** @type {any} */ (wasi);
  kept.exports = undefined;
  let code = 0;
  try {
    if (again) code = exports.__main_void();
    else exports._start();
    if (exports.__main_void && memory.buffer.byteLength <= KEEP) Object.assign(kept, { exports, again: true });
  } catch (e) {
    if (!(e instanceof Exit)) throw e;
    code = e.code;
  } finally {
    kept.wasi = undefined; // it holds the call's files
  }
  const made = request.out === undefined ? undefined : nodes.get(trim(request.out));
  return {
    over: printed[0].over || printed[1].over,
    code,
    stdout: printed[0].bytes(),
    stderr: printed[1].bytes(),
    out: made?.data ? made.data.slice(0, made.size) : undefined,
  };
}

/** The key of an absolute path. @param {string} path */
function trim(path) {
  return path.replace(/^\/+/, "");
}

/** Collects up to max bytes; more sets over and drops everything. @param {number} max */
function capture(max) {
  /** @type {Uint8Array[]} */ let parts = [];
  let size = 0;
  return {
    over: false,
    /** @param {Uint8Array} b */
    add(b) {
      size += b.length;
      if (size > max) { this.over = true; parts = []; } else parts.push(b.slice());
    },
    bytes() {
      const all = new Uint8Array(this.over ? 0 : size);
      let at = 0;
      for (const p of parts) { all.set(p, at); at += p.length; }
      return all;
    },
  };
}
