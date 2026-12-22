use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NameAdd is name.add.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct NameAdd {
    #[tag(json = "name", doc = "The name: starts with a letter, _ or \\; letters, digits, _ and . after; not a cell reference such as A1 or R1C1; at most 255 characters.")]
    pub name: String,
    #[tag(json = "refers_to", doc = "What it refers to, as a formula: =Budget!$A$1:$B$10, =0.2.", chars = "xml")]
    pub refers_to: String,
    #[tag(json = "scope", doc = "workbook (default) or a sheet: sheet:Budget.")]
    pub scope: Option<NameScope>,
}

impl Spec for NameAdd {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opNameAdd is name.add's entry in the operation table.
// PORT: the Go variable opNameAdd (run_name_add.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_name_add() -> OpDef {
    todo!()
}

impl NameAdd {
    /// Run (chunk G13): a name that exists in the same scope (ignoring case)
    /// is operation_failed (path name); a scope sheet that does not exist is
    /// not_found (path scope). It appends <definedName name localSheetId?>
    /// with the stored formula (formula.Store, no "=") to definedNames
    /// (created in x:CT_Workbook order), and marks values (MarkValues).
    /// Changed: the name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
