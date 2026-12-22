use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl GroupUngroupSpec {
    /// Run implements group.ungroup: it moves the children of the group at
    /// At into the group's container where the group stood, in paint
    /// order, and removes the group. Each child keeps its place on the
    /// page: a 2-D child's PinX, PinY, Width, Height, Angle, FlipX and
    /// FlipY are rewritten from the box read shows (place.Box in the
    /// group, place.Unplace in the container), a 1-D child's BeginX,
    /// BeginY, EndX and EndY from its end points; a formula on the group
    /// (Sheet.<group>!...) is dropped, a constant one replaced, and any
    /// other kept (an inherited one as F="Inh"). A shape that is not a
    /// group, a master instance, a group with text or shape data (which
    /// would be deleted) and a group a Connect row names are refused with
    /// operation_failed at at. Changed: the children; deleted: the group.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// groupOriginOf returns the exact corner of the group st whose
/// transform is t (groupOrigin over its stored PinX, PinY, LocPinX and
/// LocPinY), and false when it is turned, flipped or a value is not
/// stored as a plain decimal.
pub(crate) fn group_origin_of(st: &StyleShape, t: &vsdx_place::Transform) -> Option<[String; 2]> {
    todo!()
}

/// ungroupCells returns the place cells of the child cst (located at
/// loc inside a group of stored ID gid) for the same place in the
/// group's container frame outer, as Run describes. With corner, the
/// exact corner of an unturned, unflipped group (groupOriginOf), the
/// child moves by it alone: its position cells are its stored values
/// plus the corner in exact decimals and its size, angle and flips keep
/// their stored values (ungroupExact), so a group.create then
/// group.ungroup restores them byte for byte.
pub(crate) fn ungroup_cells(cst: &StyleShape, loc: &AddLocated, outer: vsdx_place::Frame, page_h: f64, gid: u32, corner: Option<&[String; 2]>) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    todo!()
}

/// ungroupExact returns the place cells of the child cst of an
/// unturned, unflipped group of stored ID gid whose local space has its
/// corner at corner (stored decimals) in the container: BeginX, EndX
/// and PinX (BeginY, EndY, PinY) are the stored values plus corner[0]
/// (corner[1]) in exact decimals; Width, Height and Angle keep their
/// stored values (the group neither scales nor turns them); formulas
/// as ungroupCells handles them. ok is false when a cell it needs is
/// not a plain decimal, and the caller computes in floats.
pub(crate) fn ungroup_exact(cst: &StyleShape, gid: u32, corner: &[String; 2]) -> Option<Vec<vsdx_edit::EditCell>> {
    todo!()
}

/// ungroupCell is the cell name of the child cst with stored value v
/// after ungrouping from the group of stored ID gid: a formula on the
/// group (Sheet.<gid>!...) or a constant one is dropped, any other kept
/// (an inherited one as F="Inh"), and the stored unit kept.
pub(crate) fn ungroup_cell(cst: &StyleShape, name: &str, v: &str, gid: u32) -> vsdx_edit::EditCell {
    todo!()
}
