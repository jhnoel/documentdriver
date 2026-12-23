// The types of what is the same for every format. The formats' own are
// generated.

import type { RunRequest, RunResponse } from "../embed.js";
import type { ErrorCode } from "./codes.js";
export type { ErrorCode };

/** A JSON value a plan holds; a key whose value is undefined is not sent. */
export type Json = string | number | boolean | null | undefined | readonly Json[] | { readonly [key: string]: Json };

/**
 * Where a document's bytes come from: the path or file URL of a file
 * (not in a browser), bytes, a Blob or File, a fetched Response, or a
 * stream. It is read once and whole.
 */
export type Source =
  | string
  | URL
  | ArrayBufferView
  | ArrayBufferLike
  | { arrayBuffer(): Promise<ArrayBuffer> }
  | ReadableStream<Uint8Array>
  | AsyncIterable<Uint8Array>;

/** Files by plain name, which a plan or HTML then names: { "logo.png": bytes }. */
export type Files = { readonly [name: string]: Source };

/** What every call takes. */
export interface CallOptions {
  /** Stops the call, reading its sources included, which then throws the signal's reason. */
  signal?: AbortSignal;
}

/** Where to find the WebAssembly build: true for that of @documentdriver/wasm, a URL (or, in Node, a path), a Response, bytes, or a compiled WebAssembly.Module, which is the object (not every project has a type for it). */
export type WasmSource = true | string | URL | Response | ArrayBufferView | ArrayBufferLike | object;

/** An engine's settings. */
export interface EngineOptions {
  /** Milliseconds a call may run; 180,000 if left out, Infinity for no limit. The WebAssembly build runs on the caller's thread, where nothing can stop it: there the limit has no effect. */
  timeout?: number;
  /** The most bytes a call may print; 64 MiB if left out. More is an EngineFailure. A document made is not counted. */
  maxResult?: number;
  /** Run the WebAssembly build. It reaches no file, network or environment but what the call is given. */
  wasm?: WasmSource;
  /** Where the WebAssembly build finds its fonts, if not in @documentdriver/wasm: the URL (or, in Node, the path) of a directory with that package's fonts. They are read once, when a Visio drawing is first measured or drawn. */
  fonts?: string | URL;
  /** Native only: the path of the program to run, instead of the package's. */
  binary?: string;
  /** Native only: variables for the program's environment, over the inherited ones. */
  env?: Readonly<Record<string, string>>;
  /** Native only: the variables passed on from this process; PATH, HOME, DD_SOFFICE and PPTX_SOFFICE if left out, which finding LibreOffice takes. */
  inherit?: readonly string[];
  /** Native only: the directory for a call's private files, instead of the system's temporary one. */
  scratch?: string;
}

/** The settings calls run with. It holds nothing else: no process, file or connection is open between calls. */
export class Engine {
  constructor(options?: EngineOptions);
  /** The program's version, the contract's, and the formats. */
  version(options?: CallOptions): Promise<{ tool: string; version: string; contract: number; formats: string[] }>;
  /** The program's help: of itself, of a format, or of a command, a topic or an operation of one. */
  help(format?: string, topic?: string, options?: CallOptions): Promise<string>;
  help(format: string, ...topics: [...string[], CallOptions]): Promise<string>;
  help(format: string, ...topics: string[]): Promise<string>;
  /** The format a document states: "docx", "pptx", "vsdx" or "xlsx". */
  recognise(source: Source, options?: CallOptions): Promise<string>;
  /**
   * Runs a request of embed.js, for a program that embeds a JavaScript
   * engine; this engine's limits hold. The native program can read any
   * file this process can: for scripts you do not trust, use an engine
   * with wasm.
   */
  run(request: RunRequest, options?: CallOptions): Promise<RunResponse>;
}

/** The program's JSON result, under its own keys. */
export interface Result {
  format: string;
  /** The document's base: what identifies these exact bytes. */
  base?: string;
  /** What the program left out of the result, and why. */
  notes?: any[];
  [key: string]: any;
}

/** The result of a plan. */
export interface EditResult extends Result {
  dry_run: boolean;
  /** Whether a new document was made: false for a dry run and for a plan that changes nothing. */
  written: boolean;
  /** The base of the document as the plan leaves it. */
  new_base?: string;
  /** The addresses the plan's names ("as") stand for. */
  aliases?: Record<string, string>;
  changed?: any[];
  deleted?: string[];
  /** What to know before using the result, such as values Excel must recalculate. */
  hazards?: Array<{ kind: string; id: string; detail?: string; new?: boolean; [key: string]: any }>;
  /** The parts of the package that differ. */
  parts?: string[];
}

/** The result of apply; document is the new document, or one of the same bytes when the plan changes nothing. */
export interface Applied<D> extends EditResult { document: D }

/** The result of create. */
export interface Created<D> extends EditResult { document: D }

/** The result of a call that makes a file that is no document. */
export interface Output<C = Uint8Array> extends Result {
  content: C;
}

/** What the documents of every format have. */
export class BaseDocument {
  protected constructor();
  readonly format: string;
  /** "sha256:…" of the document's bytes; a plan with this base applies to no other. */
  readonly base: string;
  readonly engine: Engine;
  /** A copy of the document's bytes. */
  toBytes(): Uint8Array<ArrayBuffer>;
  /** Writes the document to a file, replacing one at once and keeping its mode. Not in a browser: use toBytes(). */
  save(path: string | URL): Promise<void>;
  /** The format's help: how to work with it, or what methods, topics or operations do. */
  help(...topics: [...string[], CallOptions]): Promise<string>;
  help(...topics: string[]): Promise<string>;
  toJSON(): { format: string; base: string; methods: string };
}

/** One of the errors of a refusal. */
export interface ErrorDetail {
  code: ErrorCode | (string & {});
  message: string;
  /** What is wrong, as a path into the plan ("ops[2].at"), a flag or an address. */
  path?: string;
  hint?: string;
  detail?: any;
  matches?: any[];
  /** Where, in the JSON text of the plan as it was sent. */
  span?: any;
  [key: string]: any;
}

/** The program refused the call; nothing was made. The properties are the first error's; a plan's faults come together in errors. */
export class EngineError extends Error {
  readonly name: "EngineError";
  readonly code: ErrorCode | (string & {});
  readonly path?: string;
  readonly hint?: string;
  readonly detail?: any;
  readonly matches?: any[];
  readonly span?: any;
  readonly format?: string;
  readonly errors: ErrorDetail[];
}

/** A failure that is no refusal: the program cannot run or broke, or its result is over maxResult. */
export class EngineFailure extends Error {
  readonly name: string;
}

/** The call ran past the engine's timeout. */
export class EngineTimeout extends EngineFailure {}
