use crate::*;

/// pathBoxSpec returns a copy of a polyline or curve object.add s whose
/// box is the bounds of its points, or of every path's (in the plan's
/// units), for placing the shape as a box is placed, and the paths it
/// stores (path.Normalize: a closed path's repeated last point dropped),
/// one for points and closed. The rules have
/// checked the points.
pub(crate) fn path_box_spec(s: &ObjectAddSpec) -> (ObjectAddSpec, Vec<vsdx_path::Subpath>) {
    let sub = |closed, points: &[Vec<f64>]| vsdx_path::Subpath {
        closed,
        points: vsdx_path::normalize(&plan_points(points), closed),
    };
    let subs: Vec<vsdx_path::Subpath> = if s.paths.is_empty() {
        vec![sub(s.closed, s.points.as_deref().unwrap_or_default())]
    } else {
        s.paths.iter().map(|p| sub(p.closed, &p.points)).collect()
    };
    let all: Vec<geom::Pt> = subs.iter().flat_map(|sp| &sp.points).copied().collect();
    let (lo, hi) = vsdx_path::bounds(&all);
    let mut c = s.clone();
    c.box_ = Some(vec![lo.x, lo.y, hi.x - lo.x, hi.y - lo.y]);
    (c, subs)
}

/// relPoints maps view points pts (in the plan's units, scaled to
/// points by scale) into the local space of a shape with transform tr
/// placed in frame on a page height inches high, as fractions of its
/// Width and Height (y up): the inverse of the map read uses to show
/// them (place.Site). A transform that cannot be inverted is
/// operation_failed at points.
pub(crate) fn rel_points(
    pts: &[geom::Pt],
    scale: f64,
    tr: &vsdx_place::Transform,
    frame: vsdx_place::Frame,
    height: f64,
) -> std::result::Result<Vec<geom::Pt>, gostd::Error> {
    let m = tr.local().then(frame.m).then(vsdx_place::view(height));
    let inv = match m.invert() {
        Some(inv) if tr.width > 0.0 && tr.height > 0.0 => inv,
        _ => {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "points",
                "the points cannot be placed in this frame"
            )
            .into());
        }
    };
    let rel = |p: &geom::Pt| {
        let l = inv.apply(geom::Pt {
            x: p.x * scale,
            y: p.y * scale,
        });
        geom::Pt {
            x: l.x / tr.width,
            y: l.y / tr.height,
        }
    };
    Ok(pts.iter().map(rel).collect())
}
