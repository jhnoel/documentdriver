use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetDelete is sheet.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SheetDelete {
    #[tag(json = "at", doc = "The sheet to delete: sheet:Budget, or $name.")]
    pub at: SheetAddress,
}

impl Spec for SheetDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSheetDelete is sheet.delete's entry in the operation table.
// PORT: the Go variable opSheetDelete (run_sheet_delete.go:27); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_sheet_delete() -> OpDef {
    todo!()
}

/// ownedKinds are the content types of the parts a deleted sheet may take
/// with it. A part of any other type (a pivot table, a slicer, a
/// timeline, anything unknown) refuses the delete: what else reads it is
/// not modelled.
pub(crate) static OWNED_KINDS: &'static [&'static str] = &[
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.dialogsheet+xml",
    "application/vnd.openxmlformats-officedocument.drawing+xml",
    "application/vnd.openxmlformats-officedocument.drawingml.chart+xml",
    "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml",
    "application/vnd.ms-office.chartstyle+xml",
    "application/vnd.ms-office.chartcolorstyle+xml",
    "application/vnd.ms-office.chartex+xml",
    "application/vnd.openxmlformats-officedocument.drawingml.diagramColors+xml",
    "application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml",
    "application/vnd.openxmlformats-officedocument.drawingml.diagramLayout+xml",
    "application/vnd.openxmlformats-officedocument.drawingml.diagramStyle+xml",
    "application/vnd.ms-office.drawingml.diagramDrawing+xml",
    "application/vnd.openxmlformats-officedocument.vmlDrawing",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.queryTable+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.tableSingleCells+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings",
    "application/vnd.openxmlformats-officedocument.oleObject",
    "image/gif",
    "image/jpeg",
    "image/jpg",
    "image/png",
    "image/svg+xml",
    "image/tiff",
    "image/vnd.ms-photo",
    "image/x-emf",
    "image/x-wmf",
];

