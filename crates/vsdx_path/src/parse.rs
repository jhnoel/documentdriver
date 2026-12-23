use crate::*;
use ooxml_tree::Node;
use vsdx_vsd::{ELEM_CELL, ELEM_ROW, ELEM_SECTION, SECTION_GEOMETRY};

/// Geometry is a shape's geometry in one of the forms vsdx writes: its
/// Kind (Rect, Ellipse, Polyline, Curve), whether a path is Closed, and
/// a path's Points in relative units (fractions of Width and Height,
/// y up from the shape's lower-left corner), without the closing repeat.
/// A polyline or curve may have several paths, one Geometry section
/// each: Paths holds them all in section order, and Closed and Points
/// are the first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    pub kind: String,
    pub closed: bool,
    pub points: Vec<geom::Pt>,
    pub paths: Vec<Subpath>,
}

/// Subpath is one path of a polyline or curve: whether it is closed and
/// its points in relative units, without the closing repeat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subpath {
    pub closed: bool,
    pub points: Vec<geom::Pt>,
}

/// ellipseFormulas are the formulas of the Ellipse row emit writes, by
/// cell: the centre, the right point (A, B) and the top point (C, D).
pub(crate) const ELLIPSE_FORMULAS: [(&str, &str); 6] = [
    ("X", "Width*0.5"),
    ("Y", "Height*0.5"),
    ("A", "Width*1"),
    ("B", "Height*0.5"),
    ("C", "Width*0.5"),
    ("D", "Height*1"),
];

/// Parse recognises the geometry a shape element stores locally, and
/// reports false when it is not exactly one of the forms vsdx writes:
/// a Geometry section, not deleted, NoLine and NoShow 0 or absent, and
/// rows of one form with plain numeric cells (no formulas), or, for a
/// polyline or curve, several such sections, IX 0, 1, 2... in order,
/// each one path of the same kind (a hatch of disjoint lines):
///   - Rect: NoFill 0, RelMoveTo (0,0), RelLineTo (1,0) (1,1) (0,1) (0,0);
///   - Ellipse: NoFill 0, one Ellipse row with emit's Width*/Height*
///     formulas;
///   - Polyline: RelMoveTo then RelLineTo rows, at least one;
///   - Curve: RelMoveTo then RelCubBezTo rows whose control points are
///     CurveSegs of the rows' end points.
///
/// A path with NoFill 1 is open and every row's point is shown; one with
/// NoFill 0 is closed and must end at its start (the repeat is dropped).
/// The walk is over the shape's own children and one section's rows,
/// never a list of them. A master instance's geometry is the master's,
/// so callers ask only of master-less shapes.
pub fn parse(shape: impl Into<Option<Node>>) -> Option<Geometry> {
    let mut out: Option<Geometry> = None;
    let mut n = 0i64;
    for c in shape.into()?.elements_seq() {
        if c.local() != ELEM_SECTION || c.attr("N").is_none_or(|name| name != SECTION_GEOMETRY) {
            continue;
        }
        // Sections are stored in IX order, 0, 1, 2..., as emit writes
        // them.
        if c.attr("IX").is_none_or(|ix| ix != n.to_string()) {
            return None;
        }
        let g = parse_section(c)?;
        let is_path = g.kind == POLYLINE || g.kind == CURVE;
        let sub = Subpath {
            closed: g.closed,
            points: g.points.clone(),
        };
        // Several sections are one polyline or curve's paths.
        if out
            .as_ref()
            .is_some_and(|out| out.kind != g.kind || !is_path)
        {
            return None;
        }
        let out = out.get_or_insert(g);
        if is_path {
            out.paths.push(sub);
        }
        n += 1;
    }
    out
}

/// parseSection recognises one Geometry section (Parse's forms).
pub(crate) fn parse_section(section: Node) -> Option<Geometry> {
    if section.attr("Del").is_some_and(|v| v == "1") {
        return None;
    }
    let mut no_fill = false;
    let mut rows = Vec::new();
    for c in section.elements_seq() {
        match c.local() {
            ELEM_CELL => {
                let v = plain_number(c)?;
                match c.attr("N").as_deref() {
                    Some("NoFill") => {
                        no_fill = v == 1.0;
                        if v != 0.0 && v != 1.0 {
                            return None;
                        }
                    }
                    Some("NoLine" | "NoShow") if v != 0.0 => return None,
                    _ => {}
                }
            }
            ELEM_ROW => rows.push(read_row(c)?),
            _ => {}
        }
    }
    recognise(&rows, no_fill)
}

/// row is one Geometry row: its type, its point (X, Y), its other cells
/// A to D, which cells it stores, and its node for the Ellipse check.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) typ: String,
    pub(crate) pt: geom::Pt,
    pub(crate) abcd: [f64; 4],
    /// X, Y, A, B, C, D
    pub(crate) has: [bool; 6],
    pub(crate) node: Option<Node>,
}

