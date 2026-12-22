use crate::*;
use geom::Pt;
use gostd::math::{hypot, max, sincos};
use gostd::strconv::atoi;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;
use vsdx_vsd::POINTS_PER_INCH;

/// dashPatterns are Visio's LinePattern values 2 to 23 as LibreOffice's
/// import draws them (libvisio VSDContentCollector::_lineProperties):
/// dash and gap lengths as multiples of the line weight.
pub(crate) static DASH_PATTERNS: LazyLock<BTreeMap<i64, &'static [f64]>> = LazyLock::new(|| {
    BTreeMap::from([
        (2, &[6.0, 3.0][..]),
        (3, &[1.0, 3.0][..]),
        (4, &[6.0, 3.0, 1.0, 3.0][..]),
        (5, &[6.0, 3.0, 1.0, 3.0, 1.0, 3.0][..]),
        (6, &[6.0, 3.0, 6.0, 3.0, 1.0, 3.0][..]),
        (7, &[14.0, 2.0, 6.0, 2.0][..]),
        (8, &[14.0, 2.0, 6.0, 2.0, 6.0, 2.0][..]),
        (9, &[3.0, 2.0][..]),
        (10, &[1.0, 2.0][..]),
        (11, &[3.0, 2.0, 1.0, 2.0][..]),
        (12, &[3.0, 2.0, 1.0, 2.0, 1.0, 2.0][..]),
        (13, &[3.0, 2.0, 3.0, 2.0, 1.0, 2.0][..]),
        (14, &[7.0, 2.0, 3.0, 2.0][..]),
        (15, &[7.0, 2.0, 3.0, 2.0, 3.0, 2.0][..]),
        (16, &[11.0, 5.0][..]),
        (17, &[1.0, 5.0][..]),
        (18, &[11.0, 5.0, 1.0, 5.0][..]),
        (19, &[11.0, 5.0, 1.0, 5.0, 1.0, 5.0][..]),
        (20, &[11.0, 5.0, 11.0, 5.0, 1.0, 5.0][..]),
        (21, &[27.0, 5.0, 11.0, 5.0][..]),
        (22, &[27.0, 5.0, 11.0, 5.0, 11.0, 5.0][..]),
        (23, &[2.0, 2.0][..]),
    ])
});

/// defaultWeight is the line weight drawn when none is derived: 0.75
/// pt, Visio's default line style weight (0.0104 in).
pub(crate) const DEFAULT_WEIGHT: f64 = 0.75;

/// minDashUnit is the smallest weight dash lengths are scaled by, so a
/// hairline's dashes stay visible.
pub(crate) const MIN_DASH_UNIT: f64 = 0.5;

impl View {
    /// strokes draws the outline of the object's paths that are not
    /// NoLine: dashed as its LinePattern, with arrowheads on a connector's
    /// or an open path's ends.
    pub(crate) fn strokes(&mut self, ob: &vsdx_model::Object, d: &vsdx_model::Drawing) {
        let mut polys = Vec::new();
        let paths = d.paths.borrow().clone();
        for p in paths.iter().filter(|p| !p.no_line) {
            polys.extend(render::flatten(&path_of(p), 0.1));
        }
        if polys.is_empty() {
            return;
        }
        let Some(l) = ob.line.borrow().clone() else {
            self.note("line not derived: not drawn");
            return;
        };
        if l.none {
            return;
        }
        let mut w = l.w;
        if !l.has_w {
            w = DEFAULT_WEIGHT;
            self.note("line weight not derived: 0.75 pt drawn");
        }
        let mut color = l.color.clone();
        if color.is_empty() {
            color = "#000000".into();
            self.note("line colour not derived: drawn black");
        }
        let (mut head, mut tail) = (None, None);
        if ob.kind == vsdx_model::CONNECTOR
            || matches!(ob.geom.borrow().as_str(), "polyline" | "curve")
        {
            let (begin, end) = (l.begin.borrow().clone(), l.end.borrow().clone());
            head = arrow_of(begin.as_deref(), w);
            tail = arrow_of(end.as_deref(), w);
        }
        let mut heads = Vec::new();
        if let Some(head) = head
            && !polys[0].closed
        {
            self.note_fallback(&head);
            let (pts, it) = head.place(&reversed(&polys[0].pts), &color);
            polys[0].pts = reversed(&pts);
            heads.push(it);
        }
        let last = polys.len() - 1;
        if let Some(tail) = tail
            && !polys[last].closed
        {
            self.note_fallback(&tail);
            let (pts, it) = tail.place(&polys[last].pts, &color);
            polys[last].pts = pts;
            heads.push(it);
        }
        let mut pattern = Vec::new();
        if !l.dash.is_empty() && l.dash != "1" {
            if let Some(p) = atoi(&l.dash).ok().and_then(|n| DASH_PATTERNS.get(&n)) {
                let unit = max(w, MIN_DASH_UNIT);
                pattern.extend(p.iter().map(|x| x * unit));
            } else {
                self.note(format!("line pattern {} drawn solid", l.dash));
            }
        }
        if !pattern.is_empty() && self.spent.spent() {
            pattern.clear();
            self.note(format!(
                "line pattern {} drawn solid: the drawing's patterns need too many marks",
                l.dash
            ));
        }
        let mut attrs = vec![attr("data-role", "line")];
        if !l.dash.is_empty() {
            attrs.push(attr("data-dash", &l.dash));
        }
        let (path, cut) = render::dash(&polys, &pattern);
        if cut {
            self.note(format!(
                "line pattern {} drawn solid: the line is too long to dash",
                l.dash
            ));
        }
        if !pattern.is_empty() {
            self.spent.drew(&path);
        }
        self.add(render::Item {
            kind: render::STROKE_ITEM,
            path,
            color,
            width: w,
            attrs,
            ..render::Item::default()
        });
        for it in heads {
            self.add(it);
        }
    }
}

