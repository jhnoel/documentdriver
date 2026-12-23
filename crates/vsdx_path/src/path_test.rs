use crate::*;
use geom::Pt;

const PTS: [Pt; 3] = [
    Pt { x: 0.0, y: 0.0 },
    Pt { x: 0.5, y: 1.0 },
    Pt { x: 1.0, y: 0.25 },
];

/// A row of the given type with its cells in ROW_CELLS order.
fn row(ix: usize, typ: &str, cells: &[f64]) -> String {
    let cells: String = ROW_CELLS
        .iter()
        .zip(cells)
        .map(|(n, v)| format!("<Cell N='{n}' V='{v}'/>"))
        .collect();
    format!("<Row T='{typ}' IX='{ix}'>{cells}</Row>")
}

/// A shape holding one path in the form the writer gives it.
fn shape(kind: &str, pts: &[Pt], closed: bool) -> String {
    let mut rows = row(1, "RelMoveTo", &[pts[0].x, pts[0].y]);
    if kind == CURVE {
        for (i, s) in curve_segs(pts, closed).iter().enumerate() {
            rows += &row(
                i + 2,
                "RelCubBezTo",
                &[s.end.x, s.end.y, s.c1.x, s.c1.y, s.c2.x, s.c2.y],
            );
        }
    } else {
        for (i, p) in pts[1..].iter().chain(closed.then_some(&pts[0])).enumerate() {
            rows += &row(i + 2, "RelLineTo", &[p.x, p.y]);
        }
    }
    let no_fill = i32::from(!closed);
    format!(
        "<Shape><Section N='Geometry' IX='0'><Cell N='NoFill' V='{no_fill}'/><Cell N='NoLine' V='0'/>{rows}</Section></Shape>"
    )
}

/// Parses the geometry of a shape's XML.
fn parse_xml(xml: &str) -> Option<Geometry> {
    parse(ooxml_tree::parse(xml.as_bytes()).unwrap().root())
}

/// A curve ends its segments at the points, with a continuous tangent.
#[test]
fn curves_pass_through_points() {
    let pts = [(0.0, 0.0), (1.0, 2.0), (3.0, 1.0), (4.0, 4.0)].map(|(x, y)| Pt { x, y });
    for closed in [false, true] {
        let segs = curve_segs(&pts, closed);
        assert_eq!(segs.len(), if closed { 4 } else { 3 });
        for (i, s) in segs.iter().enumerate() {
            assert_eq!(s.end, pts[(i + 1) % 4]);
        }
        for w in segs.windows(2) {
            let (p, a, b) = (w[0].end, w[0].c2, w[1].c1);
            assert!(
                (p.x - a.x - (b.x - p.x)).abs() < 1e-12 && (p.y - a.y - (b.y - p.y)).abs() < 1e-12
            );
        }
    }
    assert!(curve_segs(&pts[..1], false).is_empty() && curve_segs(&pts[..2], true).is_empty());
}

/// The box of points, and the repeat a closed path drops.
#[test]
fn bounds_and_normalizes() {
    assert_eq!(bounds(&PTS), (Pt { x: 0.0, y: 0.0 }, Pt { x: 1.0, y: 1.0 }));
    // A bound of something that is no number is none, beside an infinity too.
    let odd = [f64::NEG_INFINITY, f64::NAN, f64::INFINITY].map(|x| Pt { x, y: 0.0 });
    let (lo, hi) = bounds(&odd);
    assert!(lo.x.is_nan() && hi.x.is_nan());
    let ring = [PTS[0], PTS[1], PTS[2], PTS[0]];
    assert_eq!(normalize(&ring, true), PTS);
    assert_eq!(normalize(&ring, false), ring);
    assert_eq!(normalize(&PTS[..1], true), PTS[..1]);
}

/// Every form written is recognised, with its points.
#[test]
fn recognises_forms() {
    for kind in [POLYLINE, CURVE] {
        for closed in [false, true] {
            let paths = vec![Subpath {
                closed,
                points: PTS.to_vec(),
            }];
            let want = Geometry {
                kind: kind.into(),
                closed,
                points: PTS.to_vec(),
                paths,
            };
            assert_eq!(parse_xml(&shape(kind, &PTS, closed)), Some(want));
        }
    }
    let rect = parse_xml(&shape(POLYLINE, &UNIT_SQUARE, true)).unwrap();
    assert_eq!(
        rect,
        Geometry {
            kind: RECT.into(),
            ..Default::default()
        }
    );
    let cells: String = ELLIPSE_FORMULAS
        .iter()
        .map(|(n, f)| format!("<Cell N='{n}' V='1' F='{f}'/>"))
        .collect();
    let ellipse = format!(
        "<Shape><Section N='Geometry' IX='0'><Row T='Ellipse' IX='1'>{cells}</Row></Section></Shape>"
    );
    assert_eq!(parse_xml(&ellipse).unwrap().kind, ELLIPSE);
    assert_eq!(parse_xml(&ellipse.replace("Width*1", "Width*2")), None);
    let two = shape(POLYLINE, &PTS, false);
    let section = &two["<Shape>".len()..two.len() - "</Shape>".len()];
    let two = format!(
        "<Shape>{section}{}</Shape>",
        section.replace("IX='0'", "IX='1'")
    );
    assert_eq!(parse_xml(&two).unwrap().paths.len(), 2);
    assert_eq!(
        parse_xml(&format!("<Shape>{section}{section}</Shape>")),
        None
    );
}

/// Forms that are not claimed, each a mutation of a recognised one.
#[test]
fn refuses_other_forms() {
    let (line, curve) = (shape(POLYLINE, &PTS, false), shape(CURVE, &PTS, false));
    for (xml, from, to) in [
        (&line, "V='0.5'/>", "V='0.5' F='Width*0.25'/>"),
        (&line, "N='NoFill' V='1'", "N='NoFill' V='0'"),
        (&line, "N='NoFill' V='1'", "N='NoFill' V='2'"),
        (&line, "N='NoLine' V='0'", "N='NoLine' V='1'"),
        (
            &line,
            "T='RelLineTo' IX='2'",
            "T='RelLineTo' IX='2' Del='1'",
        ),
        (&line, "T='RelLineTo' IX='3'", "T='LineTo' IX='3'"),
        (&line, "IX='0'", "IX='1'"),
        (&curve, "N='A' V='", "N='A' V='9"),
        (&curve, "N='A'", "N='Q'"),
    ] {
        assert!(xml.contains(from), "{from}");
        assert_eq!(parse_xml(&xml.replacen(from, to, 1)), None, "{to}");
    }
    assert_eq!(parse_xml("<Shape/>"), None);
    assert_eq!(parse(None), None);
}
