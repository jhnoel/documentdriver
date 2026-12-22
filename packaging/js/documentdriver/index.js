// The package: a module per format, and what spans them.

import { openAny, shortcut } from "./lib/core.js";
import { Document as DocxDocument } from "./docx.js";
import { Document as PptxDocument } from "./pptx.js";
import { Document as VsdxDocument } from "./vsdx.js";
import { Document as XlsxDocument } from "./xlsx.js";

export * as docx from "./docx.js";
export * as pptx from "./pptx.js";
export * as vsdx from "./vsdx.js";
export * as xlsx from "./xlsx.js";
export { Engine } from "./lib/core.js";
export { EngineError, EngineFailure, EngineTimeout } from "./lib/errors.js";

const classes = { docx: DocxDocument, pptx: PptxDocument, vsdx: VsdxDocument, xlsx: XlsxDocument };

/** @param {any} source @param {any} [options] */
export const open = (source, options) => openAny(classes, source, options);
export const recognise = shortcut("recognise");
export const version = shortcut("version");
export const help = shortcut("help");
