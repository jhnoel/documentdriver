use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatRow is row.format (docxdriver's format_row).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct FormatRow {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "format")]
    pub format: RowFormat,
}

impl Spec for FormatRow {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRowFormat is row.format's entry in the operation table.
// PORT: the Go variable opRowFormat (run_row_format.go:14); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_row_format() -> OpDef {
    todo!()
}

/// rowClears are the row properties clear removes, by field.
pub(crate) static ROW_CLEARS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([("allow_split", "cantSplit"), ("height", "trHeight"), ("repeating_header", "tblHeader")]));

impl FormatRow {
    /// Run formats a row (tables.rs format_row): its height and height rule,
    /// whether it repeats as a header and whether it may break across pages,
    /// recorded as a w:trPrChange; direct mode accepts it. A row with a
    /// pending property change is refused, and so is a row another author's
    /// pending insertion or deletion marks, in both modes (docxdriver refuses
    /// it only when tracking).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
