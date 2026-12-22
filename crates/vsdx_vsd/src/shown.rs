use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatShown formats v, a length already in the view's units, the
/// way read prints a length in those units: inches (in) at full
/// precision (FormatInches), points to two decimals (geom.FormatNum).
pub fn format_shown(v: f64, in_: bool) -> String {
    todo!()
}

/// ShowPoints formats pts, a length in view points, as read shows it
/// in the selected units: geom.FormatNum points, or (in) the inches
/// pts / PointsPerInch at full precision. It is the one formatter of
/// read's lengths and of the writes' identity check (SameShown).
pub fn show_points(pts: f64, in_: bool) -> String {
    todo!()
}

/// ShowInches formats inches, a stored length in inches (a page's
/// PageWidth or PageHeight), as read shows it in the selected units:
/// the inches at full precision (in), or geom.FormatNum of the points
/// inches * PointsPerInch.
pub fn show_inches(inches: f64, in_: bool) -> String {
    todo!()
}

/// SameShown reports whether v, a plan length in the plan's units
/// (inches when in, else points), is the value read shows as shown
/// (ShowPoints or ShowInches in the same units): the contract's
/// identity rule, compared in read's form, so read's own value sent
/// back writes nothing and any other value is written.
pub fn same_shown(v: f64, in_: bool, shown: &str) -> bool {
    todo!()
}
