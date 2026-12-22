use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// cellBegTrigger and cellEndTrigger name the begin and end
/// trigger cells of a dynamic connector.
pub(crate) const CELL_BEG_TRIGGER: &str = "BegTrigger";

pub(crate) const CELL_END_TRIGGER: &str = "EndTrigger";

/// walkBeginFormula and walkEndFormula are the _WALKGLUE whole-shape
/// glue formulas of the begin and end of a dynamic connector, in
/// the corpus spellings.
pub(crate) const WALK_BEGIN_FORMULA: &str = "_WALKGLUE(BegTrigger,EndTrigger,WalkPreference)";

pub(crate) const WALK_END_FORMULA: &str = "_WALKGLUE(EndTrigger,BegTrigger,WalkPreference)";

/// walkFormula returns the whole-shape glue formula of one end:
/// the begin spells BegTrigger first, the end EndTrigger first.
pub(crate) fn walk_formula(begin: bool) -> String {
    todo!()
}

/// triggerFormula returns the point/whole glue trigger formula of
/// one end: _XFTRIGGER(Sheet.Target!EventXFMod).
pub(crate) fn trigger_formula(target: u32) -> String {
    todo!()
}

/// wholeGlueRefusal refuses whole-shape glue on a connector whose
/// master lacks Visio's dynamic glue cells. The message and hint
/// are CC2's; the hint names the two ways out.
pub(crate) fn whole_glue_refusal(shape_addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isLineTransform reports whether a connector's transform is the
/// line family: its Width formula uses SQRT or its Angle ATAN2.
/// The other family is the dynamic one (Angle constant).
pub(crate) fn is_line_transform(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>) -> bool {
    todo!()
}

/// formulaHasFunc reports whether f calls the function name (a
/// Func token of that name in formula.Lex).
pub(crate) fn formula_has_func(f: &str, name: &str) -> bool {
    todo!()
}

/// isDynamicConnector reports whether a connector is dynamic: an
/// end's formula is _WALKGLUE, the master uses one, or the shape
/// stores ShapeRouteStyle. A dynamic free-end write sets
/// RecalcDocument and reports stale-values "<address> route".
pub(crate) fn is_dynamic_connector(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>) -> bool {
    todo!()
}

/// isDynamicWidthFormula reports whether a Width formula is the
/// dynamic GUARD(EndX-BeginX) (spaces and case ignored).
pub(crate) fn is_dynamic_width_formula(f: &str) -> bool {
    todo!()
}

/// hasDynamicMaster reports whether the connector's master is a
/// dynamic connector master: it stores BegTrigger/EndTrigger with
/// _XFTRIGGER(EventXFMod), or its Width is GUARD(EndX-BeginX). It
/// is false for a master-less connector and for a 2-D master.
pub(crate) fn has_dynamic_master(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>) -> bool {
    todo!()
}

/// evalTransform re-evaluates every transform cell whose effective
/// formula is CC1-evaluable and returns the new transform for new
/// ends. A constant, Inh, or absent cell keeps its current value.
/// A cell outside those forms is operation_failed at field, in the
/// formula refusal form. It allocates in proportion to the
/// formula texts only.
pub(crate) fn eval_transform(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, shape_addr: &str, field: &str, begin_x: f64, begin_y: f64, end_x: f64, end_y: f64) -> std::result::Result<EndOfConnector, gostd::Error> {
    todo!()
}

/// endOfConnector is one evaluated transform: the new PinX/PinY,
/// Width, Height, LocPinX/Y and Angle for new ends.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct EndOfConnector {
    pub(crate) pin_x: f64,
    pub(crate) pin_y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) loc_pin_x: f64,
    pub(crate) loc_pin_y: f64,
    pub(crate) angle: f64,
    pub(crate) present: bool,
}