/// rowCells are the cell names a row may store, in row.has order.
pub(crate) const ROW_CELLS: [&str; 6] = ["X", "Y", "A", "B", "C", "D"];

/// readRow reads one Row element: its T and its cells X, Y, A to D.
/// An Ellipse row's cells are checked by recognise (they carry
/// formulas); any other row's cells must be plain numbers, and a cell
/// of another name, a deleted row or a row without T is refused.
pub(crate) fn read_row(n: Node) -> Option<Row> {
    let typ = n.attr("T")?.into_owned();
    if n.attr("Del").is_some_and(|v| v == "1") {
        return None;
    }
    let mut r = Row {
        typ,
        node: Some(n),
        ..Default::default()
    };
    if r.typ == "Ellipse" {
        return Some(r);
    }
    for c in n.elements_seq() {
        if c.local() != ELEM_CELL {
            continue;
        }
        let v = plain_number(c)?;
        let i = cell_index(&c.attr("N").unwrap_or_default())?;
        r.has[i] = true;
        match i {
            0 => r.pt.x = v,
            1 => r.pt.y = v,
            _ => r.abcd[i - 2] = v,
        }
    }
    (r.has[0] && r.has[1]).then_some(r)
}

/// cellIndex returns the index of name in rowCells, -1 when absent.
pub(crate) fn cell_index(name: &str) -> Option<usize> {
    ROW_CELLS.iter().position(|c| *c == name)
}

/// plainNumber returns a cell's V as a number, reporting false when it
/// has a formula or its value is not a number.
pub(crate) fn plain_number(c: Node) -> Option<f64> {
    if c.attr("F").is_some() {
        return None;
    }
    vsdx_vsd::number(&c.attr("V")?)
}

/// recognise names the form of a section's rows (see Parse).
pub(crate) fn recognise(rows: &[Row], no_fill: bool) -> Option<Geometry> {
    if let [r] = rows
        && r.typ == "Ellipse"
    {
        let ok = !no_fill && r.node.is_some_and(ellipse_form);
        return ok.then(|| Geometry {
            kind: ELLIPSE.to_string(),
            ..Default::default()
        });
    }
    if rows.len() < 2 || rows[0].typ != "RelMoveTo" || rows[0].has[2] {
        return None;
    }
    let typ = rows[1].typ.as_str();
    let kind = match typ {
        "RelLineTo" => POLYLINE,
        "RelCubBezTo" => CURVE,
        _ => return None,
    };
    for r in &rows[1..] {
        // A line has none of A to D, a curve's row all of them.
        if r.typ != typ || r.has[2..].iter().any(|&has| has != (kind == CURVE)) {
            return None;
        }
    }
    let mut pts: Vec<geom::Pt> = rows.iter().map(|r| r.pt).collect();
    let closed = !no_fill;
    if closed {
        if !near(pts[0], pts[pts.len() - 1]) {
            return None;
        }
        pts.pop();
    }
    if (pts.len() as i64) < min_points(closed) {
        return None;
    }
    if kind == CURVE {
        for (s, r) in curve_segs(&pts, closed).iter().zip(&rows[1..]) {
            let [a, b, c, d] = r.abcd;
            if !near(s.c1, geom::Pt { x: a, y: b }) || !near(s.c2, geom::Pt { x: c, y: d }) {
                return None;
            }
        }
    }
    if kind == POLYLINE && closed && is_unit_square(&pts) {
        return Some(Geometry {
            kind: RECT.to_string(),
            ..Default::default()
        });
    }
    Some(Geometry {
        kind: kind.to_string(),
        closed,
        points: pts,
        paths: Vec::new(),
    })
}

/// unitSquare is the rect form's corners after its RelMoveTo, in order.
pub(crate) const UNIT_SQUARE: [geom::Pt; 4] = [
    geom::Pt { x: 0.0, y: 0.0 },
    geom::Pt { x: 1.0, y: 0.0 },
    geom::Pt { x: 1.0, y: 1.0 },
    geom::Pt { x: 0.0, y: 1.0 },
];

/// isUnitSquare reports whether pts are the rect form's corners.
pub(crate) fn is_unit_square(pts: &[geom::Pt]) -> bool {
    pts.len() == UNIT_SQUARE.len() && pts.iter().zip(UNIT_SQUARE).all(|(p, q)| near(*p, q))
}

/// ellipseForm reports whether an Ellipse row stores exactly emit's
/// formulas for its six cells, and no other cell.
pub(crate) fn ellipse_form(n: Node) -> bool {
    let mut seen = 0;
    for c in n.elements_seq() {
        if c.local() != ELEM_CELL {
            continue;
        }
        let name = c.attr("N").unwrap_or_default();
        let want = ELLIPSE_FORMULAS.iter().find(|(cell, _)| *cell == name);
        if want.is_none_or(|(_, f)| c.attr("F").is_none_or(|v| v != *f)) {
            return false;
        }
        seen += 1;
    }
    seen == ELLIPSE_FORMULAS.len()
}
