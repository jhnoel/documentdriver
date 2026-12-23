// The package: a module per format, and what spans them.

import { helpOf, openAny, shortcut } from "./lib/core.js";
import * as docx from "./docx.js";
import * as pptx from "./pptx.js";
import * as vsdx from "./vsdx.js";
import * as xlsx from "./xlsx.js";

export { docx, pptx, vsdx, xlsx };
export { Engine } from "./lib/core.js";
export { EngineError, EngineFailure, EngineTimeout } from "./lib/errors.js";

const classes = { docx: docx.Document, pptx: pptx.Document, vsdx: vsdx.Document, xlsx: xlsx.Document };

/** @param {any} source @param {any} [options] */
export const open = (source, options) => openAny(classes, source, options);
export const recognise = shortcut("recognise");
export const version = shortcut("version");
export const help = helpOf({ docx, pptx, vsdx, xlsx });
