use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetRename is sheet.rename.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SheetRename {
    #[tag(json = "at", doc = "The sheet: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(json = "name", doc = "The new name (rules as for sheet.add).")]
    pub name: String,
}

impl Spec for SheetRename {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSheetRename is sheet.rename's entry in the operation table.
// PORT: the Go variable opSheetRename (run_sheet_rename.go:24); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_sheet_rename() -> OpDef {
    todo!()
}

impl SheetRename {
    /// Run (chunk G12): not_found for the sheet; a name taken by another
    /// sheet (ignoring case) is operation_failed (path name); the same name
    /// is a no-op. First RenameGuard (renameguard.go, K15) over the chart,
    /// chartEx, pivot-cache, external-link, drawing, form control and VML
    /// parts (renameGuardParts), refusing with operation_failed and the
    /// construct as detail; the drawings' internal hyperlinks are renamed in
    /// memory (RenameDrawingLinks, ruling C8), one that names the sheet and
    /// does not lex refusing, and written after the rename (setDrawingLinks:
    /// opc.Rels.SetTarget, the relationships part declared); and every
    /// table part's column formulas are rewritten in memory (RenameTable),
    /// a table that cannot be read refusing with unreadable_target. Then it
    /// renames (WS.RenameSheet), rewrites every cell formula that names the
    /// sheet (RenameInSheet per worksheet, written with Sheet.SetFormulaText,
    /// Released when unchanged), defined names (RenameText,
    /// SetDefinedNameTexts), each sheet's conditionalFormatting,
    /// dataValidations and hyperlinks (RenameElement, renameelement.go, K16)
    /// and extLst (RenameExtLst: x14 formats, validations, sparklines;
    /// Element/SetElement), and the changed table parts (SetPartText). It
    /// records env.Renamed = [old, new] so apply rebases earlier units and
    /// aliases. When an earlier operation of the plan renamed the sheet, a
    /// rewritten text that differs from the input's only in how sheet
    /// prefixes are spelt is written as the input held it
    /// (renamerestore.go: rulings R2, R4). Changed: every sheet whose
    /// formulas or tables' formulas changed and the renamed sheet, each
    /// followed by the ranges of its hyperlinks whose location the rename
    /// rewrote (Env.ChangedLink; the sheet, for such a link whose ref does
    /// not parse), then its tables (read shows them under its new name), then
    /// the names scoped to it (their addresses carry its name) and the names
    /// whose text names it, in read's order. Another worksheet that cannot
    /// be edited is left alone when its text names nothing the rename changes
    /// (Workspace.LeavesAlone); otherwise it is unreadable_target at at,
    /// naming the renamed sheet by its old name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// renameGuardParts reads the parts RenameGuard checks: by content type
/// the charts, chartExs, pivot caches, external links, drawings and VML
/// parts, and by relationship the form controls (ctrlProp parts, which
/// have no content type of their own in ctypes). It also returns the
/// drawings' internal hyperlinks (hyperlink relationships, not
/// external, whose target starts with "#") for RenameDrawingLinks, each
/// marked Shadowed when an earlier relationship of its part has its id.
/// A relationships part that cannot be read refuses: a form control or
/// a drawing hyperlink that names the sheet could go unseen; so does a
/// part whose bytes cannot be read (guardText).
pub(crate) fn rename_guard_parts(env: &Env) -> std::result::Result<(RenameParts, Vec<DrawingLink>), gostd::Error> {
    todo!()
}

/// setDrawingLinks writes the drawing hyperlinks RenameDrawingLinks
/// rewrote: each one's target becomes "#" and its new location
/// (opc.Rels.SetTarget, which changes only that attribute), its
/// drawing's relationships part declared in the write set.
pub(crate) fn set_drawing_links(env: &Env, links: &[DrawingLink]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// guardText is part's text for RenameGuard. A part whose bytes cannot be
/// read (a corrupt zip member) refuses with operation_failed: whether it
/// names the sheet is unknown.
pub(crate) fn guard_text(env: &Env, part: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// tableRename is one table part's new text for a sheet rename and the
/// number of its formulas that changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableRename {
    pub(crate) part: String,
    pub(crate) text: String,
    pub(crate) count: i64,
}

/// renameTables returns, by worksheet index (stable across the rename,
/// which changes the sheet's name), the table parts whose
/// calculated-column or totals-row formulas name sheet old (RenameTable
/// with name), nothing written yet, and the names of the tables on sheet
/// old itself, in its order (read's): each is shown under the new name.
/// A worksheet whose tables cannot be listed, or a table part that cannot
/// be scanned, refuses with unreadable_target: its formulas could keep the
/// old name. A part keep finds differs from its input only in spelling
/// gets its input text.
pub(crate) fn rename_tables(env: &Env, old: &str, name: &str, keep: &RenameRestore) -> std::result::Result<(std::collections::BTreeMap<i64, Vec<TableRename>>, Vec<String>), gostd::Error> {
    todo!()
}

/// invalidFormula turns a kernel's *InvalidFormula into the refusal help
/// lists ("a formula naming the sheet that does not lex cleanly"):
/// operation_failed at at, the detail naming where (format with what,
/// then the cell the kernel knows, qualified by the sheet). Any other
/// error is returned as it is.
pub(crate) fn invalid_formula(err: &gostd::Error, old: &str, format: &str, what: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
