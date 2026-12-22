use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetAdd is sheet.add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SheetAdd {
    #[tag(json = "name", doc = "The new sheet's name: 1 to 31 characters, none of : \\ / ? * [ ], not starting or ending with an apostrophe, not History.")]
    pub name: String,
    #[tag(json = "as", doc = "A name for the new sheet; later operations write $name for it.")]
    pub as_: Option<String>,
}

impl Spec for SheetAdd {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSheetAdd is sheet.add's entry in the operation table.
// PORT: the Go variable opSheetAdd (run_sheet_add.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_sheet_add() -> OpDef {
    todo!()
}

impl SheetAdd {
    /// Run (chunk G11): a sheet whose name equals an existing one ignoring
    /// case is operation_failed (path name). It adds the part
    /// worksheets/sheetN.xml beside the workbook part (/xl/worksheets/ for
    /// /xl/workbook.xml; the first free N) with a blank worksheet
    /// in the workbook's namespace (Transitional or Strict, as the workbook
    /// part), its content-type override (ctypes.CTSpreadsheetmlWorksheet),
    /// a workbook relationship (ctypes.RelWorksheet, Rels.Add) and
    /// <sheet name sheetId r:id> appended to sheets (sheetId the largest plus
    /// one), then ReloadBook. Created: "sheet:Name". Changed: the sheet.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
