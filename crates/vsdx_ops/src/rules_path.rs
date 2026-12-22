use crate::*;

/// pathAddRules are the rules checkPathAdd adds to object.add's, in
/// the order it returns them (help object.add prints them as rules:).
pub(crate) static PATH_ADD_RULES: &[&str] = &[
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
    if !is_path_geom(&s.geom) {
        if s.points.is_some() || s.closed {
            return broken(PATH_ADD_RULES[0], "points");
        }
        if !s.paths.is_empty() {
            return broken(PATH_ADD_RULES[0], "paths");
        }
        return None;
    }
    if s.box_.is_some() {
        return broken(PATH_ADD_RULES[1], "box");
    }
    if s.pin.is_some() {
        return broken(PATH_ADD_RULES[1], "pin");
    }
    if !s.paths.is_empty() {
        return check_paths(s);
    }
    let Some(points) = &s.points else {
        return broken(PATH_ADD_RULES[2], "points");
    };
    if let Some(bad) = check_one_path(points, s.closed, "points") {
        return Some(bad);
    }
    let pts = vsdx_path::normalize(&plan_points(points), s.closed);
    if let Some(msg) = check_span(&pts) {
        return broken(msg, "points");
    }
    if !s.closed && s.fill.as_ref().is_some_and(|f| !f.none) {
        return broken(PATH_ADD_RULES[6], "fill");
    }
    None
}

/// checkOnePath reports the first rule one path's points break, at
/// field (points, or paths[i].points): each a finite [x, y] pair, and
/// enough of them for closed.
pub(crate) fn check_one_path(
    raw: &[Vec<f64>],
    closed: bool,
    field: &str,
) -> Option<(String, String)> {
    if let Some(i) = raw.iter().position(|p| p.len() != 2 || !add_finite(p)) {
        return broken(PATH_ADD_RULES[3], &format!("{field}[{i}]"));
    }
    if (vsdx_path::normalize(&plan_points(raw), closed).len() as i64)
        < vsdx_path::min_points(closed)
    {
        return broken(PATH_ADD_RULES[4], field);
    }
    None
}

/// checkSpan reports the span rule broken by points pts (all of a
/// shape's paths together): a positive, finite width and height.
pub(crate) fn check_span(pts: &[geom::Pt]) -> Option<&'static str> {
    let (lo, hi) = vsdx_path::bounds(pts);
    let ok = |d: f64| d > 0.0 && !d.is_infinite();
    (!ok(hi.x - lo.x) || !ok(hi.y - lo.y)).then_some(PATH_ADD_RULES[5])
}

/// checkPaths reports the first rule a shape of several paths breaks:
/// no points or closed beside paths, each path's points as points'
/// rules, a positive span over every path, a fill only when some path
/// is closed, and no line begin or end.
pub(crate) fn check_paths(s: &ObjectAddSpec) -> Option<(String, String)> {
    if s.points.is_some() || s.closed {
        return broken(PATH_ADD_RULES[7], "paths");
    }
    let mut all = Vec::new();
    let mut any_closed = false;
    for (i, p) in s.paths.iter().enumerate() {
        if let Some(bad) = check_one_path(&p.points, p.closed, &format!("paths[{i}].points")) {
            return Some(bad);
        }
        all.extend(vsdx_path::normalize(&plan_points(&p.points), p.closed));
        any_closed = any_closed || p.closed;
    }
    if let Some(msg) = check_span(&all) {
        return broken(msg, "paths");
    }
    if !any_closed && s.fill.as_ref().is_some_and(|f| !f.none) {
        return broken(PATH_ADD_RULES[6], "fill");
    }
    if s.paths.len() > 1
        && s.line
            .as_ref()
            .is_some_and(|l| l.begin.is_some() || l.end.is_some())
    {
        return broken(PATH_ADD_RULES[8], "line");
    }
    None
}

/// planPoints converts a plan's [x, y] pairs to points, in the plan's
/// units; the pairs must already be checked.
pub(crate) fn plan_points(raw: &[Vec<f64>]) -> Vec<geom::Pt> {
    raw.iter().map(|p| geom::Pt { x: p[0], y: p[1] }).collect()
}