/// reversed returns pts in reverse order, in a new slice.
pub(crate) fn reversed(pts: &[Pt]) -> Vec<Pt> {
    pts.iter().rev().copied().collect()
}

/// arrow is an arrowhead to draw: its index as stored, the marker
/// outline in a 20 by 20 box with the tip at (10, 0) and the base at
/// y 20 (libvisio's marker paths for 4 and 5; a circle of our own for
/// 10), and its length in points.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Arrow {
    pub(crate) index: String,
    pub(crate) length: f64,
    pub(crate) shape: Vec<Pt>,
    /// centred is set when the box's centre, not its tip, sits on the
    /// line's end point (the dot).
    pub(crate) centred: bool,
    /// back is how far behind the tip the line stops, as a fraction of
    /// the length, so it ends inside the head.
    pub(crate) back: f64,
    /// fallback is set when the arrow has no outline of its own and is
    /// drawn as the triangle.
    pub(crate) fallback: bool,
}

impl View {
    /// noteFallback notes an arrowhead about to be drawn as the triangle
    /// because its arrow has no outline of its own.
    pub(crate) fn note_fallback(&mut self, a: &Arrow) {
        if a.fallback {
            self.note(format!("arrow {} drawn as a triangle", a.index));
        }
    }
}

/// arrowOf returns the arrowhead of a line end of weight w, nil for
/// none. Its width is LibreOffice's for the weight (libvisio:
/// 0.1/(w*w+1) + 2.54w inches for a weight of w inches, at least
/// 0.05 in) and its length equals its width, as both markers' boxes
/// are square. Only triangle, stealth and dot have outlines; any other
/// arrow gets the triangle's, with fallback set. The dot is libvisio's
/// marker 10, a filled circle centred on the end at 0.7 of the width;
/// the line is not shortened and runs to its centre.
pub(crate) fn arrow_of(e: Option<&vsdx_model::LineEnd>, w: f64) -> Option<Arrow> {
    let e = e?;
    if matches!(e.arrow.as_str(), "" | "none" | "0") {
        return None;
    }
    let win = w / POINTS_PER_INCH as f64;
    let width = max(0.1 / (win * win + 1.0) + 2.54 * win, 0.05) * POINTS_PER_INCH as f64;
    let mut a = Arrow {
        index: e.arrow.clone(),
        length: width,
        ..Arrow::default()
    };
    match e.arrow.as_str() {
        "stealth" => {
            // m10 0-10 20q10,-5 20,0z: a quadratic base through (10, 15).
            a.shape = vec![Pt { x: 10.0, y: 0.0 }, Pt { x: 0.0, y: 20.0 }];
            for i in 1..8 {
                let t = f64::from(i) / 8.0;
                let u = 1.0 - t;
                a.shape.push(Pt {
                    x: 2.0 * u * t * 10.0 + t * t * 20.0,
                    y: u * u * 20.0 + 2.0 * u * t * 15.0 + t * t * 20.0,
                });
            }
            a.shape.push(Pt { x: 20.0, y: 20.0 });
            a.back = 0.75;
        }
        "dot" => {
            const N: i32 = 32;
            a.length *= 0.7;
            a.centred = true;
            for i in 0..N {
                let (sin, cos) = sincos(std::f64::consts::TAU * f64::from(i) / f64::from(N));
                a.shape.push(Pt {
                    x: 10.0 + 10.0 * cos,
                    y: 10.0 + 10.0 * sin,
                });
            }
        }
        _ => {
            a.fallback = e.arrow != "triangle";
            a.shape = vec![
                Pt { x: 10.0, y: 0.0 },
                Pt { x: 0.0, y: 20.0 },
                Pt { x: 20.0, y: 20.0 },
            ];
            a.back = 0.9;
        }
    }
    Some(a)
}

