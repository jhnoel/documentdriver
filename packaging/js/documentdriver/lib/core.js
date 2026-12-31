// The SDK above its backend: engines, documents and results. The names
// of commands, flags and formats come from the generated modules.

import * as host from "#host";
import { unlessAborted } from "./abort.js";
import { EngineError, EngineFailure } from "./errors.js";

/**
 * What a file or a document holds. In embed.js it may be a handle of the
 * host's instead, which this module passes on and never looks into.
 * @typedef {Uint8Array} Content
 *
 * One run of the program. A backend keeps nothing between runs.
 * @typedef {object} BackendRequest
 * @property {Array<string | Content>} args  Content stands for the path of a file that holds it.
 * @property {string | Uint8Array} stdin
 * @property {Array<[string, Content]>} files
 * @property {boolean} out  Whether the program is given a file to write; the backend puts its flag before "--".
 * @property {boolean} binary  Whether stdout must come back as bytes; otherwise text does too.
 * @property {number} max
 * @property {AbortSignal} [signal]
 * @property {number} timeout
 *
 * @typedef {(request: BackendRequest) => Promise<{over?: boolean, code: number, stdout: string | Uint8Array, stderr: string | Uint8Array, out?: Content}>} Backend
 *
 * @typedef {{timeout: number, maxResult: number, wasm?: any, fonts?: string | URL, binary?: string, env?: Record<string, string>, inherit?: readonly string[], scratch?: string}} Settings
 */

/**
 * A command as a generated module gives it: the method, the command, the
 * shape of the call, the arguments' and the flags' kinds.
 * @typedef {object} MethodSpec
 * @property {string} name
 * @property {string} command
 * @property {"json" | "text" | "bytes" | "file" | "apply" | "applyDryRun" | "create" | "createDryRun"} shape
 * @property {Array<[name: string, kind: string, optional?: boolean]>} args
 * @property {Array<[name: string, flag: string, kind: string]>} flags
 * @property {string[]} [fixed]
 * @property {string} help what help() says of the method
 */

/** What a backend printed, as text. @param {string | Uint8Array} printed */
const text = (printed) => (typeof printed === "string" ? printed : new TextDecoder().decode(printed));

const NUMBERS = { timeout: 180_000, maxResult: 64 << 20 };
const NATIVE = ["binary", "env", "inherit", "scratch"];

/** The settings calls run with. */
export class Engine {
  /** @type {Settings} */ #settings;
  /** @type {Backend | undefined} */ #backend;

