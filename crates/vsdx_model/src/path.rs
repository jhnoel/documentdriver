use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pathOf sets o's geom form (docs/contract.md §8): for a master-less
/// 2-D shape whose own Geometry is a polyline or curve in the form vsdx
/// writes (path.Parse), the form's name, whether it is closed and its
/// points in the view, or for several paths (one Geometry section each)
/// each path's points and closedness in Paths (each relative point scaled
/// by Width and Height and placed through the shape's transform, as a
/// connection site is). Rect and ellipse are not shown (read never
/// showed them, and a master instance's geometry is not derived); a
/// master instance, a shape whose transform
/// cannot be read and any other geometry show no geom.
pub(crate) fn path_of(o: Option<&Object>, r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, f: vsdx_place::Frame, page_h: f64) {
    todo!()
}
