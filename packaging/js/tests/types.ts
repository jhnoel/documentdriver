// Checked, not run: what the published types take and refuse.

import { docx, open, xlsx, type EngineError } from "../documentdriver/index.js";
import type { Op } from "../documentdriver/pptx.js";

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
  // @ts-expect-error: a value outside the list
  await doc.read({ view: "finl" });
  // @ts-expect-error: a document is made by open or create
  new docx.Document();
}
