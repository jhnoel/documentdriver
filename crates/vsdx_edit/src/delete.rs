use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// cellBegTrigger is the begin trigger cell of a dynamic connector.
pub(crate) const CELL_BEG_TRIGGER: &str = "BegTrigger";

/// cellEndTrigger is the end trigger cell of a dynamic connector.
pub(crate) const CELL_END_TRIGGER: &str = "EndTrigger";

/// walkGluePrefix is the _WALKGLUE formula prefix of a dynamic
/// connector end.
pub(crate) const WALK_GLUE_PREFIX: &str = "_WALKGLUE";

impl Workspace {
    /// DeleteShape deletes the shape at shape: the Shape element with its
    /// children, every Connect row naming a shape whose first occurrence
    /// is deleted (FromSheet or ToSheet, end or control), and the glue
    /// formulas of surviving connectors glued to a deleted shape (the
    /// PAR(PNT(Sheet.N!...)) end formula, the _WALKGLUE end formula and
    /// the _XFTRIGGER trigger formula), keeping each cell's V; a Connects
    /// element this plan created that is left empty goes too
    /// (deleteConnectRows), and so does the page's Shapes when this plan
    /// created it and it is left empty (deleteMadeShapes). It returns
    /// the deleted addresses in document order and the freed survivors'
    /// addresses. A missing shape is an ErrNotFound error.
    pub fn delete_shape(&self, shape: &str) -> std::result::Result<(Vec<String>, Vec<String>), gostd::Error> {
        todo!()
    }
}

/// freeEnd is one connector end a write frees from its glue: the
/// connector's Shape element and whether the end is its begin.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct FreeEnd {
    pub(crate) shape: Option<Node>,
    pub(crate) begin: bool,
}

impl Workspace {
    /// freeEnds removes the glue formulas of each end in frees, keeping
    /// every cell's V: the end's X and Y formulas when they name a shape of
    /// targets through Sheet.N! (the PAR(PNT(Sheet.N!...)) form) or are
    /// _WALKGLUE, and its trigger formula (BegTrigger, EndTrigger) when it
    /// names one (_XFTRIGGER(Sheet.N!EventXFMod)). Cells the shape does
    /// not store, or stores with no formula, are left alone (object.delete
    /// for the survivors of a deleted shape, object.duplicate for a
    /// copy's ends glued outside it).
    pub(crate) fn free_ends(&self, part: &str, page_addr: &str, frees: &[FreeEnd], targets: &std::collections::BTreeMap<u32, bool>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// connectID parses element c's attribute name as a uint32, reporting
/// false when it is absent or does not parse.
pub(crate) fn connect_id(c: Node, name: &str) -> Option<u32> {
    todo!()
}

/// formulaRefsDeleted reports whether formula f names a deleted shape
/// through a Sheet.N! reference (the PAR(PNT(Sheet.N!...) and
/// _XFTRIGGER(Sheet.N!...) forms).
pub(crate) fn formula_refs_deleted(f: &str, deleted: &std::collections::BTreeMap<u32, bool>) -> bool {
    todo!()
}
