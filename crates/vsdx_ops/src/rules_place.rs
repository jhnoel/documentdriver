use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// maxPlace is the largest magnitude a placement may have: a plan
/// number (box, pin, from, to, dx, dy in the plan's units) or a cell a
/// move writes (inches). Visio's own limit is not known; this bound is
/// what read can show: a length at it stays finite in points
/// (1e300 in is 7.2e301 pt) and in the sums and products that place a
/// shape, while a stored PinX of 1E+307 in overflows to +Inf pt (hunt
/// finding 5). Far beyond any real drawing.
pub(crate) const MAX_PLACE: f64 = 1e+300;

// PORT: Go func init here.

/// placeable reports whether v is a number within maxPlace.
pub(crate) fn placeable(v: &[f64]) -> bool {
    todo!()
}

/// checkPlaceRange is the extra rule that every placement number of
/// object.add (box, pin, from, to), object.set (box, from, to),
/// object.move and object.duplicate (dx, dy) is within maxPlace.
pub(crate) fn check_place_range(s: &dyn Spec) -> Option<(String, String)> {
    todo!()
}

/// moveField is the plan field a moved cell answers to: dy for a y
/// cell (PinY, BeginY, EndY), dx for every other.
pub(crate) fn move_field(cell: &str) -> String {
    todo!()
}

/// placeRefusal is the refusal of a write that would place shapeAddr
/// beyond maxPlace: invalid_operation at field.
pub(crate) fn place_refusal(shape_addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
