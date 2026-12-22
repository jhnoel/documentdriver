// The types around embed.js, which is a script, not a module: its text
// evaluates to the function Embed. See the README, "Inside another
// JavaScript engine".

import type * as sdk from "./index.js";
import type { Applied, BaseDocument, EngineOptions, Files, Output, Source } from "./lib/types.js";

/**
 * Bytes that the host keeps, by a name the host makes up. It is plain
 * data, so that it crosses as JSON; what else the object has is dropped.
 *
 * The script is not to be trusted, and the SDK in it cannot check
 * anything for you: a script can make up handles, change them, and call
 * your functions itself. So a host must
 *
 * - look up every handle it is given among those it gave to this very
 *   script, and refuse any other;
 * - never use a handle as a path, nor make one that another script could
 *   guess: crypto.randomUUID() will do, a counter or a hash will not;
 * - limit the bytes it keeps for one script, all handles together;
 * - run the WebAssembly build. The native program reads any file the host
 *   can, whose path a script may name.
 */
export interface Handle {
  readonly $handle: string;
}

/** One run of the program, as embed.js asks its host for it. Engine.run of the package takes it once bytes stand for its handles. C is what stands for the content of a file. */
export interface RunRequest<C = Uint8Array> {
  /** The command line after the program's name. Content stands for the path of a file that holds it. */
  args: Array<string | C>;
  /** The program's input; empty for none. */
  stdin: string | Uint8Array;
  /** Files to put in the program's working directory, by plain name. */
  files: Array<[name: string, bytes: C]>;
  /** Whether to give the program a file to write: put --out=<path> before the "--" in args, and return the file's content. */
  out: boolean;
  /** Whether stdout must come back as bytes; text is faster otherwise. */
  binary: boolean;
  /** The most bytes of stdout; answer { over: true } past it. */
  max: number;
  /** Milliseconds the program may run. */
  timeout: number;
}

/** What a run came to. */
export interface RunResponse<C = Uint8Array> {
  over?: boolean;
  /** The exit code. */
  code: number;
  stdout: string | Uint8Array;
  stderr: string | Uint8Array;
  /** The content of the file written, if the program made one. */
  out?: C;
}

/**
 * What the embedding program provides. Every function may return a
 * promise, and one that throws or rejects fails the script's call with
 * that error. A Host deals in bytes; a Host<Uint8Array | Handle> may give
 * a handle wherever it would give bytes, and is given back its handles,
 * as well as bytes that the script has of its own.
 */
export interface Host<C = Uint8Array> {
  run(request: RunRequest<C>): RunResponse<C> | Promise<RunResponse<C>>;
  /** Lets open() take a path. */
  readFile?(path: string): C | Promise<C>;
  /** Lets save() work. */
  writeFile?(path: string, bytes: C): unknown;
  /** The SHA-256 in hexadecimal; without it the script computes its own, which is slow in an interpreter and impossible for a handle. */
  sha256?(bytes: C): string | Promise<string>;
  /** The bytes of a handle, for toBytes(): the one way they enter the script. */
  toBytes?(handle: Handle): Uint8Array | Promise<Uint8Array>;
  /** The script is done with a handle, whose bytes may go. Free the others when the script ends. */
  release?(handle: Handle): unknown;
}

/** What embed.js has beside the package's functions, for the content of render and media and for long scripts. C is what a content may be, B what its bytes come as. */
interface Extras<C, B> {
  /** A copy of a content's bytes. */
  toBytes(content: C): B;
  /** Writes a content to a file, without bringing a handle's bytes here. */
  save(path: string, content: C): Promise<void>;
  /**
   * Lets the host free what a document or a content holds, before the
   * script ends; calls under way still finish. Do not use it afterwards. Another document of the same
   * content, such as an edit that changed nothing makes, stays good.
   */
  release(done: C | AnyDocument | Embedded<AnyDocument>): Promise<void>;
}

type AnyDocument = sdk.docx.Document | sdk.pptx.Document | sdk.vsdx.Document | sdk.xlsx.Document;
type Bytes = Uint8Array<ArrayBuffer>;

/**
 * A type of the package as it is where the host may keep the bytes:
 * Embedded<docx.Document> is a document whose toBytes() gives a promise
 * if the host has them, so always await it; sources may be handles, and
 * so may the content of render and media.
 */
export type Embedded<T> =
  0 extends 1 & T ? T
  : T extends BaseDocument ? { [K in keyof T]: K extends "toBytes" ? () => Bytes | Promise<Bytes> : Embedded<T[K]> }
  : T extends (...args: infer A) => infer R ? (...args: { [I in keyof A]: Taken<A[I]> }) => R extends Promise<infer P> ? Promise<Embedded<P>> : R
  : T extends { readonly prototype: infer D extends BaseDocument } ? (abstract new (...args: never) => Embedded<D>) & { readonly prototype: Embedded<D>; readonly format: D["format"] }
  : T extends Applied<infer D> ? Applied<Embedded<D>>
  : T extends Output ? Output<Uint8Array | Handle>
  : T;

/** An argument's type, with handles where it takes a source. */
type Taken<T> = ([Source] extends [T] ? Handle : never) | (
  T extends BaseDocument ? Embedded<T>
  : T extends Files ? { readonly [name: string]: Source | Handle }
  : "signal" extends keyof T ? { [K in keyof T]: Taken<T[K]> } // the options of a call
  : T);

type Format<F> = { readonly [K in keyof F]: Embedded<F[K]> };

/** The package where the host may keep the bytes. */
export interface EmbeddedSdk extends Pick<typeof sdk, "version" | "help" | "EngineError" | "EngineFailure" | "EngineTimeout">, Extras<Uint8Array | Handle, Bytes | Promise<Bytes>> {
  readonly docx: Format<typeof sdk.docx>;
  readonly pptx: Format<typeof sdk.pptx>;
  readonly vsdx: Format<typeof sdk.vsdx>;
  readonly xlsx: Format<typeof sdk.xlsx>;
  readonly open: Embedded<typeof sdk.open>;
  readonly recognise: Embedded<typeof sdk.recognise>;
  readonly Engine: new (options?: EngineOptions) => sdk.Engine & { recognise: Embedded<sdk.Engine["recognise"]> };
}

/** The value of embed.js, over a host that deals in bytes: the package's interface, with its own types. */
export type Embed = (host: Host) => typeof sdk & Extras<Uint8Array, Bytes>;

/** The value of embed.js, over a host that may give handles. */
export type EmbedWithHandles = (host: Host<Uint8Array | Handle>) => EmbeddedSdk;
