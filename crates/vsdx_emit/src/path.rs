use crate::*;
use gostd::bail;
use std::fmt::Write;
use vsdx_vsd::format_inches;

/// checkPath refuses a path with too few points for closed or with a
/// point that is not finite.
pub(crate) fn check_path(pts: &[geom::Pt], closed: bool) -> std::result::Result<(), gostd::Error> {
    let min = vsdx_path::min_points(closed);
    if (pts.len() as i64) < min {
        bail!(
            "vsdx: emit ShapeXML: a path needs at least {min} points, got {}",
            pts.len()
        );
    }
    for (i, p) in pts.iter().enumerate() {
        if !p.x.is_finite() || !p.y.is_finite() {
            bail!("vsdx: emit ShapeXML: point {i} is not finite");
        }
    }
    Ok(())
}

/// writePathGeometry writes Geometry section ix of a polyline or curve
/// (one section per path) in the form path.Parse recognises: NoFill 1
/// when open and 0 when closed, NoLine, NoShow, NoSnap and NoQuickDrag 0, a RelMoveTo at the
/// first point, then for a polyline one RelLineTo per further point and
/// for a curve one RelCubBezTo per path.CurveSegs segment (X, Y the end,
/// A, B the first control point, C, D the second: MS-VSDX RelCubBezTo,
/// visio.xsd line 3767); a closed path ends with a row back at the
/// first point. Every cell is a plain value of relative units.
pub(crate) fn write_path_geometry(
    b: &mut String,
    kind: &str,
    pts: &[geom::Pt],
    closed: bool,
    ix: i64,
) {
    let Some((first, rest)) = pts.split_first() else {
        return; // check_path refuses it
    };
    let _ = write!(b, "<Section N='Geometry' IX='{ix}'>");
    write_cell(b, "NoFill", if closed { ZERO } else { ONE });
    write_cell(b, "NoLine", ZERO);
    write_cell(b, "NoShow", ZERO);
    write_cell(b, "NoSnap", ZERO);
    write_cell(b, "NoQuickDrag", ZERO);
    write_rel_row(b, "RelMoveTo", 1, *first, None);
    let mut row = 2;
    if kind == vsdx_path::CURVE {
        for s in &vsdx_path::curve_segs(pts, closed) {
            write_rel_row(b, "RelCubBezTo", row, s.end, Some(s));
            row += 1;
        }
    } else {
        for p in rest {
            write_rel_row(b, "RelLineTo", row, *p, None);
            row += 1;
        }
        if closed {
            write_rel_row(b, "RelLineTo", row, *first, None);
        }
    }
    b.push_str("</Section>");
}

/// writeRelRow writes one relative row at IX ix: X and Y of p, and with
/// seg its control points as A, B, C, D.
pub(crate) fn write_rel_row(
    b: &mut String,
    typ: &str,
    ix: i64,
    p: geom::Pt,
    seg: Option<&vsdx_path::Seg>,
) {
    let _ = write!(b, "<Row T='{typ}' IX='{ix}'>");
    write_cell(b, "X", &format_inches(p.x));
    write_cell(b, "Y", &format_inches(p.y));
    if let Some(seg) = seg {
        write_cell(b, "A", &format_inches(seg.c1.x));
        write_cell(b, "B", &format_inches(seg.c1.y));
        write_cell(b, "C", &format_inches(seg.c2.x));
        write_cell(b, "D", &format_inches(seg.c2.y));
    }
    b.push_str("</Row>");
}
