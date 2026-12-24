// Checked, not run: what the published types take and refuse.

import { docx, open, pptx, xlsx, type EngineError } from "../documentdriver/index.js";
import type { Embed, Embedded, EmbedWithHandles, Handle, Host, RunRequest } from "../documentdriver/embed.js";
import type { Color, Line, Op } from "../documentdriver/pptx.js";
import type { Op as DrawingOp } from "../documentdriver/vsdx.js";
import type { Op as WordOp } from "../documentdriver/docx.js";

export async function types(e: EngineError): Promise<void> {
  const doc = await docx.open("a.docx");
  const { document, aliases } = await doc.apply({ change_mode: "track", ops: [{ op: "text.replace", at: "x", select: "a", with: "b" }] });
  const same: docx.Document = document;
  const names: Record<string, string> | undefined = aliases;
  if (e.code === "stale_base") void [same, names];

  const any = await open("a");
  if (any.format === "docx") await any.diff(doc);
  // @ts-expect-error: only a Word document can be compared
  await any.diff(doc);

  const shape: Op = { op: "object.move", at: "slide1/s4", dx: 5 };
  void shape;
  // @ts-expect-error: change_mode is required
  await doc.apply({ ops: [] });
  // @ts-expect-error: text.replace needs with
  await doc.apply({ change_mode: "direct", ops: [{ op: "text.replace", at: "x", select: "a" }] });
  // @ts-expect-error: no such operation
  await doc.apply({ change_mode: "direct", ops: [{ op: "text.swap", at: "x" }] });
  // @ts-expect-error: a misspelt field
  await xlsx.create({ ops: [{ op: "cell.set", at: "A!A1", valeu: 1, value: 2 }] });
  await pptx.create({ ops: [{ op: "slide.add", layout: "slideLayout1" }] }, { size: "4:3" });
  // @ts-expect-error: a size the program does not have
  await pptx.create(undefined, { size: "16:10" });
  // @ts-expect-error: a value outside the list
  await doc.read({ view: "finl" });
  // @ts-expect-error: a render names its slide
  if (any.format === "pptx") await any.render();
  // @ts-expect-error: a document is made by open or create
  new docx.Document();
}

export function nested(): void {
  const colors: ("none" | Color)[] = [
    "none",
    { hex: "#FF0000" },
    { scheme: "accent1", mods: [{ lum_mod: 75000 }, "inv"], hex: "#112233" },
    { hsl: [0, 1, 2] },
    { type: "grad_fill" },
  ];
  const lines: Line[] = [{}, { width: 2, color: { hex: "#FF0000" }, dash: "sys_dash", end: { arrow: "triangle", size: "large" } }, { begin: "oval" }];
  const shape: Op = { op: "object.add", at: "slide1", kind: "shape", name: "", geom: "rect", fill: { scheme: "tx1" }, line: "none", text_block: { insets: { top: 4 } }, adj: { adj: 5 } };
  const link: DrawingOp = { op: "object.add", at: "page0", kind: "connector", line: { color: "#FF0000", begin: "dot", end: { arrow: "triangle", size: 3 } } };
  const hatch: DrawingOp = { op: "object.set", at: "page0/s1", fill: { pattern: "hatch_up", bg: { hex: "#FFFFFF" } } };
  const spaced: WordOp = { op: "paragraph.format", at: "0A1B2C3D", line_spacing: { mode: "exact", value: 14 }, clear: ["style"] };
  void [colors, lines, shape, link, hatch, spaced];
  const text: Op = { op: "object.set", at: "slide1/s4", fill: "#FF0000", line: { color: "#00FF00" } };
  // @ts-expect-error: no such key
  const key: Color = { color: "red" };
  const mods: Color = { hex: "#FF0000", mods: [{ alpha: 1 }] };
  // @ts-expect-error: one colour, not two
  const two: Color = { scheme: "accent1", preset: "red" };
  // @ts-expect-error: no such theme colour
  const scheme: Color = { scheme: "accent9" };
  // @ts-expect-error: the width is width
  const width: Line = { w: 2 };
  // @ts-expect-error: no such dash
  const dash: Line = { dash: "dashed" };
  // @ts-expect-error: no such arrowhead
  const head: Line = { head: "triangle w=big" };
  // @ts-expect-error: no such kind of shape
  const kind: DrawingOp = { op: "object.add", at: "page0", kind: "shape" };
  // @ts-expect-error: a solid fill has no background
  const solid: DrawingOp = { op: "object.set", at: "page0/s1", fill: { hex: "#FF0000", bg: "none" } };
  // @ts-expect-error: line spacing needs its value
  const spacing: WordOp = { op: "paragraph.format", at: "0A1B2C3D", line_spacing: { mode: "exact" } };
  // @ts-expect-error: a list of paragraphs
  const gone: WordOp = { op: "paragraph.delete", at: "0A1B2C3D" };
  void [text, key, mods, two, scheme, width, dash, head, kind, solid, spacing, gone];
}