impl Arrow {
    /// place puts the arrowhead at the end of pts (its last point is the
    /// tip), aimed along the path over the head's length, and returns the
    /// path shortened so the line stops inside the head, with the head's
    /// fill item.
    pub(crate) fn place(&self, pts: &[Pt], color: &str) -> (Vec<Pt>, render::Item) {
        let (_, trimmed) = point_back(pts, self.length * self.back);
        let it = render::Item {
            kind: render::FILL_ITEM,
            path: render::polygon(&self.outline(pts)),
            color: color.into(),
            attrs: vec![
                attr("data-role", "arrowhead"),
                attr("data-arrow", &self.index),
            ],
            ..render::Item::default()
        };
        (trimmed, it)
    }

    /// outline returns the arrowhead's outline at the end of pts: its tip
    /// on the last point, or its centre there for a centred head, aimed
    /// along the path over the head's length.
    pub(crate) fn outline(&self, pts: &[Pt]) -> Vec<Pt> {
        let Some(&tip) = pts.last() else {
            return Vec::new();
        };
        let (base, _) = point_back(pts, self.length);
        let (mut dx, mut dy) = (tip.x - base.x, tip.y - base.y);
        let mut l = hypot(dx, dy);
        if l < 1e-9 {
            (dx, dy, l) = (1.0, 0.0, 1.0);
        }
        let (ux, uy) = (dx / l, dy / l); // along the line, toward the tip
        let (nx, ny) = (-uy, ux);
        let s = self.length / 20.0;
        // How far behind the end point the box's base is.
        let behind = if self.centred {
            self.length / 2.0
        } else {
            self.length
        };
        self.shape
            .iter()
            .map(|p| {
                let along = (20.0 - p.y) * s; // from the base toward the tip
                let across = (p.x - 10.0) * s;
                Pt {
                    x: tip.x - ux * (behind - along) + nx * across,
                    y: tip.y - uy * (behind - along) + ny * across,
                }
            })
            .collect()
    }
}

