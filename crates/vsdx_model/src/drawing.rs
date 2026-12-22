use crate::*;
use geom::{Affine, Pt};
use gostd::math::{atan2, hypot, sincos, tan, to_int};
use std::borrow::Cow;
use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;
use vsdx_inherit::{Resolver, Shape};
use vsdx_place::{Frame, Transform};
use vsdx_sheet::{Key, Sheet};

/// Drawing is what the drawing view (read --format svg, render without
/// LibreOffice) needs of an object beyond what read shows: its
/// effective geometry sections as paths in the view (points, y down)
/// and its text laid into its text block. Built only with
/// Options.Draw. Notes says what the drawing approximates or leaves
/// out of this object.
#[derive(Clone, Default)]
pub struct Drawing {
    pub paths: RefCell<Vec<DrawPath>>,
    pub text: RefCell<Option<Rc<TextBlock>>>,
    pub notes: RefCell<Vec<String>>,
}

/// DrawPath is one Geometry section: its segments in the view, whether
/// it ends where it starts (Closed, so it can be filled), and its
/// NoFill and NoLine cells.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawPath {
    pub segs: Vec<Seg>,
    pub closed: bool,
    pub no_fill: bool,
    pub no_line: bool,
}

/// Seg is one path segment in the view: Op 'M' (move to P[0]), 'L'
/// (line to P[0]) or 'C' (cubic Bézier through controls P[0], P[1] to
/// P[2]).
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Seg {
    pub op: u8,
    pub p: [Pt; 3],
}

impl Seg {
    /// End returns the point a segment ends at.
    pub fn end(self) -> Pt {
        if self.op == b'C' {
            self.p[2]
        } else {
            self.p[0]
        }
    }
}

/// maxDrawRows bounds the geometry rows one object draws; a shape with
/// more is drawn up to the bound, with a note.
pub(crate) const MAX_DRAW_ROWS: usize = 4096;

/// drawingOf sets o.Draw from the shape's effective Geometry sections
/// (inherit.Rows, so a master instance draws its master's geometry)
/// and its text block. Rows are drawn in section IX then row IX order;
/// a value is the cell's cached V (the value Visio last computed), never
/// a formula evaluated here. A shape whose transform cannot be read
/// draws nothing, with a note.
pub(crate) fn drawing_of(
    o: &Object,
    r: &Resolver,
    s: &Shape,
    t: &ShapeTransform,
    f: Frame,
    page_h: f64,
) {
    let d = Rc::new(Drawing::default());
    o.draw.replace(Some(d.clone()));
    let t = match t {
        Ok(t) => t,
        Err(missing) => {
            d.notes
                .borrow_mut()
                .push(format!("not drawn: {missing} not derived"));
            return;
        }
    };
    let m = t.local().then(f.m).then(vsdx_place::view(page_h));
    let mut rows = r.rows(Some(s), vsdx_vsd::SECTION_GEOMETRY);
    if rows.len() > MAX_DRAW_ROWS {
        rows.truncate(MAX_DRAW_ROWS);
        d.notes
            .borrow_mut()
            .push("geometry cut at 4096 rows".into());
    }
    let mut keys: Vec<Key> = rows
        .into_iter()
        .map(|row| row.key)
        .filter(|k| k.row_ix >= 0)
        .collect();
    keys.sort_by_key(|k| (k.section_ix, k.row_ix));
    let sheets = [
        s.sheet.borrow().clone(),
        r.master_shape(Some(s))
            .and_then(|ms| ms.sheet.borrow().clone()),
    ];
    let mut g = GeomWalker {
        r,
        s,
        sheets,
        t,
        m,
        d: &d,
        cur: Pt::default(),
        has: false,
        seg: Vec::new(),
    };
    for section in keys.chunk_by(|a, b| a.section_ix == b.section_ix) {
        g.section(section[0].section_ix, section);
    }
    text_block_of(&d, r, s, t, f, page_h);
}

/// geomWalker draws the rows of one shape's Geometry sections.
pub(crate) struct GeomWalker<'a> {
    pub(crate) r: &'a Resolver,
    pub(crate) s: &'a Shape,
    /// the shape's own sheet and its master shape's
    pub(crate) sheets: [Option<Rc<Sheet>>; 2],
    pub(crate) t: &'a Transform,
    pub(crate) m: Affine,
    pub(crate) d: &'a Drawing,
    /// current point, local inches
    pub(crate) cur: Pt,
    pub(crate) has: bool,
    pub(crate) seg: Vec<Seg>,
}

