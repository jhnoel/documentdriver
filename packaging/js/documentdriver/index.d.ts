import type { CallOptions, Engine, Source } from "./lib/types.js";
import type { Document as DocxDocument } from "./docx.js";
import type { Document as PptxDocument } from "./pptx.js";
import type { Document as VsdxDocument } from "./vsdx.js";
import type { Document as XlsxDocument } from "./xlsx.js";

export * as docx from "./docx.js";
export * as pptx from "./pptx.js";
export * as vsdx from "./vsdx.js";
export * as xlsx from "./xlsx.js";
export { Engine, EngineError, EngineFailure, EngineTimeout } from "./lib/types.js";
export type {
  Applied, BaseDocument, CallOptions, Created, EditResult, EngineOptions, ErrorCode, ErrorDetail, Files, Json, Output, Result, Source, WasmSource,
} from "./lib/types.js";

/** Opens a document of whatever format it states; its format property tells which class it is. */
export function open(source: Source, options?: CallOptions & { engine?: Engine }): Promise<DocxDocument | PptxDocument | VsdxDocument | XlsxDocument>;
/** The format a document states: "docx", "pptx", "vsdx" or "xlsx". */
export function recognise(source: Source, options?: CallOptions & { engine?: Engine }): Promise<string>;
/** The program's version, the contract's, and the formats. */
export function version(options?: CallOptions & { engine?: Engine }): Promise<{ tool: string; version: string; contract: number; formats: string[] }>;
/** The program's help: of itself, of a format, or of a command, a topic or an operation of one. */
export function help(options?: CallOptions & { engine?: Engine }): Promise<string>;
export function help(format: string, options?: CallOptions & { engine?: Engine }): Promise<string>;
export function help(format?: string, topic?: string, options?: CallOptions & { engine?: Engine }): Promise<string>;
