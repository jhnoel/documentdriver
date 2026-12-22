use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// structureType returns the effective User.msvStructureType value of
/// shape when it is a structure type (Container, List or Callout), and
/// "" otherwise: Heading and 0 are not structured.
pub(crate) fn structure_type(r: &vsdx_inherit::Resolver, shape: Option<&vsdx_inherit::Shape>) -> String {
    todo!()
}

/// isMember reports whether shape is in a container or list: its
/// effective Relationships cell's formula has DEPENDSON(.
pub(crate) fn is_member(r: &vsdx_inherit::Resolver, shape: Option<&vsdx_inherit::Shape>) -> bool {
    todo!()
}

/// shapeRefusal reports the refusal of a write to the shape at addr
/// through shape: a structure shape is refused at field with the
/// container message, and, when member is set, a member of a container
/// or list with the member message. It returns nil when neither
/// applies.
pub(crate) fn shape_refusal(r: &vsdx_inherit::Resolver, shape: Option<&vsdx_inherit::Shape>, addr: &str, field: &str, member: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// nodeRefusal reports the refusal of a write to the shape node at
/// addr: shapeRefusal of the node's resolver shape.
pub(crate) fn node_refusal(r: &vsdx_inherit::Resolver, node: impl Into<Option<Node>>, addr: &str, field: &str, member: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isContainerShape reports whether node is a container, list or
/// callout, for the page-wide text.replace, which skips such shapes
/// instead of refusing.
pub(crate) fn is_container_shape(r: &vsdx_inherit::Resolver, node: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// pageScaled reports whether the page container/dup of d is scaled
/// (its PageScale and DrawingScale differ through r), and its scale
/// text: a scaled page's geometry v1 does not edit. A page with no
/// entry or unreadable scale cells is not scaled, so the op's own
/// error for the page stands.
pub(crate) fn page_scaled(r: &vsdx_inherit::Resolver, d: Option<&vsdx_doc::Document>, container: u32, dup: i64) -> Option<String> {
    todo!()
}

/// scaleUnits maps a stored scale unit to Visio's abbreviation.
pub(crate) static SCALE_UNITS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("CM", "cm"),
    ("FT", "ft"),
    ("FT_I", "ft"),
    ("IN", "in"),
    ("IN_F", "in"),
    ("M", "m"),
    ("MM", "mm"),
]));

/// refusalScaleText returns the "<PageScale> = <DrawingScale>" text of two
/// scale cells, each its number (geom.FormatNum) and unit as stored.
/// It mirrors the page note of model.pageFacts; it is local because
/// ops cannot import model (model's tests import ops).
pub(crate) fn refusal_scale_text(page_scale: &vsdx_sheet::SheetCell, drawing_scale: &vsdx_sheet::SheetCell) -> String {
    todo!()
}

/// refusalScalePair returns one scale cell as "<number> <unit>", or
/// "" when the cell is not a number.
pub(crate) fn refusal_scale_pair(cell: &vsdx_sheet::SheetCell) -> String {
    todo!()
}

/// refusalScaleUnit returns Visio's abbreviation for a stored unit.
pub(crate) fn refusal_scale_unit(u: &str) -> String {
    todo!()
}

/// scaledRefusal reports the refusal of a geometry write at field on
/// the scaled page pageAddr: operation_failed at field naming the
/// page and its scale. It returns nil on an unscaled page.
pub(crate) fn scaled_refusal(r: &vsdx_inherit::Resolver, d: Option<&vsdx_doc::Document>, container: u32, dup: i64, page_addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// targetRefusal reports the refusal of a write to the shape at addr
/// for the ops that reach the shape through the edit layer (delete,
/// reorder, props), which load the shape's page themselves: it loads
/// the shape's node from the working tree and reports shapeRefusal of
/// it. A missing shape or page, or an unreadable page part, gives
/// nil, so the op's own error for the target stands.
pub(crate) fn target_refusal(ws: &vsdx_edit::Workspace, addr: &str, field: &str, member: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// targetNode returns the document and the node of the shape at addr
/// in its page's working tree, and the parsed address. It reports
/// false when addr is not a page shape, the page or shape is missing,
/// or the page part is unreadable, so the caller's own error for the
/// target stands.
pub(crate) fn target_node(ws: &vsdx_edit::Workspace, addr: &str) -> Option<(Rc<vsdx_doc::Document>, Node, vsdx_vsd::Address)> {
    todo!()
}

/// inheritedSubShapeRefusal reports the refusal of deleting the shape
/// at addr when it is a master-inherited sub-shape: the shape stores
/// MasterShape and sits inside a master instance (an enclosing shape
/// that stores Master). Deleting the instance deletes its sub-shapes
/// with it; deleting one sub-shape alone would strand the instance.
/// It returns nil for every other shape, including the instance
/// itself and a plain group child with no MasterShape.
pub(crate) fn inherited_sub_shape_refusal(ws: &vsdx_edit::Workspace, addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// inheritedSubShapeRefusalFor is inheritedSubShapeRefusal for an op
/// whose hint names verb ("delete", "duplicate"): the refusal tells
/// the agent to <verb> the instance instead.
pub(crate) fn inherited_sub_shape_refusal_for(ws: &vsdx_edit::Workspace, addr: &str, field: &str, verb: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
