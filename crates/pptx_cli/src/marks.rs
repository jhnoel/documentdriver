use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// slideMarks reads slide part of the deck into the model and converts it.
pub(crate) fn slide_marks(deck: &str, part: &str, ids: &[String]) -> std::result::Result<Vec<render::Mark>, gostd::Error> {
    todo!()
}

/// marksFromModel converts the read model to render marks: slide-space boxes
/// and rotation for every object (group children included), the derived
/// connection sites (the slice index is the site index pptx read reports),
/// and, for connectors, the path from the derived end points with a glue end
/// wherever stCxn or endCxn is present. A connector is marked by its path
/// rather than its box: the box of a straight or elbow connector is mostly
/// empty space and says nothing about where the ends are. Objects without a
/// derived box have no outline but keep their sites. ids filters as
/// pptx read --ids does.
pub(crate) fn marks_from_model(s: &pptx_model::Slide, ids: &[String]) -> Vec<render::Mark> {
    todo!()
}

/// connPath returns a connector's path as point coordinates, sampling curves.
pub(crate) fn conn_path(c: &pptx_model::Conn) -> Vec<[f64; 2]> {
    todo!()
}

/// pt converts an EMU length to points.
pub(crate) fn pt(emu: f64) -> f64 {
    todo!()
}

/// ptPair returns a point's coordinates converted from EMU to points.
pub(crate) fn pt_pair(p: geom::Pt) -> [f64; 2] {
    todo!()
}