/// checkConnectorEditable refuses a connector whose transform or
/// end cells are outside CC1's editability test: every transform
/// cell is a constant, Inh, or evaluable, and every end cell is a
/// constant or a glue form. An Inh transform cell passes. The
/// refusal is at field, in the formula refusal form.
pub(crate) fn check_connector_editable(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, shape_addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// currentGlue returns the glue of one end from the page's Connect rows:
/// the target sheet, the point (0 for whole-shape glue), whole, and
/// present (a Connect row of that end exists). A Connect to any
/// other cell is present but neither point nor whole.
pub(crate) fn current_glue(root: Node, id: u32, begin: bool) -> (u32, i64, bool, bool) {
    todo!()
}

/// isGluedEnd reports whether one end of the connector at node is
/// glued: a Connect row of that end, or a glue formula on the
/// end's cells. It walks the page Connects once for both ends.
pub(crate) fn is_glued_ends(root: Node, id: u32, r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>) -> (bool, bool) {
    todo!()
}

/// isGlueFormulaF reports whether f is a glue formula: PAR(PNT)
/// or _WALKGLUE, per formula.GlueForm.
pub(crate) fn is_glue_formula_f(f: &str) -> bool {
    todo!()
}

/// wholeEdgeView returns the cached whole-glue end as a view
/// point: the midpoint of the edge of the target at loc whose
/// outward normal is closest to the direction of other (all in
/// view points, y down). The target's local edge midpoints are
/// its (0, H/2), (W, H/2), (W/2, 0) and (W/2, H); the centre is
/// (LocPinX, LocPinY).
pub(crate) fn whole_edge_view(loc: &AddLocated, other: geom::Pt, height: f64) -> geom::Pt {
    todo!()
}

/// findShapeCell returns the direct Cell child of node with N
/// name, or nil.
pub(crate) fn find_shape_cell(node: Node, name: &str) -> Option<Node> {
    todo!()
}

/// connectIDOf parses a Connect row's id attribute as a uint32.
pub(crate) fn connect_id_of(c: Node, name: &str) -> Option<u32> {
    todo!()
}

/// connectorPagePart returns the part of the page a names, using the
/// document of ws, for core writes on its shapes.
pub(crate) fn connector_page_part(_arg0: &vsdx_edit::Workspace, d: &vsdx_doc::Document, a: &vsdx_vsd::Address) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// writeTriggerGlue writes the trigger cell of one glued end:
/// V 2 and _XFTRIGGER(Sheet.Target!EventXFMod), through SetCells
/// (which creates the cell when the shape stores none), when the
/// effective trigger differs. It reports whether it changed
/// anything.
pub(crate) fn write_trigger_glue(ws: &vsdx_edit::Workspace, r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, shape_addr: &str, trigger: &str, target: u32) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// freeTrigger frees the trigger cell of one end freed by "none":
/// when the connector is from a master with Visio's dynamic glue
/// cells the local cell is removed (the shape inherits the
/// master's _XFTRIGGER(EventXFMod)), else the local cell keeps
/// its V with its F removed. It reports whether it changed
/// anything. part is the shape's page part, for the core deletion.
pub(crate) fn free_trigger(ws: &vsdx_edit::Workspace, part: &str, r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, shape_addr: &str, trigger: &str, node: Node) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// writeGeometry1 rewrites the stored Geometry1 (MoveTo IX 1,
/// LineTo IX 2) of node as the straight two-point line for one
/// evaluated transform: in the line family both points are at
/// Height/2, in the dynamic family at LocPinY+(BeginY-PinY) and
/// LocPinY+(EndY-PinY) (MoveTo(0, yb), LineTo(Width, ye)). Each
/// of the four cells is written only when the shape stores it
/// and its V differs. It reports whether it changed anything.
pub(crate) fn write_geometry1(ws: &vsdx_edit::Workspace, part: &str, shape_addr: &str, node: Node, line: bool, tr: EndOfConnector, begin_y: f64, end_y: f64) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// geometry1Y returns the local Y of the MoveTo and LineTo of the
/// straight Geometry1 writeGeometry1 writes for one evaluated
/// transform: Height/2 for both in the line family, and
/// LocPinY+(BeginY-PinY), LocPinY+(EndY-PinY) in the dynamic family.
pub(crate) fn geometry1_y(line: bool, tr: EndOfConnector, begin_y: f64, end_y: f64) -> (f64, f64) {
    todo!()
}
