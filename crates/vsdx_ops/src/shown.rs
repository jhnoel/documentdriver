use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// shownLength reports whether v, a plan length in the plan's units
/// (scale points each: 1 for pt, vsd.PointsPerInch for in), is cur, a
/// view length in points, as read shows it in those units
/// (vsd.SameShown over vsd.ShowPoints): the identity check of every
/// length an operation compares before it writes, so read's value
/// sent back writes nothing and any other value is written.
pub(crate) fn shown_length(v: f64, scale: f64, cur: f64) -> bool {
    todo!()
}
