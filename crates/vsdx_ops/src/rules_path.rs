use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pathAddRules are the rules checkPathAdd adds to object.add's, in
/// the order it returns them (help object.add prints them as rules:).
pub(crate) static PATH_ADD_RULES: &'static [&'static str] = &[
    "points and closed go with geom polyline or curve",
    "polyline and curve take points, not box or pin",
    "polyline and curve need points",
    "points must be [x, y] pairs of finite numbers",
    "an open path needs at least 2 points, a closed one 3 (a last point repeating the first is dropped)",
    "points must span a positive width and height (draw a straight line with kind connector)",
    "an open path takes no fill but none: fill needs closed",
    "paths takes the place of points and closed",
    "a shape of several paths takes no line begin or end",
];

/// checkPathAdd reports the first path rule object.add breaks
/// (pathAddRules): points and closed belong to a polyline or curve,
/// which takes them instead of box or pin, needs enough finite [x, y]
/// points spanning a positive width and height, and fills only when
/// closed. It returns the message, the field (points[i] for a bad
/// point) and true, or false.
pub(crate) fn check_path_add(s: &ObjectAddSpec) -> Option<(String, String)> {
    todo!()
}

/// checkOnePath reports the first rule one path's points break, at
/// field (points, or paths[i].points): each a finite [x, y] pair, and
/// enough of them for closed.
pub(crate) fn check_one_path(raw: &[Vec<f64>], closed: bool, field: &str) -> Option<(String, String)> {
    todo!()
}

/// checkSpan reports the span rule broken by points pts (all of a
/// shape's paths together): a positive, finite width and height.
pub(crate) fn check_span(pts: &[geom::Pt]) -> Option<String> {
    todo!()
}

/// checkPaths reports the first rule a shape of several paths breaks:
/// no points or closed beside paths, each path's points as points'
/// rules, a positive span over every path, a fill only when some path
/// is closed, and no line begin or end.
pub(crate) fn check_paths(s: &ObjectAddSpec) -> Option<(String, String)> {
    todo!()
}

/// planPoints converts a plan's [x, y] pairs to points, in the plan's
/// units; the pairs must already be checked.
pub(crate) fn plan_points(raw: &[Vec<f64>]) -> Vec<geom::Pt> {
    todo!()
}