export async function embedded(embed: Embed, embedWithHandles: EmbedWithHandles, run: Host["run"], kept: Host<Uint8Array | Handle>, handle: Handle, unknown: unknown): Promise<void> {
  // A host of bytes: the package's own types.
  const plain: ReturnType<Embed> = embed({ run, readFile: () => new Uint8Array() });
  const its: docx.Document = await plain.docx.open("a");
  const bytes: Uint8Array = its.toBytes();
  // @ts-expect-error: there are no handles here
  await plain.docx.open(handle);

  // @ts-expect-error: it gives handles
  embed(kept);
  const dd = embedWithHandles(kept);
  const doc = await dd.docx.open("a");
  const { document, aliases } = await doc.apply({ change_mode: "track", ops: [] }, { files: { "a.png": handle, "b.png": bytes } });
  const names: Record<string, string> | undefined = aliases;
  const next: Embedded<docx.Document> = document;
  await next.diff(doc);
  await next.diff(handle);
  await next.validate({ against: await dd.docx.open(handle), signal: new AbortController().signal });
  const real: Uint8Array = await next.toBytes();
  // @ts-expect-error: the bytes may be a promise
  const now: Uint8Array = next.toBytes();
  // @ts-expect-error: change_mode is still required
  await doc.apply({ ops: [] });
  // @ts-expect-error: still no such option
  await doc.find("a", { ignorecase: true });

  const any = await dd.open(handle);
  if (any.format === "vsdx") {
    const { content } = await any.render({ page: "page0" });
    await any.read("page0", { units: "in" });
    await any.render("page0", { renderer: "svg" });
    // @ts-expect-error: a page is needed
    await any.render({ renderer: "svg" });
    await dd.save("a.svg", content);
    void [await dd.toBytes(content), dd.release(content), dd.release(any)];
    // @ts-expect-error: only a Word document can be compared
    await any.diff(doc);
    // @ts-expect-error: the host may hold the bytes
    content.length;
  }
  if (any instanceof dd.xlsx.Document) await any.read({ range: "A!A1" });
  if (unknown instanceof dd.docx.Document) await unknown.diff(handle);
  // @ts-expect-error: a document is made by open or create
  new dd.docx.Document();
  const base: string = doc.toJSON().base;
  // @ts-expect-error: the base is a string
  const number: number = doc.toJSON().base;
  const format: string = await new dd.Engine({ timeout: 5 }).recognise(handle);
  await dd.docx.open("a", { engine: new dd.Engine() });
  // @ts-expect-error: a path is no content
  await dd.save("a", "b");
  // @ts-expect-error: a handle is no string
  await dd.docx.open({ $handle: 5 });
  const sent: RunRequest<Uint8Array | Handle> = { args: ["a", handle], stdin: "", files: [["a", handle]], out: true, binary: false, max: 1, timeout: 1 };
  // @ts-expect-error: the package's engine runs on bytes
  await new dd.Engine().run(sent);
  // @ts-expect-error: the package itself has no handles
  await docx.open(handle);
  void [names, real, now, base, number, format];
}