  /** @param {Partial<Settings>} [options] */
  constructor(options = {}) {
    checkOptions(options, [...Object.keys(NUMBERS), "wasm", "fonts", ...NATIVE], "Engine");
    this.#settings = { ...NUMBERS, ...defined(options) };
    for (const [name, least] of /** @type {const} */ ([["timeout", 1], ["maxResult", 0]])) {
      const n = this.#settings[name];
      if (!(typeof n === "number" && n >= least)) throw new TypeError(`${name} is a number, ${least} or more`);
    }
    const { wasm, fonts } = this.#settings;
    if (fonts !== undefined && typeof fonts !== "string" && !(fonts instanceof URL)) throw new TypeError("fonts is a URL, or in Node a path, of a directory");
    for (const name of /** @type {const} */ (["binary", "env", "inherit", "scratch"])) {
      if (this.#settings[name] !== undefined && (wasm || !host.absolute)) throw new TypeError(`${name} is a setting of the native program, not of the WebAssembly build`);
    }
    for (const name of /** @type {const} */ (["binary", "scratch"])) {
      const path = this.#settings[name];
      if (path !== undefined) this.#settings[name] = host.absolute?.(string(name, path));
    }
  }

  /** The backend, found on first use. */
  get _backend() {
    return (this.#backend ??= host.createBackend(this.#settings));
  }

  /**
   * Runs one command line; the bytes printed, or the program's refusal as an EngineError.
   * @param {Pick<BackendRequest, "args"> & Partial<BackendRequest>} request
   * @returns {Promise<{stdout: string | Uint8Array, out?: Content}>}
   */
  async _run(request) {
    const { timeout, maxResult: max } = this.#settings;
    const { over, code, stdout, stderr, out } = await this._backend({ stdin: "", files: [], out: false, binary: false, max, timeout, ...request });
    if (over) throw new EngineFailure(`the result is over the limit of ${max} bytes (the engine's maxResult)`);
    if (code === 0) return { stdout, out };
    let refusal;
    try {
      refusal = JSON.parse(text(stderr));
    } catch { /* said below */ }
    if (!refusal?.errors?.length) throw new EngineFailure(`the program broke (exit code ${code}): ${text(stderr).slice(0, 4096)}`);
    throw new EngineError(refusal.format, refusal.errors.map(spoken));
  }

  /**
   * Runs one command line for an embedded copy of the SDK (embed.js), within this engine's limits.
   * @param {import("../embed.js").RunRequest} request @param {{signal?: AbortSignal}} [options]
   * @returns {Promise<import("../embed.js").RunResponse>}
   */
  async run({ args, stdin = "", files = [], out = false, binary = false, max = Infinity, timeout = Infinity }, options = {}) {
    checkOptions(options, ["signal"], "run");
    const ours = this.#settings;
    for (const a of args) if (!isBytes(a)) string("an argument", a);
    for (const [name, bytes] of files) {
      checkFileName(name);
      if (!isBytes(bytes)) throw new TypeError(`${JSON.stringify(name)} is no bytes`);
    }
    const ended = await this._backend({ args, stdin, files, out, binary, max: Math.min(max, ours.maxResult), timeout: Math.min(timeout, ours.timeout), signal: options.signal });
    return { ...ended, stdout: binary ? ended.stdout : text(ended.stdout), stderr: text(ended.stderr) };
  }

  /** @param {{signal?: AbortSignal}} [options] */
  async version(options = {}) {
    checkOptions(options, ["signal"], "version");
    return parse((await this._run({ args: ["--version"], signal: options.signal })).stdout);
  }

  /** @param {any[]} given  A format, topics and options, none of them needed. */
  async help(...given) {
    const options = isOptions(given.at(-1)) ? given.pop() : {};
    checkOptions(options, ["signal"], "help");
    const [format, ...topics] = given;
    if (format === undefined && topics.some((t) => t !== undefined)) throw new TypeError("a help topic needs a format");
    const args = ["help", ...given.filter((a) => a !== undefined)];
    return text((await this._run({ args: /** @type {string[]} */ (args), signal: options.signal })).stdout);
  }

  /** @param {import("../index.js").Source} source @param {{signal?: AbortSignal}} [options] @returns {Promise<string>} */
  async recognise(source, options = {}) {
    checkOptions(options, ["signal"], "recognise");
    return using(async ({ read }) => this._recognise(await read(source, options.signal), options.signal));
  }

  /**
   * The format a document states. The program has no command that says
   * it alone: apply without a plan is refused after the format is known.
   * @param {Content} bytes @param {AbortSignal} [signal]
   */
  async _recognise(bytes, signal) {
    try {
      await this._run({ args: ["apply", bytes], signal });
    } catch (e) {
      if (e instanceof EngineError && e.code === "usage" && e.format) return e.format;
      throw e;
    }
    throw new EngineFailure("the program did not say the document's format");
  }
}

/** @type {Engine | undefined} */ let plain;

/** The engine of calls that name none: every setting at its default. */
function defaultEngine() {
  return (plain ??= new Engine());
}

/** What only this module can pass to a document's constructor. */
const key = Symbol("document");

/** A document that never changes, held as its bytes; each format's class adds a method per command. */
export class BaseDocument {
  /** @type {Content} */ #bytes;

  /** @param {symbol} made @param {Engine} engine @param {Content} bytes @param {string} base */
  constructor(made, engine, bytes, base) {
    if (made !== key) throw new TypeError("make a document with open() or create()");
    this.#bytes = bytes;
    this.engine = engine;
    this.base = base;
    host.handles?.hold(bytes);
    Object.freeze(this);
  }

  /** @returns {string} */
  get format() { return /** @type {any} */ (this.constructor).format; }

  /** Its own bytes, which nobody may change. @param {BaseDocument} doc */
  static _bytes(doc) { return doc.#bytes; }

  toBytes() { return contentBytes(this.#bytes); }

  /** @param {string | URL} path */
  async save(path) {
    await host.writeFile(path, this.#bytes);
  }

  // What a document prints as says that it holds the bytes and how to get
  // them: agents print a result and take what they see for all there is.
  toJSON() { return { format: this.format, base: this.base, methods: "await document.save(path), document.toBytes()" }; }

  [Symbol.for("nodejs.util.inspect.custom")]() {
    const { methods } = /** @type {{ methods: string[] }} */ (/** @type {unknown} */ (this.constructor));
    return `${this.format} document ${this.base.slice(0, 15)}, with the methods ${methods.map((name) => `${name}()`).join(", ")}`;
  }
}

/**
 * Makes the module of a format from its table.
 * @param {string} format
 * @param {MethodSpec[]} methods
 * @param {string} overview what help() says without a topic
 * @param {Array<[said: string, words: string]>} words what stands for the command lines in the program's help
 * @param {Record<string, string>} [instead] what to use for the methods that other formats have
 */
export function defineFormat(format, methods, overview, words, instead = {}) {
  class Document extends BaseDocument {
    static format = format;
    static methods = ["save", "toBytes", "help", ...methods.filter(({ shape }) => !shape.startsWith("create")).map(({ name }) => name)];
    // Here too, so that a listing of the prototype's names shows them.
    /** @override @param {string | URL} path */
    save(path) { return super.save(path); }
    /** @override */
    toBytes() { return super.toBytes(); }
    /** @param {any[]} given  Topics and options, as help() of the format takes them. */
    help(...given) {
      const options = isOptions(given.at(-1)) ? given.pop() : {};
      return help(...given, { engine: this.engine, ...options });
    }
  }
  /** @type {Record<string, Function>} */ const made = {};
  for (const spec of methods) {
    const onDocument = !spec.shape.startsWith("create");
    /** @type {(this: any, ...given: any[]) => Promise<any>} */
    const method = async function (...given) {
      return using((uses) => call(Document, spec, onDocument ? this : undefined, given, uses));
    };
    Object.defineProperty(method, "name", { value: spec.name });
    if (onDocument) Object.defineProperty(Document.prototype, spec.name, { value: method, configurable: true, writable: true });
    else made[spec.name] = method;
  }
  // No method: a call says what to use, and the types do not have it.
  for (const [name, use] of Object.entries(instead)) {
    if (name in Document.prototype) continue;
    const missing = async () => { throw new TypeError(`a ${format} document has no ${name}(): ${use}`); };
    Object.defineProperty(Document.prototype, name, { value: missing, configurable: true, writable: true });
  }
  return {
    Document,
    ...made,
    /** @param {import("../index.js").Source} source @param {{engine?: Engine, signal?: AbortSignal}} [options] */
    async open(source, options = {}) {
      checkOptions(options, ["engine", "signal"], "open");
      return using(async ({ read }) => {
        const bytes = await read(source, options.signal);
        options.signal?.throwIfAborted();
        return new Document(key, options.engine ?? defaultEngine(), bytes, await baseOf(bytes));
      });
    },
    help,
  };
  /** @param {any[]} given  Topics and options, none of them needed. @returns {Promise<string>} */
  async function help(...given) {
    const options = isOptions(given.at(-1)) ? given.pop() : {};
    const { engine = defaultEngine(), ...rest } = options;
    const topics = given.filter((t) => t !== undefined);
    if (topics.length > 1) return pages(topics, (topic) => help(topic, options));
    const [topic] = topics;
    if (topic === undefined) return overview;
    const method = methods.find(({ name, command }) => topic === name || topic === command);
    if (method) return method.help;
    const text = await engine.help(format, topic, rest);
    // A schema is JSON, and its texts stay the program's.
    return text.startsWith("{") ? text : words.reduce((t, [said, ours]) => t.split(said).join(ours), text);
  }
}

/**
 * The texts of several help topics, in order. When there is no help on one,
 * only a refusal is thrown, with an error for each such topic.
 * @param {string[]} topics @param {(topic: string) => Promise<string>} help
 */
async function pages(topics, help) {
  const refused = /** @type {any[]} */ ([]);
  const texts = [];
  for (const topic of topics) {
    try {
      texts.push(await help(topic));
    } catch (e) {
      if (!(e instanceof EngineError)) throw e;
      refused.push(e);
    }
  }
  if (refused.length) throw new EngineError(refused[0].format, refused.flatMap((e) => e.errors));
  return texts.join("\n");
}

/** The package's help: a format's, or without one the program's own. @param {Record<string, any>} formats */
export function helpOf(formats) {
  const ofProgram = shortcut("help");
  return async (/** @type {any[]} */ ...given) => {
    // A format is also called by the program its documents are made with.
    const format = /** @type {Record<string, string>} */ ({ excel: "xlsx", powerpoint: "pptx", visio: "vsdx", word: "docx" })[given[0]] ?? given[0];
    return Object.hasOwn(formats, format) ? formats[format].help(...given.slice(1)) : ofProgram(...given);
  };
}

/**
 * Opens a document of whatever format it states.
 * @param {Record<string, any>} classes  By format.
 * @param {import("../index.js").Source} source
 * @param {{engine?: Engine, signal?: AbortSignal}} [options]
 */
export async function openAny(classes, source, options = {}) {
  checkOptions(options, ["engine", "signal"], "open");
  const engine = options.engine ?? defaultEngine();
  return using(async ({ read }) => {
    const bytes = await read(source, options.signal);
    const [base, format] = await Promise.all([baseOf(bytes), engine._recognise(bytes, options.signal)]);
    const Document = classes[format];
    if (!Document) throw new EngineFailure(`the program names a format this package does not have: ${format}`);
    return new Document(key, engine, bytes, base);
  });
}

/** An engine's method, for the functions of the package that take an engine. @param {"version" | "help" | "recognise"} name */
export function shortcut(name) {
  return async (/** @type {any[]} */ ...given) => {
    // A source may be a plain object too: it is never the options.
    const options = given.length > (name === "recognise" ? 1 : 0) && isOptions(given.at(-1)) ? given.pop() : {};
    const { engine = defaultEngine(), ...rest } = options;
    while (given.length < { version: 0, help: 0, recognise: 1 }[name]) given.push(undefined);
    return /** @type {any} */ (engine)[name](...given, rest);
  };
}

/** A document's base, the hash that results show. @param {Content} bytes */
async function baseOf(bytes) {
  return "sha256:" + (await host.sha256(bytes));
}

/**
 * Makes one call of a command.
 * @param {any} Document
 * @param {MethodSpec} spec @param {BaseDocument | undefined} doc @param {any[]} given @param {Uses} uses
 */
async function call(Document, spec, doc, given, { read, keep }) {
  /** @type {string} */ const format = Document.format;
  given = byName(spec, given);
  // A place is short for an option, and create needs no plan, so the options
  // may come in their stead. A plan has ops, which no option is.
  const last = spec.args.length - 1;
  const [, stead, may] = spec.args[last] ?? [];
  if ((stead === "place" || (stead === "plan" && may && !Object.hasOwn(given[last] ?? {}, "ops"))) && isOptions(given[last])) given = [...given.slice(0, last), undefined, ...given.slice(last)];
  const options = given[spec.args.length] ?? {};
  const takesFiles = /^(apply|create)/.test(spec.shape);
  checkOptions(options, [...spec.flags.map(([name]) => name), "signal", ...(takesFiles ? ["files"] : []), ...(doc ? [] : ["engine"])], spec.name, (name) => instead(spec, name));
  if (given.length > spec.args.length + 1) throw new TypeError(`${spec.name} takes ${spec.args.length + 1} arguments at most`);
  const engine = doc?.engine ?? options.engine ?? defaultEngine();
  /** The bytes of another document: a Document of the format, or a source. @param {any} value */
  const other = async (value) => {
    if (!(value instanceof BaseDocument)) return read(value, options.signal);
    if (value.format !== format) throw new TypeError(`a ${value.format} document where a ${format} one is needed`);
    return keep(BaseDocument._bytes(value));
  };
  /** @type {BackendRequest["args"]} */ const args = [format, spec.command, ...(spec.fixed ?? [])];
  /** @type {BackendRequest["args"]} */ const operands = doc ? [keep(BaseDocument._bytes(doc))] : [];
  /** @type {string | Uint8Array | undefined} */ let stdin;
  /** @type {Array<[string, string | Uint8Array]>} */ const texts = [];
  for (const [name, flag, kind] of spec.flags) {
    const value = options[name];
    if (value === undefined || value === null || value === false) continue;
    if (kind === "document") args.push(`--${flag}`, await other(value));
    else if (kind === "text") texts.push([flag, textOrBytes(name, value)]);
    else args.push(kind === "boolean" ? bare(name, flag, value) : `--${flag}=${flagText(name, kind, value)}`);
  }
  for (const [i, [name, kind, optional]] of spec.args.entries()) {
    const value = given[i];
    if ((value === undefined || value === null) && optional) continue;
    if (kind === "document") operands.push(await other(value));
    else if (kind === "string" || kind === "place") operands.push(string(name, value));
    else {
      stdin = kind === "plan" ? planText(value, format) : textOrBytes(name, value);
      operands.push("-");
    }
  }
  // Text is the input, or a file when a plan already is.
  for (const [flag, value] of texts) {
    if (stdin === undefined) {
      stdin = value;
      args.push(`--${flag}=-`);
    } else args.push(`--${flag}`, typeof value === "string" ? utf8(value) : value);
  }
  // The program wants the input of create named: without a plan or a text that is --empty.
  if (stdin === undefined && spec.command === "create") args.push("--empty");
  const files = await Promise.all(Object.entries(takesFiles ? (options.files ?? {}) : {}).map(async ([name, source]) => {
    const bytes = await read(source, options.signal);
    checkFileName(name);
    return /** @type {[string, Content]} */ ([name, bytes]);
  }));
  const writes = ["file", "apply", "create"].includes(spec.shape);
  // A dry run of create asks for the file it does not write.
  const names = writes || spec.shape === "createDryRun";
  const { stdout, out } = await engine._run({ args: [...args, "--", ...operands], stdin: stdin ?? "", files, out: names, binary: spec.shape === "bytes", signal: options.signal });
  if (spec.shape === "bytes") return typeof stdout === "string" ? new TextEncoder().encode(stdout) : ownBytes(stdout);
  if (spec.shape === "text") return text(stdout);
  const { saved, ...result } = parse(stdout);
  if (spec.shape === "json") return result;
  if (spec.shape === "file") {
    if (!out) throw new EngineFailure("the program made no file");
    return { ...result, content: isBytes(out) ? ownBytes(/** @type {Content} */ (out)) : out };
  }
  const written = saved !== undefined;
  if (!writes) return { ...result, written };
  if (written ? !out : !doc) throw new EngineFailure("the program made no document");
  // A plan that changes nothing makes no file: the result shows this document's bytes.
  const next = written ? new Document(key, engine, out, result.new_base) : new Document(key, engine, BaseDocument._bytes(/** @type {BaseDocument} */ (doc)), doc?.base);
  return { document: next, ...result, written };
}

/** The bytes of a text, without what an engine with no platform lacks. @param {string} text */
function utf8(text) {
  const escaped = encodeURIComponent(text.replace(/[\ud800-\udfff]/gu, "\ufffd"));
  return Uint8Array.from(escaped.replace(/%(..)/g, (_, hex) => String.fromCharCode(parseInt(hex, 16))), (c) => c.charCodeAt(0));
}

/**
 * The arguments of a call whose first, a text, may be among the options:
 * under its name, or as at when it is an address.
 * @param {MethodSpec} spec @param {any[]} given
 */
function byName(spec, given) {
  const [name, kind, optional] = spec.args[0] ?? [];
  if (!name || (kind !== "string" && kind !== "place") || !isOptions(given[0])) return given;
  const [options, ...more] = given;
  // An option may have the argument's name, and is then the option.
  const key = [name, ...(name === "query" ? [] : ["at"])].find((k) => Object.hasOwn(options, k) && !spec.flags.some(([flag]) => flag === k));
  if (key !== undefined) {
    const { [key]: value, ...rest } = options;
    return [value, rest, ...more];
  }
  if (kind === "place") return given;
  if (optional) return [undefined, ...given];
  throw new TypeError(`${spec.name} takes ${name} before the options: ${spec.name}(${name}, { ... })`);
}

/** What to do in place of an option a method has not, when that is known. @param {MethodSpec} spec @param {string} name */
function instead(spec, name) {
  const plain = name.replace(/[-_]/g, "").toLowerCase();
  const same = spec.flags.find(([flag]) => flag.toLowerCase() === plain);
  if (same) return `write ${same[0]}`;
  const edits = spec.shape === "apply" || spec.shape === "create";
  if (edits && /^(o|out|output)$/.test(plain)) return "the result's document has save(path)";
  if (edits && plain === "dryrun") return `${spec.name}DryRun() makes no document`;
  if (plain === "pretty") return "a result is an object: JSON.stringify(result, null, 1) prints it";
  if (plain === "regex") return "it looks for the text as it is, not for a pattern";
}

/** Refuses a file name that is more than a name. @param {unknown} name */
function checkFileName(name) {
  if (typeof name !== "string" || !/^[^/\\\0]+$/.test(name) || name === "." || name === "..") throw new TypeError(`${JSON.stringify(name)} is not a plain file name`);
  if (encodeURIComponent(name.replace(/[\ud800-\udfff]/gu, "?")).replace(/%../g, "x").length > 255) throw new TypeError(`a file name is 255 bytes at most: ${JSON.stringify(name)}`);
}

/**
 * An error of the program with its hint and suggestions in the SDK's words: a
 * call for a command line, an option for a flag.
 * @param {Record<string, any>} error @returns {Record<string, any>}
 */
function spoken(error) {
  const said = { ...error };
  if (typeof error.hint === "string") said.hint = inWords(error.hint);
  if (Array.isArray(error.suggestions)) {
    said.suggestions = error.suggestions.map((s) => Object.fromEntries(Object.entries(s).map(([k, v]) => [k, inWords(v)])));
  }
  return said;
}

/** A text of the program with calls for its command lines and options for its flags. @param {string} text */
function inWords(text) {
  const line = /`?\bdocumentdriver(?: (docx|pptx|vsdx|xlsx))? ([a-z]+)((?: (?:<\w+>|--[a-z][a-z-]*(?: \w+(?=`| --))?))*)((?:(?<=help)(?: [a-z][\w.]*(?=[ `]))+)?)`?/g;
  const said = text.replace(line, (/** @type {string[]} */ ...[, format, command, rest, topics]) => {
    const words = rest.split(" ").slice(1);
    // The document is what the method is called on.
    const args = [...topics.split(" ").slice(1).map((topic) => `"${topic}"`), ...words.filter((w) => w.startsWith("<") && w !== "<file>").map((w) => w.slice(1, -1))];
    const options = words.flatMap((w, i) => {
      if (!w.startsWith("--")) return [];
      const value = words[i + 1];
      return `${optionName(w)}: ${value && !/^[<-]/.test(value) ? `"${value}"` : "true"}`;
    });
    if (options.length) args.push(`{ ${options.join(", ")} }`);
    const on = command === "help" || command === "create" ? format : "doc";
    return `\`${on ? `${on}.` : ""}${command}(${args.join(", ")})\``;
  });
  return said.replace(/(?<![\w-])--[a-z][a-z-]*/g, optionName);
}

/** The option of a flag: --ignore-case is ignoreCase. @param {string} flag */
function optionName(flag) {
  return flag.slice(2).replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
}

/** The JSON object of a result. @param {string | Uint8Array} bytes @returns {Record<string, any>} */
function parse(bytes) {
  try {
    return JSON.parse(text(bytes));
  } catch (e) {
    throw new EngineFailure("the program's result is no JSON", { cause: e });
  }
}

/** @param {string} name @param {string} flag @param {unknown} value */
function bare(name, flag, value) {
  if (value !== true) throw new TypeError(`${name} is true or false`);
  return `--${flag}`;
}

/** @param {string} name @param {unknown} value */
function string(name, value) {
  if (typeof value !== "string") throw new TypeError(`${name} is a string${typeof value === "number" && name !== "query" ? `, not ${value}: read() shows the addresses` : ""}`);
  // It would end the argument there.
  if (value.includes("\0")) throw new TypeError(`${name} has a NUL character`);
  return value;
}

/** The text of a flag's value. @param {string} name @param {string} kind @param {any} value */
function flagText(name, kind, value) {
  const number = (/** @type {unknown} */ n) => {
    if (typeof n !== "number" || !Number.isFinite(n)) throw new TypeError(`${name} takes finite numbers`);
    return String(n);
  };
  switch (kind) {
    case "number": return number(value);
    case "strings":
    case "numbers": {
      if (kind === "strings" && typeof value === "string") return string(name, value);
      if (!Array.isArray(value)) throw new TypeError(`${name} is a list`);
      // An empty flag would mean no filter, the opposite of an empty list.
      if (value.length === 0) throw new TypeError(`${name} is empty: leave it out for no filter`);
      return value.map((v) => (kind === "numbers" ? number(v) : string(name, v))).join(",");
    }
    default: return string(name, value);
  }
}

/** The JSON of a plan. @param {any} plan @param {string} format */
function planText(plan, format) {
  if (typeof plan === "string" || isBytes(plan)) return textOrBytes("plan", plan);
  if (plan === null || typeof plan !== "object" || Array.isArray(plan)) throw new TypeError(`plan is an object of ${format} operations, { ops: [...] }, or its JSON text`);
  return JSON.stringify(plan);
}

/** @param {string} name @param {unknown} text @returns {string | Uint8Array} */
function textOrBytes(name, text) {
  if (typeof text === "string") return text;
  if (isBytes(text)) return asBytes(text);
  throw new TypeError(`${name} is a string or bytes`);
}

/** @param {unknown} v @returns {v is ArrayBufferLike | ArrayBufferView} */
export function isBytes(v) {
  return ArrayBuffer.isView(v) || v instanceof ArrayBuffer || (typeof SharedArrayBuffer === "function" && v instanceof SharedArrayBuffer);
}

/** A copy of a content's bytes. @param {Content} content */
export function contentBytes(content) {
  return host.handles?.toBytes(content) ?? new Uint8Array(content);
}

/** Bytes in a buffer of their own, not in one of Node's pools. @param {Uint8Array} b */
function ownBytes(b) {
  return new Uint8Array(b);
}

/** A copy of bytes the caller may go on to change. @param {ArrayBufferLike | ArrayBufferView} v */
function asBytes(v) {
  return ArrayBuffer.isView(v) ? new Uint8Array(v.buffer, v.byteOffset, v.byteLength).slice() : new Uint8Array(v).slice();
}

/**
 * What a call does with contents. A handle it uses stays good until it
 * ends, though the document be released meanwhile, and the handle of a
 * file the call itself read goes then, unless a document has it.
 * @typedef {{ keep: (content: Content) => Content, read: (source: any, signal?: AbortSignal) => Promise<Content> }} Uses
 */

/**
 * Runs a call, and lets go of what it used.
 * @template T @param {(uses: Uses) => Promise<T>} work @returns {Promise<T>}
 */
async function using(work) {
  /** @type {Content[]} */ const kept = [];
  let ended = false;
  // The call's own result or failure is the one to report; the host frees what is left when the script ends.
  const drop = (/** @type {Content} */ content) => host.handles?.release(content, true).catch(() => {});
  const keep = (/** @type {Content} */ content) => {
    host.handles?.hold(content);
    if (ended) drop(content); // read for a call that has failed
    else kept.push(content);
    return content;
  };
  const read = async (/** @type {any} */ source, /** @type {AbortSignal | undefined} */ signal) => {
    const content = await load(source, signal);
    return isPath(source) ? keep(content) : content;
  };
  try {
    return await work({ keep, read });
  } finally {
    ended = true;
    kept.forEach(drop);
  }
}

/** @param {unknown} source @returns {source is string | URL} */
function isPath(source) {
  return typeof source === "string" || (typeof URL === "function" && source instanceof URL);
}

/** What a source holds. @param {any} source @param {AbortSignal} [signal] @returns {Promise<Content>} */
async function load(source, signal) {
  signal?.throwIfAborted();
  if (isPath(source)) return unlessAborted(host.readFile(source), signal);
  if (isBytes(source)) return asBytes(source);
  if (typeof source?.arrayBuffer === "function") {
    if (source.ok === false) throw new TypeError(`the response is no document: HTTP status ${source.status}`);
    return new Uint8Array(await unlessAborted(source.arrayBuffer(), signal));
  }
  if (typeof source?.getReader === "function") {
    const reader = source.getReader();
    return drain(() => reader.read(), (why) => reader.cancel(why), signal);
  }
  if (source?.[Symbol.asyncIterator]) {
    const it = source[Symbol.asyncIterator]();
    // A Node stream is destroyed: its iterator would wait for the chunk that does not come.
    return drain(() => it.next(), async () => { source.destroy?.(); await it.return?.(); }, signal);
  }
  const handle = host.handles?.from(source);
  if (handle) return handle;
  throw new TypeError("a document is a path, a file URL, bytes, a Blob, a Response or a stream");
}

/**
 * The chunks of a stream as one; a stream not read to its end is cancelled.
 * @param {() => Promise<{done?: boolean, value?: any}>} next @param {(why: unknown) => Promise<unknown>} cancel @param {AbortSignal} [signal]
 */
async function drain(next, cancel, signal) {
  /** @type {Uint8Array[]} */ const chunks = [];
  let size = 0;
  try {
    for (;;) {
      const { done, value } = await unlessAborted(Promise.resolve(next()), signal);
      if (done) break;
      if (!isBytes(value)) throw new TypeError("a stream of a document gives bytes, not text or objects");
      chunks.push(asBytes(value));
      size += value.byteLength;
    }
  } catch (e) {
    cancel(e).catch(() => {}); // the first failure is the one to report
    throw e;
  }
  const whole = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    whole.set(chunk, at);
    at += chunk.length;
  }
  return whole;
}

/** Whether a last argument is an options object, not a value. @param {any} v */
function isOptions(v) {
  return v !== null && typeof v === "object" && Object.getPrototypeOf(v) === Object.prototype;
}

/** @template {object} T @param {T} o @returns {Partial<T>} */
function defined(o) {
  return /** @type {any} */ (Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined)));
}

/** Refuses a name that is no option, which would otherwise do nothing. @param {any} options @param {string[]} names @param {string} what @param {(name: string) => string | undefined} [advice] */
function checkOptions(options, names, what, advice) {
  if (options === null || typeof options !== "object") throw new TypeError(`the options of ${what} are an object`);
  for (const name of Object.keys(options)) {
    if (!names.includes(name)) throw new TypeError(`${what} has no option ${JSON.stringify(name)}: ${advice?.(name) ?? `it has ${names.join(", ")}`}`);
  }
}
