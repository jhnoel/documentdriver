// The types around embed.js, which is a script, not a module: its text
// evaluates to the function Embed. See the README, "Inside another
// JavaScript engine".

import type * as sdk from "./index.js";

/** One run of the program, as embed.js asks its host for it. Engine.run of the package takes it as it is. */
export interface RunRequest {
  /** The command line after the program's name. Bytes stand for the path of a file that holds them. */
  args: Array<string | Uint8Array>;
  /** The program's input; empty for none. */
  stdin: string | Uint8Array;
  /** Files to put in the program's working directory, by plain name. */
  files: Array<[name: string, bytes: Uint8Array]>;
  /** Whether to give the program a file to write: put --out=<path> before the "--" in args, and return the file's bytes. */
  out: boolean;
  /** Whether stdout must come back as bytes; text is faster otherwise. */
  binary: boolean;
  /** The most bytes of stdout; answer { over: true } past it. */
  max: number;
  /** Milliseconds the program may run. */
  timeout: number;
}

/** What a run came to. */
export interface RunResponse {
  over?: boolean;
  /** The exit code. */
  code: number;
  stdout: string | Uint8Array;
  stderr: string | Uint8Array;
  /** The bytes of the file written, if the program made one. */
  out?: Uint8Array;
}

/** What the embedding program provides. Every function may return a promise. */
export interface Host {
  run(request: RunRequest): RunResponse | Promise<RunResponse>;
  /** Lets open() take a path. */
  readFile?(path: string): Uint8Array | Promise<Uint8Array>;
  /** Lets save() work. */
  writeFile?(path: string, bytes: Uint8Array): unknown;
  /** The SHA-256 in hexadecimal; without it the script computes its own, which is slow in an interpreter. */
  sha256?(bytes: Uint8Array): string | Promise<string>;
}

/** The package's interface, over a host. */
export type Embed = (host: Host) => typeof sdk;
