use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl ObjectMoveSpec {
    /// Run applies object.move: it resolves at through aliases, refuses
    /// stencils, converts dx, dy from the plan's units (view points, y
    /// down) to the parent's inches through the frame's inverse, and moves
    /// the shape. A 2-D shape moves by PinX and PinY; a 1-D shape (chunk
    /// CC2) moves its free ends by the delta (a glued end keeps its glue
    /// and position; both ends glued is operation_failed), re-evaluates
    /// its transform cells over the closed evaluator and rewrites
    /// Geometry1 as for a free end. A group moves as one: only its own
    /// cells change, its children's cells are untouched. A cell outside
    /// the decision (c) allow list is refused with operation_failed
    /// naming the cell and its formula, except a 1-D derived cell whose
    /// formula is CC1-evaluable and a group member's cell bound to its
    /// group's size (groupSizeBound), which gets the value with the
    /// formula replaced. A dynamic connector move reports
    /// stale-values "<address> route". Connector ends point-glued to the
    /// moved shape (or, for a group, to a shape inside it) follow it onto
    /// their sites' new positions (followGlue), and the connectors appear
    /// in changed; an end followGlue cannot move is left where it was and
    /// named in the stale detail with its reason, so apply asks Visio to
    /// recalculate. A zero move, and any move whose stored cells already
    /// show the new values, writes nothing.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// moveConnector moves the 1-D shape node: its free ends move by
/// deltaX, deltaY (parent inches) while a glued end keeps its glue
/// and position (both ends glued is operation_failed at at). The
/// transform cells are re-evaluated and Geometry1 rewritten as
/// for a free end; a dynamic move reports route stale.
pub(crate) fn move_connector(ws: &vsdx_edit::Workspace, r: &Rc<vsdx_inherit::Resolver>, d: &vsdx_doc::Document, h: Option<&Rc<vsdx_inherit::Shape>>, node: Node, a: &vsdx_vsd::Address, pg: &AddPage, _arg7: &AddLocated, delta_x: f64, delta_y: f64, shape_addr: &str) -> std::result::Result<(bool, String), gostd::Error> {
    todo!()
}

/// moveAncestorsOK reports whether every group ancestor of node has a
/// readable effective transform, so the frame addLocate gave the
/// shape is the frame of its real parent chain.
pub(crate) fn move_ancestors_ok(r: &vsdx_inherit::Resolver, node: Node) -> bool {
    todo!()
}

/// moveWant is one cell a move would write: its name, its new value in
/// parent inches, and the effective cell it would replace.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MoveWant {
    pub(crate) name: String,
    pub(crate) value: f64,
    pub(crate) cell: vsdx_sheet::SheetCell,
    pub(crate) present: bool,
}

/// moveWants returns the cells a move by deltaX, deltaY (parent
/// inches) would write, in check order: for a 1-D shape the ends then
/// the derived transform cells, for a 2-D shape the pin.
pub(crate) fn move_wants(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, t: &vsdx_place::Transform, delta_x: f64, delta_y: f64, shape_addr: &str) -> std::result::Result<Vec<MoveWant>, gostd::Error> {
    todo!()
}

/// moveNumber returns the effective number of one shape-level cell,
/// the cell itself, and whether it is present and a number.
pub(crate) fn move_number(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, name: &str) -> Option<(f64, vsdx_sheet::SheetCell, bool)> {
    todo!()
}

/// moveWantOf returns the want to write name with value, with the
/// effective cell of name.
pub(crate) fn move_want_of(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, name: &str, value: f64) -> MoveWant {
    todo!()
}

/// moveRefused reports whether writing want's cell is outside the
/// allow list: its effective formula must be on the decision (c) list
/// (formula.Allowed), or, for a derived 1-D transform cell, the
/// formula formula.OneD derives it from. It returns the cell for
/// the formula refusal form.
pub(crate) fn move_refused(want: &MoveWant) -> Option<FormulaCell> {
    todo!()
}

/// moveEditError maps an edit.MoveShape error to the op's error: a
/// not-found or unreadable error stays as it is, anything else is
/// internal.
pub(crate) fn move_edit_error(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}
