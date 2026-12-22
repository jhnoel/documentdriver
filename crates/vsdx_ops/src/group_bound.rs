use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// groupSizeBound reports whether the shape-level cell name of the
/// shape node is stored on the shape itself with Visio's group-size
/// formula naming the shape's own parent group,
/// Sheet.<group>!Width*k or Sheet.<group>!Height*k (groupScaleFormula:
/// what Visio's Group command and group.create write on a member's
/// PinX, PinY, Width, Height and a 1-D member's ends). vsdx evaluates
/// that form (a group resize scales the member through it), so a write
/// that places the member may replace it: the cell gets its new value
/// and the formula goes, as a drag in Visio resets the formulas of
/// those cells (docs/vsdx-design.md, section 19). A cell outside
/// groupScaleCells, a formula naming any other sheet, and a cell the
/// member inherits are not bound.
pub(crate) fn group_size_bound(r: &vsdx_inherit::Resolver, node: impl Into<Option<Node>>, name: &str) -> bool {
    todo!()
}

/// groupFormSheet returns the sheet ID a group-size formula
/// (Sheet.<N>!Width*k or Sheet.<N>!Height*k, groupScaleFormula) names,
/// and whether f is one.
pub(crate) fn group_form_sheet(f: &str) -> Option<u32> {
    todo!()
}

/// placementRefusal is the refusal of a write that places the member
/// node (object.move, a box, a connector's ends) when cell c is not
/// writable: for a group-size formula vsdx does not take over (one the
/// member inherits from its master, or one naming a shape other than
/// the member's own group) it says why, so the message never claims
/// vsdx cannot evaluate that form; anything else is formulaRefusal.
pub(crate) fn placement_refusal(r: &vsdx_inherit::Resolver, node: impl Into<Option<Node>>, address: &str, field: &str, c: &FormulaCell) -> std::result::Result<(), gostd::Error> {
    todo!()
}
