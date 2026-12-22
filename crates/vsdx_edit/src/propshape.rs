use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// propShape returns the resolver shape of shapeNode as read resolves
/// it: its own sheet and MasterShape, and the Master of the nearest
/// shape at or above it that stores one, so a sub-shape of a group
/// master instance (MasterShape, no Master of its own) inherits from
/// its master shape as read shows it (hunt finding 6).
pub(crate) fn prop_shape(shape_node: impl Into<Option<Node>>) -> Rc<vsdx_inherit::Shape> {
    todo!()
}