/// pointBack returns the point d back from the end of pts along it and
/// pts cut there (at least two points). A path shorter than d returns
/// its start and its first point twice.
pub(crate) fn point_back(pts: &[Pt], d: f64) -> (Pt, Vec<Pt>) {
    let mut left = d;
    for i in (1..pts.len()).rev() {
        let (a, b) = (pts[i - 1], pts[i]);
        let seg = hypot(b.x - a.x, b.y - a.y);
        if seg >= left && seg > 0.0 {
            let t = (seg - left) / seg;
            let p = Pt {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
            let mut cut = pts[..i].to_vec();
            cut.push(p);
            return (p, cut);
        }
        left -= seg;
    }
    let start = pts.first().copied().unwrap_or_default();
    (start, vec![start, start])
}

impl View {
    /// picture draws a picture's image in its box, cropped as read shows.
    pub(crate) fn picture(&mut self, ob: &vsdx_model::Object) {
        let Some(b) = ob.box_.borrow().clone() else {
            self.note("picture not drawn: box not derived");
            return;
        };
        let (Some(pic), Some(media)) = (ob.picture.borrow().clone(), self.o.media.clone()) else {
            self.note("picture not drawn: image part not available");
            return;
        };
        let Some((data, type_)) = media(&pic.image) else {
            self.note(format!("picture not drawn: {} cannot be read", pic.image));
            return;
        };
        let frame = geom::scale(b.w, b.h).then(b.matrix());
        let mut crop = [0.0, 0.0, 1.0, 1.0];
        if pic.has_crop.get() {
            let c = pic.crop.get();
            crop = [
                c[0] / 100.0,
                c[1] / 100.0,
                1.0 - (c[0] + c[2]) / 100.0,
                1.0 - (c[1] + c[3]) / 100.0,
            ];
        }
        self.add(render::Item {
            kind: render::IMAGE_ITEM,
            image: Some(Rc::new(render::Image {
                frame,
                type_,
                data,
                crop,
            })),
            attrs: vec![attr("data-role", "picture"), attr("data-image", &pic.image)],
            ..render::Item::default()
        });
    }

    /// text lays out a text block and draws it, over its text background
    /// when info (the object's text block cells) shows a colour.
    pub(crate) fn text(
        &mut self,
        tb: &vsdx_model::TextBlock,
        info: Option<&vsdx_model::TextBlockInfo>,
    ) {
        let mut b = render::TextBox {
            frame: tb.frame,
            w: tb.w,
            h: tb.h,
            margin: tb.margin,
            v_align: tb.v_align.clone(),
            ..render::TextBox::default()
        };
        if let Some(info) = info
            && info.has_bg
            && !info.bg_none
            && info.bg_trans < 100.0
        {
            b.background = info.bg_hex.clone();
            b.bg_opacity = 1.0 - info.bg_trans / 100.0;
        }
        for p in &tb.paras {
            let runs = p.runs.iter().map(|r| render::TextRun {
                text: r.text.clone(),
                br: r.br,
                font: r.style.font.clone(),
                size: r.style.size,
                color: r.style.color.clone(),
                bold: r.style.bold,
                italic: r.style.italic,
                underline: r.style.underline,
                strike: r.style.strike,
            });
            b.paras.push(render::TextPara {
                align: p.align.clone(),
                bullet: p.bullet.clone(),
                line_spacing: p.line_spacing,
                runs: runs.collect(),
            });
        }
        let (items, notes) = render::layout_text(&b);
        for n in notes {
            self.note(n);
        }
        if !finite_items(&items) {
            self.note("text not drawn: its lines are not at a finite place");
            return;
        }
        for mut it in items {
            if it.attrs.is_empty() {
                it.attrs = vec![attr("data-role", "text")];
            }
            self.add(it);
        }
    }
}

/// finiteItems reports whether every place of a text block's items is
/// finite: sizes and spacings that are finite can add up to one that is
/// not.
fn finite_items(items: &[render::Item]) -> bool {
    let finite = |x: f64, y: f64| x.is_finite() && y.is_finite();
    items.iter().all(|it| {
        let path = it
            .path
            .0
            .iter()
            .flat_map(|s| &s.p)
            .all(|p| finite(p.x, p.y));
        path && it.text.as_ref().is_none_or(|t| finite(t.x, t.y))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dot line end (arrow 10) has its own outline (no triangle
    /// fallback), a circle centred on the line's end point whose
    /// diameter is 0.7 of the arrow width for the line weight, and the
    /// line is not shortened, so it reaches the circle's centre.
    #[test]
    fn dot_arrow() {
        let w = 1.0;
        let a = arrow_of(
            Some(&vsdx_model::LineEnd {
                arrow: "dot".into(),
                ..Default::default()
            }),
            w,
        )
        .unwrap();
        assert!(!a.fallback);
        let win = w / 72.0;
        let want_r = 0.7 * max(0.1 / (win * win + 1.0) + 2.54 * win, 0.05) * 72.0 / 2.0;
        let pt = |x, y| Pt { x, y };
        for line in [
            vec![pt(0.0, 0.0), pt(100.0, 0.0)],
            vec![pt(5.0, 5.0), pt(5.0, 80.0), pt(60.0, 20.0)],
        ] {
            let tip = line[line.len() - 1];
            let (_, trimmed) = point_back(&line, a.length * a.back);
            let end = trimmed[trimmed.len() - 1];
            assert!(
                hypot(end.x - tip.x, end.y - tip.y) <= 1e-9,
                "line to {tip:?} ends at {end:?}"
            );
            let out = a.outline(&line);
            assert_eq!(out.len(), 32);
            for p in out {
                let r = hypot(p.x - tip.x, p.y - tip.y);
                assert!(
                    (r - want_r).abs() <= 1e-6,
                    "outline point {p:?} is {r} from the end, want {want_r}"
                );
            }
        }
    }

    /// A line end without an arrow has no head, and one without an
    /// outline of its own falls back to the triangle's.
    #[test]
    fn arrow_shapes() {
        let of = |arrow: &str| {
            arrow_of(
                Some(&vsdx_model::LineEnd {
                    arrow: arrow.into(),
                    ..Default::default()
                }),
                1.0,
            )
        };
        assert!(arrow_of(None, 1.0).is_none());
        for none in ["", "none", "0"] {
            assert!(of(none).is_none());
        }
        let (triangle, other, stealth) = (
            of("triangle").unwrap(),
            of("13").unwrap(),
            of("stealth").unwrap(),
        );
        assert!(!triangle.fallback && other.fallback && !stealth.fallback);
        assert_eq!(triangle.shape, other.shape);
        assert_eq!(stealth.shape.len(), 10);
    }

    /// A path shorter than the distance gives its start twice; a longer
    /// one is cut inside the segment reached.
    #[test]
    fn point_back_cuts() {
        let pt = |x, y| Pt { x, y };
        let line = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 4.0)];
        assert_eq!(
            point_back(&line, 6.0),
            (pt(8.0, 0.0), vec![pt(0.0, 0.0), pt(8.0, 0.0)])
        );
        assert_eq!(
            point_back(&line, 20.0),
            (pt(0.0, 0.0), vec![pt(0.0, 0.0), pt(0.0, 0.0)])
        );
    }
}
