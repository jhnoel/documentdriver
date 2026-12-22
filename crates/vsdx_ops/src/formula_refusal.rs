use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// formulaCell is one cell a write refuses because vsdx does not
/// evaluate its formula: the cell's stored name and formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FormulaCell {
    pub(crate) name: String,
    pub(crate) formula: String,
}

/// formulaRefusal reports the refusal of a write to the address
/// whose cells are bound to formulas vsdx does not evaluate:
/// operation_failed at field (the field written, at for
/// object.move), message "<address> <cell> is bound to a formula
/// vsdx does not evaluate", and detail each cell as
/// "<cell> F=<formula>", "; "-separated, at most ten.
pub(crate) fn formula_refusal(address: &str, field: &str, cells: &[FormulaCell]) -> std::result::Result<(), gostd::Error> {
    todo!()
}
