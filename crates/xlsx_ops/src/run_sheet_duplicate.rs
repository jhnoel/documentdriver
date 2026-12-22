use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetDuplicate is sheet.duplicate.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct SheetDuplicate {
    #[tag(json = "at", doc = "The worksheet to copy: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(json = "name", doc = "The copy's name: 1 to 31 characters, none of : \\ / ? * [ ], not starting or ending with an apostrophe, not History.")]
    pub name: String,
    #[tag(json = "as", doc = "A name for the copy; later operations write $name for it.")]
    pub as_: Option<String>,
    #[tag(json = "to", doc = "The sheet the copy goes next to, with position; left out, the copy goes right after at.")]
    pub to: Option<SheetAddress>,
    #[tag(json = "position", doc = "Before or after to; given with to only.", enum_ = "before,after")]
    pub position: Option<Position>,
}

impl Spec for SheetDuplicate {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSheetDuplicate is sheet.duplicate's entry in the operation table.
// PORT: the Go variable opSheetDuplicate (run_sheet_duplicate.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_sheet_duplicate() -> OpDef {
    todo!()
}

impl SheetDuplicate {
    /// Run applies sheet.duplicate. Refusals, all before anything is
    /// written: not_found for at or to; operation_failed at at for a sheet
    /// that is not a worksheet, a workbook with a VBA project (its document
    /// modules are bound to sheets by code name), a relationship the copy
    /// cannot keep (edit.CopyableRel: tables, drawings and charts, comments
    /// and VML, pivot tables, controls, anything else; detail names it),
    /// and a sheet-scoped name whose formula DuplicateNameText cannot
    /// rewrite; operation_failed at name for a name in use (ignoring case);
    /// unreadable_target at at for a sheet or relationships part that cannot
    /// be read. Then the sheet's text as the plan leaves it is copied
    /// (DuplicateSheetXML) into a new part with its relationships
    /// (Workspace.CopySheet), its sheet-scoped names are copied scoped to the
    /// copy (CopyDefinedNames, DuplicateNameText), and the copy moves next to
    /// to, or right after at (MoveSheet; names by tab index follow). The save
    /// asks for recalculation when the copy lands inside a 3-D span, and
    /// drops the calculation chain when the copy holds formulas (their cells
    /// are not in it). Created: "sheet:Name". Changed: the copy and each
    /// copied name. Copied: the copy's part and the source's, so that the
    /// gate lets the copy hold the defects its source had in the input
    /// (an empty mergeCells; a reference naming no entry: a style index past
    /// cellXfs, a shared-string index past the strings, a dxfId of a
    /// conditional format, filter or sort that names no dxfs entry: contract
    /// §10, rulings C17 and C18), reported as hazards on the copy naming the
    /// source, and refuses anything more.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// relConstruct names what a worksheet relationship of type typ holds,
/// for a refusal's detail: the construct for the types the corpus
/// sheets hold, else the type itself.
pub(crate) fn rel_construct(typ: &str) -> String {
    todo!()
}
