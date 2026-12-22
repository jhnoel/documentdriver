use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// groupScaleCells are the cells of a group's child that Visio's Group
/// command binds to the group's size.
pub(crate) static GROUP_SCALE_CELLS: &'static [&'static str] = &["PinX", "PinY", "Width", "Height", "BeginX", "BeginY", "EndX", "EndY"];

/// scaleGroupChildren evaluates, after s.Box resized the group at
/// s.At, the children cells whose own formula is Visio's
/// Sheet.<group>!Width*k or Sheet.<group>!Height*k (groupScaleFormula):
/// each gets the group's new Width or Height times k, and the child's
/// dependents are recomputed (RecomputeShapeFixed); a child that is itself a
/// group scales its children in turn. A cell with any other formula
/// keeps its value, as the contract's group rule says. written names
/// the group cells the resize wrote: an axis whose Width or Height it
/// left unwritten (ruling D12) writes no child cell of that axis, and a
/// child cell is written only when its new value differs from the
/// stored one in read's form (ruling C-batch3-5). The cells of a
/// changed axis are all written or the op is refused: a child whose
/// dependents cannot be recomputed is refused as D12 refuses a
/// formula-bound cell (formulaRefusal at the box field). It returns
/// the children it changed.
pub(crate) fn scale_group_children(ws: &Rc<vsdx_edit::Workspace>, s: &ObjectSetSpec, aliases: &std::collections::BTreeMap<String, String>, written: &[String]) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// scaleAxes says which of a group's size components a resize wrote.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ScaleAxes {
    pub(crate) width: bool,
    pub(crate) height: bool,
}

impl ScaleAxes {
    /// has reports whether side ("Width" or "Height", groupScaleFormula's)
    /// is a written component.
    pub(crate) fn has(self, side: &str) -> bool {
        todo!()
    }
}

/// shownInches reports whether inch values a and the stored value v
/// read the same in read's form (geom.FormatNum of points).
pub(crate) fn shown_inches(a: f64, v: &str) -> bool {
    todo!()
}

/// scaleGroup scales the children of the group at addr on the axes
/// written (scaleGroupChildren), depth levels below the resized group;
/// field is the plan field a refusal is reported at.
pub(crate) fn scale_group(ws: &Rc<vsdx_edit::Workspace>, addr: &str, axes: ScaleAxes, field: &str, depth: i64) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// staleFormulas returns the cells of RecomputeShape's stale list for
/// the child at addr (entries "<addr> <cell>") with their effective
/// formulas as st's resolver gives them ("" when none is found).
pub(crate) fn stale_formulas(st: &StyleShape, cshape: Option<&vsdx_inherit::Shape>, addr: &str, stale: &[String]) -> Vec<FormulaCell> {
    todo!()
}