impl GeomWalker<'_> {
    /// cell returns the effective number of a row cell, reporting false
    /// when it is absent or not a number.
    pub(crate) fn cell(&self, k: &Key, name: &'static str) -> Option<f64> {
        row_number(self.r, self.s, k, name)
    }

    /// flag returns a section-level boolean cell (NoFill, NoLine, NoShow),
    /// false when absent.
    pub(crate) fn flag(&self, sec_ix: i64, name: &'static str) -> bool {
        let k = Key {
            section: vsdx_vsd::SECTION_GEOMETRY.into(),
            section_ix: sec_ix,
            row_ix: -1,
            cell: name.into(),
            ..Key::default()
        };
        self.r
            .cell(Some(self.s), &k)
            .is_some_and(|(c, _)| formats_is_on(&c.v))
    }
}

/// rowCellNames are the cells a Geometry row may store, searched for a
/// stored cell whose row element carries the row's type.
pub(crate) const ROW_CELL_NAMES: [&str; 7] = ["X", "Y", "A", "B", "C", "D", "E"];

impl GeomWalker<'_> {
    /// rowType returns a Geometry row's T: from the stored row element of
    /// any of its cells, on the shape's own sheet first and then its
    /// master shape's.
    pub(crate) fn row_type(&self, k: &Key) -> Cow<'static, str> {
        for sh in self.sheets.iter().flatten() {
            for name in ROW_CELL_NAMES {
                let row = sh.cell(&k.with_cell(name)).and_then(|c| c.node?.parent());
                if let Some(t) = row.and_then(|row| row.attr("T")) {
                    return t;
                }
            }
        }
        "".into()
    }

    /// section draws one Geometry section's rows (sorted by IX) into a
    /// DrawPath. A hidden section (NoShow) draws nothing.
    pub(crate) fn section(&mut self, sec_ix: i64, keys: &[Key]) {
        if self.flag(sec_ix, vsdx_vsd::CELL_GEOM_NO_SHOW) {
            return;
        }
        // The current point stays: a section that starts without a MoveTo
        // draws from it.
        self.seg.clear();
        self.has = false;
        for k in keys {
            let typ = self.row_type(k);
            self.row(k, &typ);
        }
        if self.seg.len() < 2 {
            return;
        }
        if !self.seg.iter().all(|s| finite_pts(&s.p)) {
            self.note("geometry with a point that is not finite not drawn");
            return;
        }
        let segs = std::mem::take(&mut self.seg);
        let (start, end) = (segs[0].p[0], segs[segs.len() - 1].end());
        let closed = (end.x - start.x).abs() < 1e-6 && (end.y - start.y).abs() < 1e-6;
        self.d.paths.borrow_mut().push(DrawPath {
            segs,
            closed,
            no_fill: self.flag(sec_ix, vsdx_vsd::CELL_GEOM_NO_FILL),
            no_line: self.flag(sec_ix, vsdx_vsd::CELL_GEOM_NO_LINE),
        });
    }

    /// moveTo starts a subpath at p (local inches).
    pub(crate) fn move_to(&mut self, p: Pt) {
        self.seg.push(Seg {
            op: b'M',
            p: [self.m.apply(p), Pt::default(), Pt::default()],
        });
        self.cur = p;
        self.has = true;
    }

    /// lineTo draws a line from the current point to p, starting a subpath
    /// at the origin when there is no current point.
    pub(crate) fn line_to(&mut self, p: Pt) {
        if !self.has {
            self.move_to(Pt::default());
        }
        self.seg.push(Seg {
            op: b'L',
            p: [self.m.apply(p), Pt::default(), Pt::default()],
        });
        self.cur = p;
    }

    /// cubicTo draws a cubic Bézier from the current point.
    pub(crate) fn cubic_to(&mut self, c1: Pt, c2: Pt, p: Pt) {
        if !self.has {
            self.move_to(Pt::default());
        }
        self.seg.push(Seg {
            op: b'C',
            p: [self.m.apply(c1), self.m.apply(c2), self.m.apply(p)],
        });
        self.cur = p;
    }

    /// note records an approximation once per object.
    pub(crate) fn note(&self, s: &str) {
        let mut notes = self.d.notes.borrow_mut();
        if !notes.iter().any(|n| n == s) {
            notes.push(s.into());
        }
    }

    /// pair returns two row cells as a point, scaled by the shape's size
    /// when rel, reporting whether both are derived.
    pub(crate) fn pair(
        &self,
        k: &Key,
        x_name: &'static str,
        y_name: &'static str,
        rel: bool,
    ) -> Option<Pt> {
        let (x, y) = (self.cell(k, x_name)?, self.cell(k, y_name)?);
        Some(if rel {
            Pt {
                x: x * self.t.width,
                y: y * self.t.height,
            }
        } else {
            Pt { x, y }
        })
    }

    /// row draws one Geometry row of type typ.
    pub(crate) fn row(&mut self, k: &Key, typ: &str) {
        if self.draw_row(k, typ).is_none() {
            self.note(&format!("{typ} row with a cell not derived not drawn"));
        }
    }

    /// draw_row draws or notes one Geometry row, None when a cell it needs
    /// is not derived.
    fn draw_row(&mut self, k: &Key, typ: &str) -> Option<()> {
        let rel = typ.len() > 3 && typ.starts_with("Rel");
        match typ {
            "MoveTo" | "RelMoveTo" => {
                let p = self.pair(k, "X", "Y", rel)?;
                self.move_to(p);
            }
            "LineTo" | "RelLineTo" => {
                let p = self.pair(k, "X", "Y", rel)?;
                self.line_to(p);
            }
            "RelCubBezTo" => {
                let p = self.pair(k, "X", "Y", true)?;
                let c1 = self.pair(k, "A", "B", true)?;
                let c2 = self.pair(k, "C", "D", true)?;
                self.cubic_to(c1, c2, p);
            }
            "RelQuadBezTo" => {
                let p = self.pair(k, "X", "Y", true)?;
                let c = self.pair(k, "A", "B", true)?;
                let p0 = self.cur;
                self.cubic_to(lerp(p0, c, 2.0 / 3.0), lerp(p, c, 2.0 / 3.0), p);
            }
            "ArcTo" => {
                let p = self.pair(k, "X", "Y", false)?;
                let bow = self.cell(k, "A")?;
                self.arc_to(p, bow);
            }
            "EllipticalArcTo" | "RelEllipticalArcTo" => {
                let p = self.pair(k, "X", "Y", rel)?;
                let c = self.pair(k, "A", "B", rel)?;
                let angle = self.cell(k, "C")?;
                let ratio = self.cell(k, "D")?;
                self.elliptical_arc_to(p, c, angle, ratio);
            }
            "Ellipse" => {
                let c = self.pair(k, "X", "Y", false)?;
                let a = self.pair(k, "A", "B", false)?;
                let b = self.pair(k, "C", "D", false)?;
                self.ellipse(c, a, b);
            }
            "PolylineTo" | "NURBSTo" | "SplineStart" | "SplineKnot" => {
                // The intermediate points live in a formula (POLYLINE,
                // NURBS) or a spline whose knots are not evaluated here:
                // the row is drawn as a straight line to its end point.
                let p = self.pair(k, "X", "Y", false)?;
                self.line_to(p);
                self.note(&format!("{typ} drawn as a straight line to its end point"));
            }
            "InfiniteLine" => self.note("InfiniteLine not drawn"),
            "" => self.note("geometry row without a type not drawn"),
            _ => self.note(&format!("{typ} row not drawn")),
        }
        Some(())
    }
}

