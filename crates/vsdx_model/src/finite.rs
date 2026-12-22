use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// finite reports whether every v is neither NaN nor infinite: x-x
/// is 0 for every finite x and NaN for NaN and both infinities.
pub(crate) fn finite(v: &[f64]) -> bool {
    todo!()
}

/// finitePts reports whether every point of pts is finite.
pub(crate) fn finite_pts(pts: &[geom::Pt]) -> bool {
    todo!()
}

/// unreadableProp returns the first property of obj whose derived
/// value is not a finite number (a stored length that is finite in
/// inches can overflow in points: PinX 1E+307), "" when every value
/// read shows is finite. Such an object cannot be shown (JSON has no
/// infinity), so the builder leaves it out with a note (contract §10).
pub(crate) fn unreadable_prop(obj: &Object) -> String {
    todo!()
}

/// dropUnreadable removes from p every object with a value that is not
/// finite (unreadableProp), with a note at its address, and the
/// connections of each removed connector. Its children stay: each is
/// judged on its own values.
pub(crate) fn drop_unreadable(p: &Page) {
    todo!()
}

/// finiteSize reports whether a page size in inches is finite in points.
pub(crate) fn finite_size(w: f64, h: f64) -> bool {
    todo!()
}
