use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pathBoxSpec returns a copy of a polyline or curve object.add s whose
/// box is the bounds of its points, or of every path's (in the plan's
/// units), for placing the shape as a box is placed, and the paths it
/// stores (path.Normalize: a closed path's repeated last point dropped),
/// one for points and closed. The rules have
/// checked the points.
pub(crate) fn path_box_spec(s: &ObjectAddSpec) -> (ObjectAddSpec, Vec<vsdx_path::Subpath>) {
    todo!()
}

/// relPoints maps view points pts (in the plan's units, scaled to
/// points by scale) into the local space of a shape with transform tr
/// placed in frame on a page height inches high, as fractions of its
/// Width and Height (y up): the inverse of the map read uses to show
/// them (place.Site). A transform that cannot be inverted is
/// operation_failed at points.
pub(crate) fn rel_points(pts: &[geom::Pt], scale: f64, tr: &vsdx_place::Transform, frame: vsdx_place::Frame, height: f64) -> std::result::Result<Vec<geom::Pt>, gostd::Error> {
    todo!()
}