/// lerp returns a + (b-a)*t.
pub(crate) fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    Pt {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

impl GeomWalker<'_> {
    /// arcTo draws Visio's ArcTo: a circular arc from the current point to
    /// p whose midpoint is bow from the chord's midpoint, to the right of
    /// the direction of travel (y up) for a positive bow, as LibreOffice's
    /// import draws it (a negative bow sweeps clockwise in the y-down view).
    pub(crate) fn arc_to(&mut self, p: Pt, bow: f64) {
        let p0 = self.cur;
        let (dx, dy) = (p.x - p0.x, p.y - p0.y);
        let chord = hypot(dx, dy);
        if bow == 0.0 || chord == 0.0 {
            self.line_to(p);
            return;
        }
        let mid = Pt {
            x: (p0.x + p.x) / 2.0,
            y: (p0.y + p.y) / 2.0,
        };
        // The right-hand normal in a y-up space.
        let (nx, ny) = (dy / chord, -dx / chord);
        self.arc3(
            Pt {
                x: mid.x + nx * bow,
                y: mid.y + ny * bow,
            },
            p,
        );
    }

    /// ellipticalArcTo draws Visio's EllipticalArcTo: an arc of the ellipse
    /// whose major axis is at angle (radians, counter-clockwise) and whose
    /// major to minor ratio is ratio, from the current point through c to
    /// p. The ellipse is mapped to a circle, the arc drawn there and mapped
    /// back.
    pub(crate) fn elliptical_arc_to(&mut self, p: Pt, c: Pt, angle: f64, ratio: f64) {
        if !(ratio > 0.0 && ratio.is_finite()) {
            self.line_to(p);
            self.note("EllipticalArcTo with a ratio that is not positive drawn as a line");
            return;
        }
        let to_circle = geom::rotate(-angle * 180.0 / PI).then(geom::scale(1.0 / ratio, 1.0));
        let Some(back) = to_circle.invert() else {
            self.line_to(p);
            return;
        };
        let saved = self.m;
        self.m = back.then(saved);
        self.cur = to_circle.apply(self.cur);
        self.arc3(to_circle.apply(c), to_circle.apply(p));
        self.m = saved;
        self.cur = p;
    }

    /// arc3 draws the circular arc from the current point through c to p as
    /// cubic Béziers (at most a quarter turn each); three collinear points
    /// draw a line.
    pub(crate) fn arc3(&mut self, c: Pt, p: Pt) {
        let (ax, ay) = (self.cur.x, self.cur.y);
        let (bx, by) = (c.x, c.y);
        let (cx, cy) = (p.x, p.y);
        let den = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
        if den.abs() < 1e-12 {
            self.line_to(p);
            return;
        }
        let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
        let ox = (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / den;
        let oy = (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / den;
        let rad = hypot(ax - ox, ay - oy);
        let t0 = atan2(ay - oy, ax - ox);
        let tm = atan2(by - oy, bx - ox);
        let t1 = atan2(cy - oy, cx - ox);
        let mut sweep = ccw_turn(t0, t1);
        if ccw_turn(t0, tm) > sweep {
            sweep -= 2.0 * PI; // clockwise through c
        }
        self.circle_arc(Pt { x: ox, y: oy }, rad, t0, sweep, p);
    }
}

/// ccwTurn returns the counter-clockwise turn from angle a to angle b,
/// in [0, 2π).
pub(crate) fn ccw_turn(a: f64, b: f64) -> f64 {
    let d = (b - a) % (2.0 * PI);
    if d < 0.0 { d + 2.0 * PI } else { d }
}

impl GeomWalker<'_> {
    /// circleArc draws the arc of the circle of radius rad about o from
    /// angle t0 through sweep radians as cubic Béziers of at most a quarter
    /// turn, ending exactly at end.
    pub(crate) fn circle_arc(&mut self, o: Pt, rad: f64, t0: f64, sweep: f64, end: Pt) {
        let n = to_int((sweep.abs() / (PI / 2.0) - 1e-9).ceil()).max(1);
        let step = sweep / n as f64;
        let k = 4.0 / 3.0 * tan(step / 4.0);
        let at = |t: f64| {
            let (s, c) = sincos(t);
            (
                Pt {
                    x: o.x + rad * c,
                    y: o.y + rad * s,
                },
                Pt {
                    x: -rad * s,
                    y: rad * c,
                },
            )
        };
        for i in 0..n {
            let (pa, da) = at(t0 + step * i as f64);
            let (mut pb, db) = at(t0 + step * (i + 1) as f64);
            if i == n - 1 {
                pb = end;
            }
            self.cubic_to(
                Pt {
                    x: pa.x + k * da.x,
                    y: pa.y + k * da.y,
                },
                Pt {
                    x: pb.x - k * db.x,
                    y: pb.y - k * db.y,
                },
                pb,
            );
        }
    }

    /// ellipse draws Visio's Ellipse row: centre c and the ends a and b of
    /// two conjugate semi-diameters, as four cubic Béziers (exact under the
    /// affine map from the unit circle).
    pub(crate) fn ellipse(&mut self, c: Pt, a: Pt, b: Pt) {
        let m = Affine {
            a: a.x - c.x,
            b: a.y - c.y,
            c: b.x - c.x,
            d: b.y - c.y,
            e: c.x,
            f: c.y,
        };
        let saved = self.m;
        self.m = m.then(saved);
        let start = Pt { x: 1.0, y: 0.0 };
        self.move_to(start);
        self.circle_arc(Pt::default(), 1.0, 0.0, 2.0 * PI, start);
        self.m = saved;
        self.cur = a;
        self.has = true;
    }
}

/// shapeNumber returns the effective number of a shape-level cell.
pub(crate) fn shape_number(r: &Resolver, s: &Shape, name: &'static str) -> Option<f64> {
    let (c, _) = r.cell(Some(s), &vsdx_sheet::shape_cell(name))?;
    vsdx_vsd::number(&c.v)
}