impl SheetDelete {
    /// Run applies sheet.delete. Refusals, all before anything is written:
    /// not_found for the sheet; operation_failed for the only sheet, the
    /// last visible one, a workbook with a VBA project (its document modules
    /// name sheets), a relationships part that cannot be read, a sheet that
    /// owns a part outside ownedKinds, a chart or chartEx elsewhere or a
    /// pivot cache that reads it, another table's column formula that reads
    /// it, a reference DropSheet refuses, and DeleteGuard's constructs;
    /// unreadable_target for a table of the sheet that cannot be read, and
    /// for another worksheet or table that cannot be scanned and may name the
    /// sheet (its references could not be adjusted; a worksheet whose text
    /// names nothing the delete reaches is left alone, Workspace.LeavesAlone). Then every other worksheet's cell formulas and
    /// conditionalFormatting and dataValidations formulas are rewritten
    /// (DropInSheet, DropElement), the sheet goes (Workspace.DeleteSheet),
    /// the remaining defined names are rewritten, and each workbook view's
    /// active tab moves to a visible sheet (selected). The save asks for
    /// recalculation only when a formula read the sheet, and drops the
    /// calculation chain when the sheet held formulas (DropCalcChain). Deleted: the sheet and
    /// its own defined names; changed: each sheet and name rewritten; the
    /// ref-error hazard names every cell and name that became #REF!. What it
    /// leaves naming the sheet (hyperlinks, drawing text links, form control
    /// links) apply reports as dangling-link hazards at the end of the plan
    /// (DanglingLinks), where a later op may have made the sheet again.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// unreadableRels is the refusal when a relationships part cannot be
/// read: a part that reads the sheet (a chart, a pivot cache, a VBA
/// project) could go unseen.
pub(crate) fn unreadable_rels() -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// tableFormulasGuard refuses the delete when a table on sheet other has
/// a calculated-column or totals-row formula that names the deleted sheet
/// or one of its tables: table formulas are not rewritten.
pub(crate) fn table_formulas_guard(env: &Env, other: &str, order: &[String], name: &str, tables: &[String]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// sheetHasFormulas reports whether ref, a worksheet, holds a formula
/// cell (its calculation chain entries go with it). Another kind of sheet
/// holds none.
pub(crate) fn sheet_has_formulas(env: &Env, ref_: &xlsx_edit::SheetRef) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// activateVisible fixes the workbook views after deleting sheet
/// deleted, before being each view's active tab before the delete: a
/// view that was on the deleted sheet, or is now on a sheet that is not
/// visible, moves to the nearest visible sheet and selects its tab (a
/// sheet that cannot be edited is made active without selecting it).
pub(crate) fn activate_visible(env: &Env, before: &[i64], deleted: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// DanglingLink is a reference to a deleted sheet that sheet.delete
/// leaves as it was (contract §3), as the dangling-link hazard reports
/// it (ruling C10): ID the hyperlink's cell or area, or the sheet
/// holding the drawing or form control; Detail the location or formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DanglingLink {
    pub id: String,
    pub detail: String,
}

/// DanglingLinks returns the references of ws, as the plan leaves it,
/// that name a sheet in gone (sheets the plan deleted that no sheet of
/// ws is called), in tab order: on each worksheet, its cell hyperlinks
/// whose location (an internal link: no relationship) names one, id the
/// hyperlink's ref on that sheet; on every sheet, its drawings' internal
/// hyperlink locations and shape text links (sp@textlink) and its form
/// controls' formulas (ctrlProp formControlPr's fmlaLink, fmlaRange,
/// fmlaGroup and fmlaTxbx; a legacy VML control's x:Fmla* elements), id
/// the sheet. Text inside strings (INDIRECT("Gone!A1")) is not parsed.
/// A sheet or part that cannot be read is passed over: a defect of the
/// input never blocks (contract §10), and what it names is unknown.
pub fn dangling_links(ws: &Rc<xlsx_edit::Workspace>, gone: &[String]) -> Vec<DanglingLink> {
    todo!()
}

/// mayHoldLinks reports whether worksheet sr may hold cell hyperlinks,
/// so that cellLinks opens it: true when the plan touched its part
/// (touched is ws.Touched) or its part cannot be read here, and
/// otherwise when its text has "hyperlink" in it. The test is a
/// prefilter on the text, not a parse: it spares a full scan of every
/// large untouched sheet with no hyperlinks (a sheet.delete of a small
/// sheet beside a 200,000-row one took twice the time and 30 MB more
/// without it). The part is streamed (opc.Part.WriteTo), never held
/// whole, and the stream stops at the first match.
pub(crate) fn may_hold_links(ws: &xlsx_edit::Workspace, sr: &xlsx_edit::SheetRef, touched: &[String]) -> bool {
    todo!()
}

/// cellLinks returns the internal cell hyperlinks of worksheet sr (as
/// the overlay leaves them) whose location names reports true for; none
/// when the sheet or its hyperlinks cannot be read.
pub(crate) fn cell_links(ws: &Rc<xlsx_edit::Workspace>, sr: &xlsx_edit::SheetRef, names: &mut dyn FnMut(&str) -> bool) -> Vec<DanglingLink> {
    todo!()
}

/// partLinks returns the references sr's drawings and form controls
/// hold (DanglingLinks) that names reports true for, id the sheet, in
/// the order of sr's relationships; a part or relationships part that
/// cannot be read gives none.
pub(crate) fn part_links(ws: &xlsx_edit::Workspace, sr: &xlsx_edit::SheetRef, names: &mut dyn FnMut(&str) -> bool) -> Vec<DanglingLink> {
    todo!()
}

/// drawingLinks returns the locations of drawing part's internal
/// hyperlinks (relationship targets "#Sheet!A1"); none when its
/// relationships cannot be read.
pub(crate) fn drawing_links(ws: &xlsx_edit::Workspace, part: &str) -> Vec<String> {
    todo!()
}

/// linkFormulas returns the formulas a drawing part's shapes link their
/// text to (sp@textlink; control false) or a form control part's
/// formControlPr formula attributes (formControlAttrs; control true), in
/// document order; none when src does not scan.
pub(crate) fn link_formulas(src: &str, control: bool) -> Vec<String> {
    todo!()
}

/// linkFormulaVisitor collects linkFormulas' attribute values.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LinkFormulaVisitor {
    pub(crate) control: bool,
    pub(crate) found: Vec<String>,
}

impl ooxml_tree::Visitor for LinkFormulaVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl LinkFormulaVisitor {
    /// Start collects the formula attributes of an sp (a drawing) or a
    /// formControlPr (a form control).
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End does nothing: the formulas are attributes.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf does nothing: the formulas are attributes.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// vmlFormulas returns the texts of a VML part's x:Fmla* elements (a
/// legacy form control's formulas), decoded, in document order; none
/// when src does not lex. VML as Excel writes it is not well-formed XML,
/// so it is walked as xmlscan tokens (as vmlNamesSheet does).
pub(crate) fn vml_formulas(src: &str) -> Vec<String> {
    todo!()
}

gostd::sentinel! {
    /// errFound stops containsWriter's stream at its first match.
    pub(crate) fn err_found = "found"
}

/// containsWriter is an io.Writer that looks for needle in the bytes
/// streamed through it, across write boundaries, and fails with
/// errFound once it has seen it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ContainsWriter {
    pub(crate) needle: Vec<u8>,
    /// the last len(needle)-1 bytes written
    pub(crate) tail: Vec<u8>,
}

impl ContainsWriter {
    /// Write looks for the needle in p and where it straddles the previous
    /// write; it reports errFound on a match.
    pub fn write(&mut self, p: &[u8]) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}
