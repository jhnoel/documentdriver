//! Glue to a side of a shape: "s12:top" (docs/contract.md §3, vsdx, Glue).
use crate::run_object_add::{AddConnPt, AddGlue, AddLocated, Located};
use crate::set_glue::validate_glue_target;
use gostd::Result;

/// pointListMax is how many connection points an error lists.
const POINT_LIST_MAX: usize = 24;

/// glueBox returns the view box of the glue target loc, None for a 1-D
/// shape and one whose box cannot be derived: its points are on no side.
fn glue_box(loc: &AddLocated, height: f64) -> Option<geom::GeomBox> {
    if !loc.ok || loc.one_d {
        return None;
    }
    vsdx_place::box_(loc.f, &loc.t, height).ok()
}

/// The side of box b the point pt of loc is on, and how far it is from the
/// middle of that side.
fn side_of(
    b: Option<&geom::GeomBox>,
    loc: &AddLocated,
    pt: &AddConnPt,
    height: f64,
) -> Option<(&'static str, f64)> {
    vsdx_place::side(b?, vsdx_place::site(loc.f, &loc.t, pt.x, pt.y, height))
}

impl AddGlue {
    /// resolvePoint sets the point of a glue that names a side ("s12:top")
    /// to the target's connection point nearest the middle of that side of
    /// its box (vsdx_place::side), the lower number of two as near. It
    /// leaves a glue that gives the number. A target without a point on the
    /// side is not_found at field, and point 0 invalid_operation, with the
    /// points the target has.
    pub(crate) fn resolve_point(
        &mut self,
        located: &Located,
        field: &str,
        height: f64,
    ) -> Result<()> {
        if !self.has_point || self.point > 0 {
            return Ok(());
        }
        validate_glue_target(self, located, field)?;
        let loc = &located[&self.target];
        if self.side.is_empty() {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                field,
                "{} has no connection point 0, they count from 1: {}",
                self.target,
                point_list(loc, height)
            )
            .with_hint(no_points_hint(loc, &self.target, field))
            .into());
        }
        let shown = glue_box(loc, height);
        let mut best = f64::INFINITY;
        for pt in &loc.pts {
            if let Some((side, off)) = side_of(shown.as_ref(), loc, pt, height)
                && side == self.side
                && (off < best - vsdx_place::GLUE_TOLERANCE || self.point == 0)
            {
                (best, self.point) = (off, pt.ix.wrapping_add(1));
            }
        }
        if self.point == 0 {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                field,
                "{} has no connection point on its {}: {}",
                self.target,
                self.side,
                point_list(loc, height)
            )
            .with_hint(no_points_hint(loc, &self.target, field))
            .into());
        }
        Ok(())
    }
}

/// pointHint says how to end a connector at loc, the shape target, raw in
/// the plan's field, without whole-shape glue: at a side that has a
/// connection point (the right one first), else at a point by its number,
/// else, without points, at a position.
pub(crate) fn point_hint(
    loc: &AddLocated,
    target: &str,
    field: &str,
    raw: &str,
    height: f64,
) -> String {
    let q = gostd::fmt::q;
    let Some(first) = loc.pts.first() else {
        let end = field.strip_suffix("_glue").unwrap_or(field);
        return format!(
            "{target} has no connection points: give the position of the end in {} instead of {}",
            q(end),
            q(field)
        );
    };
    let shown = glue_box(loc, height);
    let sides = || {
        loc.pts
            .iter()
            .filter_map(|pt| side_of(shown.as_ref(), loc, pt, height))
            .map(|(side, _)| side)
    };
    match sides().find(|&side| side == "right").or(sides().next()) {
        Some(side) => format!(
            "glue to a connection point or side, as {}",
            q(&format!("{raw}:{side}"))
        ),
        None => format!(
            "glue to a connection point, as {}",
            q(&format!("{raw}:{}", first.ix.wrapping_add(1)))
        ),
    }
}

/// no_points_hint says how a connector can end at loc, the shape target,
/// where it has no connection point to glue to: at the whole shape or at a
/// position. It is empty for a shape that has points, which the message lists.
pub(crate) fn no_points_hint(loc: &AddLocated, target: &str, field: &str) -> String {
    if !loc.pts.is_empty() {
        return String::new();
    }
    let q = gostd::fmt::q;
    let end = field.rsplit('.').next().unwrap_or(field);
    let end = end.strip_suffix("_glue").unwrap_or(end);
    format!(
        "{} glues to the whole shape, for a connector from a master with Visio's dynamic glue (Dynamic connector); any connector can end at a position, given in {}. A side (:top, :right, :bottom, :left) needs a connection point there",
        q(target),
        q(end)
    )
}

/// pointList says which connection points loc has, each with its number
/// and the side it is on: "it has 1 top, 2 right, 3".
pub(crate) fn point_list(loc: &AddLocated, height: f64) -> String {
    if loc.pts.is_empty() {
        return "it has no connection points".into();
    }
    let shown = glue_box(loc, height);
    let list: Vec<String> = loc
        .pts
        .iter()
        .take(POINT_LIST_MAX)
        .map(|pt| {
            let n = pt.ix.wrapping_add(1);
            match side_of(shown.as_ref(), loc, pt, height) {
                Some((side, _)) => format!("{n} {side}"),
                None => n.to_string(),
            }
        })
        .collect();
    let mut text = format!("it has {}", list.join(", "));
    if loc.pts.len() > list.len() {
        text += &format!(" and {} more", loc.pts.len() - list.len());
    }
    text
}
