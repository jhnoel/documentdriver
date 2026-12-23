use crate::*;
use geom::Pt;
use vsdx_inherit::Shape;
use vsdx_place::Frame;

/// pathOf sets o's geom form (docs/contract.md §8): for a master-less
/// 2-D shape whose own Geometry is a polyline or curve in the form vsdx
/// writes (path.Parse), the form's name, whether it is closed and its
/// points in the view, or for several paths (one Geometry section each)
/// each path's points and closedness in Paths (each relative point scaled
/// by Width and Height and placed through the shape's transform, as a
/// connection site is). Rect and ellipse are not shown (read never
/// showed them, and a master instance's geometry is not derived); a
/// master instance, a shape whose transform
/// cannot be read and any other geometry show no geom.
pub(crate) fn path_of(o: &Object, s: &Shape, t: &ShapeTransform, f: Frame, page_h: f64) {
    let Some(node) = o.node.get() else {
        return;
    };
    if o.kind != SHAPE || s.has_master.get() || s.has_m_shape.get() {
        return;
    }
    let Some(g) = vsdx_path::parse(node) else {
        return;
    };
    if g.kind != vsdx_path::POLYLINE && g.kind != vsdx_path::CURVE {
        return;
    }
    let Ok(t) = t else {
        return;
    };
    o.geom.replace(g.kind);
    let view = |pts: &[Pt]| -> Vec<Pt> {
        pts.iter()
            .map(|p| vsdx_place::site(f, t, p.x * t.width, p.y * t.height, page_h))
            .collect()
    };
    if g.paths.len() > 1 {
        let paths = g.paths.iter().map(|sp| PathInfo {
            points: view(&sp.points),
            closed: sp.closed,
        });
        o.paths.replace(Some(paths.collect()));
        return;
    }
    o.closed.set(g.closed);
    o.points.replace(view(&g.points));
}
