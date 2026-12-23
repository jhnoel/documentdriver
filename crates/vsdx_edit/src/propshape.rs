use crate::*;
use gostd::strconv::parse_uint;
use ooxml_tree::Node;
use std::rc::Rc;
use vsdx_vsd as vsd;

/// propShape returns the resolver shape of shapeNode as read resolves
/// it: its own sheet and MasterShape, and the Master of the nearest
/// shape at or above it that stores one, so a sub-shape of a group
/// master instance (MasterShape, no Master of its own) inherits from
/// its master shape as read shows it (hunt finding 6).
pub(crate) fn prop_shape(shape_node: impl Into<Option<Node>>) -> Rc<vsdx_inherit::Shape> {
    let shape_node = shape_node.into();
    let is = vsdx_inherit::Shape::default();
    *is.sheet.borrow_mut() = Some(vsdx_sheet::index(shape_node).0);
    if let Some(n) = shape_node {
        set_master_ids(&is, n);
    }
    Rc::new(is)
}

/// set_master_ids sets the MasterShape of is from shape_node, and its
/// Master from the nearest shape at or above shape_node that stores one.
pub(crate) fn set_master_ids(is: &vsdx_inherit::Shape, shape_node: Node) {
    let id = |n: Node, name: &str| {
        n.attr(name)
            .and_then(|v| parse_uint(&v, 10, 32).ok())
            .map(|u| u as u32)
    };
    if let Some(u) = id(shape_node, "MasterShape") {
        is.master_shape.set(u);
        is.has_m_shape.set(true);
    }
    let mut at = Some(shape_node);
    while let Some(n) = at {
        if is_elem(n, vsd::ELEM_SHAPE) && n.attr_raw("Master").is_some() {
            if let Some(u) = id(n, "Master") {
                is.master.set(u);
                is.has_master.set(true);
            }
            return;
        }
        at = n.parent();
    }
}
