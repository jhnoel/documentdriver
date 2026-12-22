use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// applyRecalcPolicy is the recalculation policy (docs/design.md, xlsx:
    /// Recalculation policy; owner decision 7 and the formula values policy),
    /// run by Finish after every sheet is flushed (designer-owned):
    ///
    ///   - when the plan changed a value, a formula or a sheet's structure
    ///     (RecalcRequested), calcPr@fullCalcOnLoad="1" is set on the
    ///     workbook: an existing calcPr gains or keeps the attribute (every
    ///     other attribute kept); a missing one is made with Ensure in
    ///     x:CT_Workbook's order. Nothing is written when the input already
    ///     has fullCalcOnLoad="1" (or "true").
    ///   - when a formula cell was added, removed or moved (MarkFormulas),
    ///     the calculation chain is removed: the workbook relationship of type
    ///     ctypes.RelCalcChain, its target part (DeletePart) and the part's
    ///     content-type override. A workbook without one is left alone.
    ///   - nothing else: no <v> is removed or computed, and a plan that marks
    ///     nothing changes nothing here.
    pub(crate) fn apply_recalc_policy(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
