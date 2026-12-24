use crate::*;
use geom::Pt;
use gostd::hash::Fnv64a;
use gostd::image::{Rgba, color::RGBA, png, rect};
use std::rc::Rc;

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

fn closed(pts: &[(f64, f64)]) -> Vec<Poly> {
    vec![Poly {
        pts: pts.iter().map(|p| pt(p.0, p.1)).collect(),
        closed: true,
    }]
}

/// The closed polyline of a rectangle at the origin.
fn rectangle(w: f64, h: f64) -> Vec<Poly> {
    closed(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])
}

/// A scene of one group.
fn scene(w: f64, h: f64, items: Vec<Item>) -> Scene {
    let groups = vec![Group {
        id: "g".into(),
        items,
        ..Default::default()
    }];
    Scene {
        w,
        h,
        background: "#FFFFFF".into(),
        groups,
        ..Default::default()
    }
}

/// A cubic quarter circle of radius 100 flattens to points within the
/// tolerance of the circle (the cubic itself is within 0.03 of it).
#[test]
fn flatten_quarter_circle() {
    let k = 4.0 / 3.0 * gostd::math::tan(std::f64::consts::PI / 8.0) * 100.0;
    let p = Path::default().move_to(pt(100.0, 0.0)).cubic_to(
        pt(100.0, k),
        pt(k, 100.0),
        pt(0.0, 100.0),
    );
    let polys = flatten(&p, 0.1);
    assert_eq!(polys.len(), 1);
    assert!(polys[0].pts.len() >= 8);
    for p in &polys[0].pts {
        assert!((p.x.hypot(p.y) - 100.0).abs() <= 0.15, "{p:?}");
    }
}

/// A 100 pt line dashed 6 on, 3 off: 12 dashes starting at 0, each 6 long
/// except the last (100 - 11*9 = 1).
#[test]
fn dash_lengths() {
    let line = [Poly {
        pts: vec![pt(0.0, 0.0), pt(100.0, 0.0)],
        closed: false,
    }];
    let (p, _) = dash(&line, &[6.0, 3.0]);
    assert_eq!(p.0.len(), 24);
    for (i, d) in p.0.chunks(2).enumerate() {
        assert_eq!((d[0].op, d[1].op), (b'M', b'L'));
        let start = i as f64 * 9.0;
        assert!(
            (d[0].p[0].x - start).abs() < 1e-9
                && (d[1].p[0].x - (start + 6.0).min(100.0)).abs() < 1e-9,
            "{i}"
        );
    }
    assert_eq!(dash(&line, &[]).0.0.len(), 2);
}

/// A line too long to dash is drawn whole, as cut, however far it goes.
#[test]
fn dash_long_line() {
    for x in [1e7, 1e20, f64::INFINITY] {
        let line = [Poly {
            pts: vec![pt(0.0, 0.0), pt(x, 0.0)],
            closed: false,
        }];
        let (p, cut) = dash(&line, &[6.0, 3.0]);
        assert_eq!((p.0.len(), cut), (2, true), "{x}");
    }
}

/// A drawing's patterns are counted together: many areas, each within its
/// own bounds, spend the drawing's budget by their segments and by the
/// work of placing them.
#[test]
fn budget() {
    let area = rectangle(1000.0, 1000.0);
    let path = |n: usize| Path(dash(&area, &[]).0.0.into_iter().cycle().take(n).collect());
    let (mut small, mut drawn, mut worked) =
        (Budget::default(), Budget::default(), Budget::default());
    small.filled(&area, 4.0, true);
    small.drew(&path(1000));
    assert!(!small.spent());
    for _ in 0..20 {
        drawn.drew(&path(100_000));
        worked.filled(&area, 0.2, true);
    }
    assert!(drawn.spent() && worked.spent());
}

/// An outline crossing every line many times is cut at a bound on the
/// pieces, not only on the lines.
#[test]
fn hatch_comb() {
    let mut pts = vec![pt(0.0, 2000.0)];
    for i in 0..500 {
        let x = f64::from(i) * 4.0;
        pts.extend([
            pt(x, 0.0),
            pt(x + 2.0, 0.0),
            pt(x + 2.0, 1999.0),
            pt(x + 4.0, 1999.0),
        ]);
    }
    pts.push(pt(2000.0, 2000.0));
    let (p, cut) = hatch(&[Poly { pts, closed: true }], 0.0, 1.0);
    assert!(
        cut && (400_000..=402_000).contains(&p.0.len()),
        "{}",
        p.0.len()
    );
}

/// Horizontal hatching of a 90 by 80 rectangle, 7.2 apart: the lines
/// y = 7.2k for k = 1..11 (the edges themselves are not drawn).
#[test]
fn hatch_rect() {
    let (p, cut) = hatch(&rectangle(90.0, 80.0), 0.0, 7.2);
    assert!(!cut);
    assert_eq!(p.0.len(), 22);
    for (i, l) in p.0.chunks(2).enumerate() {
        let (a, b, y) = (l[0].p[0], l[1].p[0], 7.2 * (i + 1) as f64);
        assert!((a.y - y).abs() < 1e-9 && (b.y - y).abs() < 1e-9, "{i}");
        assert!(
            a.x.min(b.x).abs() < 1e-9 && (a.x.max(b.x) - 90.0).abs() < 1e-9,
            "{i}"
        );
    }
}

/// A line through both arms of a U shape is clipped to two pieces, never
/// across the gap, and diagonal hatch ends lie on the outline.
#[test]
fn hatch_concave() {
    let u = closed(&[
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 60.0),
        (60.0, 60.0),
        (60.0, 0.0),
        (90.0, 0.0),
        (90.0, 90.0),
        (0.0, 90.0),
    ]);
    for l in hatch(&u, 0.0, 10.0).0.0.chunks(2) {
        let (a, b) = (l[0].p[0], l[1].p[0]);
        assert!(inside(&u, lerp_pt(a, b, 0.5)), "{a:?} {b:?}");
        assert!(
            a.y >= 60.0 || (b.x - a.x).abs() <= 30.0 + 1e-9,
            "{a:?} {b:?}"
        );
    }
    let (d, _) = hatch(&rectangle(50.0, 50.0), -45.0, 5.0);
    assert!(!d.0.is_empty());
    for s in &d.0 {
        let p = s.p[0];
        assert!(
            [p.x, p.y, p.x - 50.0, p.y - 50.0]
                .iter()
                .any(|v| v.abs() < 1e-9),
            "{p:?}"
        );
    }
}

#[test]
fn dots_inside() {
    let tri = closed(&[(10.0, 10.0), (110.0, 10.0), (60.0, 90.0)]);
    let (p, cut) = dots(&tri, 3.6, 1.0);
    assert!(!cut && !p.0.is_empty());
    for d in p.0.chunks(5) {
        assert!(inside(&tri, lerp_pt(d[0].p[0], d[2].p[0], 0.5)));
    }
}

/// Areas without height or width hold no dot, but have more columns or rows
/// than dots counts.
#[test]
fn dots_flat_area() {
    for (x, y) in [(1e12, 0.0), (0.0, 1e12)] {
        let (p, cut) = dots(&closed(&[(0.0, 0.0), (x, y), (x, y), (0.0, 0.0)]), 3.6, 1.0);
        assert!(cut && p.0.is_empty(), "{x} {y}: {}", p.0.len());
    }
}

/// Coordinates a counter cannot step through end the fill, as cut.
#[test]
fn far_fills_end() {
    let far = closed(&[(1e18, 1e18), (1e18 + 4096.0, 1e18), (1e18, 1e18 + 4096.0)]);
    assert!(hatch(&far, 0.0, 1.0).1);
    let point = closed(&[(1e18, 1e18)]);
    assert!(dots(&point, 1.0, 0.5).1);
}

/// Wrapping against the width tables and the three vertical alignments: no
/// line wider than the box less its margins, the words in order, centred
/// text anchored in the middle, the first baseline moving down.
#[test]
fn layout_wrap_and_align() {
    let text = "The quick brown fox jumps over the lazy dog and keeps on running far away";
    let run = TextRun {
        text: text.into(),
        size: 12.0,
        ..Default::default()
    };
    let mut b = TextBox {
        frame: geom::identity(),
        w: 120.0,
        h: 200.0,
        margin: [4.0; 4],
        paras: vec![TextPara {
            align: "center".into(),
            runs: vec![run],
            ..Default::default()
        }],
        ..Default::default()
    };
    let firsts = ["top", "middle", "bottom"].map(|va| {
        b.v_align = va.into();
        let (items, notes) = layout_text(&b);
        assert!(notes.is_empty());
        let lines: Vec<_> = items.iter().filter_map(|it| it.text.as_ref()).collect();
        let mut words = Vec::new();
        for l in &lines {
            assert_eq!((l.anchor.as_str(), l.x), ("middle", 60.0));
            let w: f64 = l
                .spans
                .iter()
                .map(|s| text_width(&s.family, s.bold, s.italic, s.size, &s.text))
                .sum();
            assert!(w <= 112.0 + 1e-9);
            words.extend(l.spans.iter().flat_map(|s| s.text.split_whitespace()));
        }
        assert!(lines.is_sorted_by(|a, b| a.y < b.y));
        assert_eq!(words.join(" "), text);
        lines[0].y
    });
    assert!(firsts[0] < firsts[1] && firsts[1] < firsts[2]);
    assert!(firsts[0] >= 4.0 && firsts[0] <= 4.0 + 12.0 * 1.2);
}

/// A word wider than the box is cut between characters.
#[test]
fn layout_long_word() {
    let run = TextRun {
        text: "W".repeat(20),
        ..Default::default()
    };
    let b = TextBox {
        frame: geom::identity(),
        w: 40.0,
        h: 100.0,
        paras: vec![TextPara {
            align: "left".into(),
            runs: vec![run],
            ..Default::default()
        }],
        ..Default::default()
    };
    let (items, _) = layout_text(&b);
    assert!(items.len() >= 5);
    for l in items.iter().filter_map(|it| it.text.as_ref()) {
        assert!(
            text_width(&l.spans[0].family, false, false, 12.0, &l.spans[0].text) <= 40.0 + 1e-9
        );
    }
}

/// A bulleted paragraph that is empty, or starts with a break, lays out
/// without its bullet.
#[test]
fn layout_bullet_without_text() {
    for runs in [
        vec![],
        vec![TextRun {
            br: true,
            ..Default::default()
        }],
        vec![TextRun {
            text: "\na".into(),
            ..Default::default()
        }],
    ] {
        let paras = vec![TextPara {
            bullet: "•".into(),
            runs,
            ..Default::default()
        }];
        let b = TextBox {
            frame: geom::identity(),
            w: 40.0,
            h: 40.0,
            paras,
            ..Default::default()
        };
        for it in layout_text(&b).0 {
            assert_eq!(it.text.unwrap().spans[0].text, "a");
        }
    }
}

/// A filled 10 by 10 square at (10.25, 10.25) at scale 2 is solid inside,
/// white outside and half covered on its edge; a 2 pt stroke covers exactly
/// the four pixel rows under it; a line doubling back on itself is solid.
#[test]
fn rasterise_fill_and_stroke() {
    let stroke = |y: f64, xs: &[f64], width| {
        let mut path = Path::default().move_to(pt(xs[0], y));
        for &x in &xs[1..] {
            path = path.line_to(pt(x, y));
        }
        Item {
            kind: STROKE_ITEM,
            path,
            color: "#000000".into(),
            width,
            ..Default::default()
        }
    };
    let square = polygon(&[
        pt(10.25, 10.25),
        pt(20.25, 10.25),
        pt(20.25, 20.25),
        pt(10.25, 20.25),
    ]);
    let fill = Item {
        kind: FILL_ITEM,
        path: square,
        color: "#000000".into(),
        ..Default::default()
    };
    let (img, notes) = rasterise(
        &scene(40.0, 40.0, vec![fill, stroke(30.0, &[5.0, 35.0], 2.0)]),
        2.0,
    )
    .unwrap();
    assert!(notes.is_empty());
    let gray = |x, y| img.at(x, y).r;
    assert_eq!((gray(30, 30), gray(5, 5)), (0, 255));
    assert!((120..=135).contains(&gray(20, 30)));
    for y in 56..64 {
        assert_eq!(
            gray(40, y),
            if (58..62).contains(&y) { 0 } else { 255 },
            "{y}"
        );
    }
    let (img, _) = rasterise(
        &scene(20.0, 20.0, vec![stroke(10.0, &[2.0, 18.0, 4.0], 4.0)]),
        1.0,
    )
    .unwrap();
    assert_eq!(img.at(10, 10).r, 0);
}

/// Shapes at no place, or beyond every picture, draw nothing.
#[test]
fn rasterise_far_shapes() {
    for v in [
        1e19,
        -1e19,
        1e300,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        let path = polygon(&[pt(v, 1.0), pt(5.0, v), pt(v, v), pt(1.0, 5.0)]);
        let fill = Item {
            kind: FILL_ITEM,
            path: path.clone(),
            ..Default::default()
        };
        let stroke = Item {
            kind: STROKE_ITEM,
            path,
            width: 1.0,
            ..Default::default()
        };
        rasterise(&scene(10.0, 10.0, vec![fill, stroke]), 1.0).unwrap();
    }
}

/// Shapes wholly beyond the picture in x or in y draw nothing.
#[test]
fn rasterise_shapes_beyond() {
    for v in [1e19, -1e19, 1e300, f64::INFINITY, f64::NAN] {
        for path in [
            polygon(&[pt(v, 1.0), pt(1.5 * v, 1.0), pt(v, 5.0)]),
            polygon(&[pt(1.0, v), pt(1.0, 1.5 * v), pt(5.0, v)]),
        ] {
            let item = |kind| Item {
                kind,
                path: path.clone(),
                width: 1.0,
                ..Default::default()
            };
            let items = vec![item(FILL_ITEM), item(STROKE_ITEM)];
            let (img, _) = rasterise(&scene(10.0, 10.0, items), 1.0).unwrap();
            assert!(img.pix.iter().all(|&p| p == 255), "{v}");
        }
    }
}

#[test]
fn rasterise_refuses_sizes() {
    let err = |w, h, scale| {
        rasterise(&scene(w, h, vec![]), scale)
            .err()
            .unwrap()
            .to_string()
    };
    assert_eq!(err(1.0, 1.0, 0.0), "render: scale 0 is not positive");
    assert_eq!(err(1.0, 1.0, f64::NAN), "render: scale NaN is not positive");
    assert_eq!(
        err(1e6, 1e6, 1.0),
        format!(
            "render: a 1000000 by 1000000 pixel picture is out of bounds (at most {MAX_RASTER_PIXELS} pixels)"
        )
    );
}

/// The advance widths of printable ASCII, in thousandths of an em, that
/// layouts rest on.
#[test]
fn ascii_widths() {
    for (face, bold, table) in [
        ("Calibri", false, WIDTHS[0]),
        ("Calibri", true, WIDTHS[1]),
        ("Arial", false, WIDTHS[2]),
        ("Arial", true, WIDTHS[3]),
        ("Times New Roman", false, WIDTHS[4]),
        ("Times New Roman", true, WIDTHS[5]),
    ] {
        for (r, want) in (' '..='~').zip(table) {
            assert_eq!(
                (rune_width(face, bold, false, r) * 1000.0).round(),
                want as f64,
                "{face} {bold} {r:?}"
            );
        }
    }
    assert!(
        FACES
            .fonts
            .iter()
            .flatten()
            .chain([&FACES.fallback])
            .all(Option::is_some)
    );
}

/// Calibri, Arial and Times New Roman, regular and bold of each.
#[rustfmt::skip]
const WIDTHS: [[u16; 95]; 6] = [
    [226, 326, 401, 498, 507, 715, 682, 221, 303, 303, 498, 498, 250, 306, 252, 386, 507, 507, 507, 507, 507, 507, 507, 507, 507, 507, 268, 268, 498, 498, 498, 463, 894, 579, 544, 533, 615, 488, 459, 631, 623, 252, 319, 520, 420, 855, 646, 662, 517, 673, 543, 459, 487, 642, 567, 890, 519, 487, 468, 307, 386, 307, 498, 498, 291, 479, 525, 423, 525, 498, 305, 471, 525, 229, 239, 455, 229, 799, 525, 527, 525, 525, 349, 391, 335, 525, 452, 715, 433, 453, 395, 314, 460, 314, 498],
    [226, 326, 438, 498, 507, 729, 705, 233, 312, 312, 498, 498, 258, 306, 267, 430, 507, 507, 507, 507, 507, 507, 507, 507, 507, 507, 276, 276, 498, 498, 498, 463, 898, 606, 561, 529, 630, 488, 459, 637, 631, 267, 331, 547, 423, 874, 659, 676, 532, 686, 563, 473, 495, 653, 591, 906, 551, 520, 478, 325, 430, 325, 498, 498, 300, 494, 537, 418, 537, 503, 316, 474, 537, 246, 255, 480, 246, 813, 537, 538, 537, 537, 355, 399, 347, 537, 473, 745, 459, 474, 397, 344, 475, 344, 498],
    [278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584],
    [278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584],
    [250, 333, 408, 500, 500, 833, 778, 180, 333, 333, 500, 564, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 278, 278, 564, 564, 564, 444, 921, 722, 667, 667, 722, 611, 556, 722, 722, 333, 389, 722, 611, 889, 722, 722, 556, 722, 667, 556, 611, 722, 722, 944, 722, 722, 611, 333, 278, 333, 469, 500, 333, 444, 500, 444, 500, 444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500, 500, 333, 389, 278, 500, 500, 722, 500, 500, 444, 480, 200, 480, 541],
    [250, 333, 555, 500, 500, 1000, 833, 278, 333, 333, 500, 570, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 333, 333, 570, 570, 570, 500, 930, 722, 667, 722, 722, 667, 611, 778, 778, 389, 500, 778, 667, 944, 722, 778, 611, 778, 722, 556, 667, 722, 722, 1000, 722, 722, 667, 333, 278, 333, 581, 500, 333, 500, 556, 444, 556, 444, 333, 500, 556, 278, 333, 556, 278, 833, 556, 500, 556, 556, 444, 389, 333, 556, 500, 722, 500, 500, 444, 394, 220, 394, 520],
];

/// The characters the renderer must draw from a real glyph in every face
/// and style.
const COVERAGE_TEXT: &str = concat!(
    "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    "ÀÁÂÄÅÆÇÈÉÊËÌÍÎÏÑÒÓÔÖØÙÚÛÜßàáâäåæçèéêëìíîïñòóôöøùúûüÿ°±²³µ·×÷§¶©®",
    "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρστυφχψω",
    "←↑→↓↔↕⇒⇐⇔",
    "₀₁₂₃₄₅₆₇₈₉⁰¹⁴⁵⁶⁷⁸⁹",
    "•…–—‘’“”′″‰€≤≥≠≈∞√∑∫∂∆Ω",
);

/// Each of those characters inks the picture, without a note; one no font
/// has is left out with a note naming it.
#[test]
fn glyph_coverage() {
    let draw = |face: &str, bold, italic, s: String| {
        let spans = vec![Span {
            text: s,
            family: family(face),
            size: 20.0,
            color: "#000000".into(),
            bold,
            italic,
        }];
        let line = TextLine {
            frame: geom::identity(),
            x: 4.0,
            y: 20.0,
            anchor: "start".into(),
            spans,
        };
        let item = Item {
            kind: TEXT_ITEM,
            text: Some(Rc::new(line)),
            ..Default::default()
        };
        let (img, notes) = rasterise(&scene(40.0, 28.0, vec![item]), 1.0).unwrap();
        (img.pix.iter().any(|&p| p < 250), notes)
    };
    for face in ["Calibri", "Arial", "Times New Roman"] {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            for r in COVERAGE_TEXT.chars() {
                assert_eq!(
                    draw(face, bold, italic, r.into()),
                    (true, vec![]),
                    "{face} {bold} {italic} {r}"
                );
            }
        }
    }
    let note = "g: text: no embedded font has U+E000 (left out)".to_string();
    assert_eq!(
        draw("", false, false, "\u{e000}".into()),
        (false, vec![note])
    );
}

/// SVG text drops the characters XML cannot store, and writes tab, line
/// feed and carriage return as a space.
#[test]
fn svg_characters() {
    for r in ('\0'..' ').chain(['\u{fffe}', '\u{ffff}']) {
        let want = if matches!(r, '\t' | '\n' | '\r') {
            "a b"
        } else {
            "ab"
        };
        assert_eq!(svg_text(&format!("a{r}b")), want, "{r:?}");
    }
    let kept = " \u{7f}\u{85}\u{d7ff}\u{e000}\u{fffd}\u{10000}\u{1f600}\u{10ffff}";
    assert_eq!(svg_text(kept), kept);
}

/// A small deterministic generator.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A value in [lo, hi).
    fn float(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * (self.next() % 1_000_000) as f64 / 1_000_000.0
    }

    fn point(&mut self) -> Pt {
        let x = self.float(-50.0, 350.0);
        pt(x, self.float(-50.0, 350.0))
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[(self.next() % of.len() as u64) as usize]
    }

    fn path(&mut self) -> Path {
        let mut p = Path::default();
        for _ in 0..1 + self.next() % 6 {
            p = match self.next() % 4 {
                0 => p.move_to(self.point()),
                1 => p.line_to(self.point()),
                2 => {
                    let (a, b) = (self.point(), self.point());
                    p.cubic_to(a, b, self.point())
                }
                _ => p.close(),
            };
        }
        p
    }
}

const TEXTS: [&str; 7] = [
    "a<b>&c",
    "\"quoted' \u{1}\u{7f}",
    "日本語 text",
    "tab\there\nnew",
    "\u{fffe}\u{ffff}é ffi  AV",
    "",
    "The quick brown fox jumps\r\n over Ωmega→x",
];

const FACES_USED: [&str; 5] = [
    "Odd 'Face'",
    "",
    "Arial",
    "Times New Roman, serif",
    "calibri light",
];

const GO_HASHES: [&str; 3] = ["4a3724fdaa1a35e3", "14e1718711cee311", "200cca15288337a4"];

/// Random scenes of every kind of item give the SVG text, the notes, the
/// picture and the overlays the Go program gave for them, byte for byte:
/// the hashes were taken from it with the same generator.
#[test]
fn scenes_as_go() {
    let mut r = XorShift(0x9e3779b97f4a7c15);
    let mut hashes = [Fnv64a::new(), Fnv64a::new(), Fnv64a::new()];
    let mut picture = Rgba::new(rect(0, 0, 5, 4));
    for i in 0..20 {
        let (r, g, b, a) = (
            i as u8 * 12,
            255 - i as u8 * 9,
            i as u8 * 5,
            255 - i as u8 * 10,
        );
        let dim = |v: u8| (v as u32 * a as u32 / 255) as u8;
        picture.set(
            i % 5,
            i / 5,
            RGBA {
                r: dim(r),
                g: dim(g),
                b: dim(b),
                a,
            },
        );
    }
    let picture = png::encode(&picture).unwrap();
    for n in 0..200 {
        let attr = |k: &str, v: &str| vec![[k.to_string(), v.to_string()]];
        let mut s = Scene {
            w: r.float(1.0, 300.0),
            ..Default::default()
        };
        s.h = r.float(1.0, 300.0);
        s.background = "#FFFFFF".into();
        s.attrs = attr("data-x", r#"<"&'>"#);
        for g in 0..1 + r.next() % 4 {
            let mut grp = Group {
                id: format!("page0/s{g}"),
                attrs: attr("data-kind", "a\"b"),
                items: vec![],
            };
            for _ in 0..1 + r.next() % 5 {
                let path = r.path();
                match r.next() % 7 {
                    0 => {
                        let opacity = r.float(0.0, 1.0);
                        grp.items.push(Item {
                            kind: FILL_ITEM,
                            path,
                            color: "#123456".into(),
                            opacity,
                            ..Default::default()
                        });
                    }
                    1 => {
                        let width = r.float(0.0, 5.0);
                        grp.items.push(Item {
                            kind: STROKE_ITEM,
                            path,
                            color: "#ABCDEF".into(),
                            width,
                            ..Default::default()
                        });
                    }
                    2 => {
                        let mut line = TextLine {
                            frame: geom::rotate(r.float(0.0, 360.0)),
                            ..Default::default()
                        };
                        line.x = r.float(0.0, 100.0);
                        line.y = r.float(0.0, 100.0);
                        line.anchor = r.one(&["start", "middle", "end"]).into();
                        for color in ["#000000", "#FF0000"] {
                            let text = r.one(&TEXTS).to_string();
                            let family = family(r.one(&FACES_USED));
                            let size = r.float(1.0, 30.0);
                            let bold = r.next().is_multiple_of(2);
                            let italic = r.next().is_multiple_of(2);
                            line.spans.push(Span {
                                text,
                                family,
                                size,
                                color: color.into(),
                                bold,
                                italic,
                            });
                        }
                        grp.items.push(Item {
                            kind: TEXT_ITEM,
                            text: Some(Rc::new(line)),
                            ..Default::default()
                        });
                    }
                    3 => {
                        let turn = geom::rotate(r.float(0.0, 360.0));
                        let x = r.float(1.0, 90.0);
                        let size = geom::scale(x, r.float(1.0, 90.0));
                        let at = r.point();
                        let mut im = Image {
                            frame: size.then(turn).then(geom::translate(at.x, at.y)),
                            type_: "image/png".into(),
                            data: Rc::new(picture.clone()),
                            ..Default::default()
                        };
                        match r.next() % 3 {
                            0 => im.crop = [0.1, 0.1, 0.5, 0.5],
                            1 => im.data = Rc::new(b"not a png".to_vec()),
                            _ => {}
                        }
                        grp.items.push(Item {
                            kind: IMAGE_ITEM,
                            image: Some(Rc::new(im)),
                            ..Default::default()
                        });
                    }
                    4 => {
                        let area = flatten(&path, 0.3);
                        let angle = r.float(-90.0, 90.0).round();
                        let (path, _) = hatch(&area, angle, r.float(1.0, 20.0));
                        grp.items.push(Item {
                            kind: STROKE_ITEM,
                            path,
                            color: "#008000".into(),
                            width: 0.5,
                            ..Default::default()
                        });
                        let spacing = r.float(3.0, 20.0);
                        let (path, _) = dots(&area, spacing, r.float(0.5, 2.0));
                        grp.items.push(Item {
                            kind: FILL_ITEM,
                            path,
                            color: "#800000".into(),
                            ..Default::default()
                        });
                    }
                    5 => {
                        let polys = flatten(&path, 0.3);
                        let pattern = [r.float(0.5, 9.0), r.float(0.5, 9.0), r.float(0.5, 9.0)];
                        let (path, _) = dash(&polys, &pattern);
                        grp.items.push(Item {
                            kind: STROKE_ITEM,
                            path,
                            color: "#0000FF".into(),
                            width: 1.5,
                            ..Default::default()
                        });
                    }
                    _ => {
                        let mut b = TextBox {
                            frame: geom::rotate(r.float(0.0, 360.0)),
                            ..Default::default()
                        };
                        b.w = r.float(20.0, 200.0);
                        b.h = r.float(20.0, 200.0);
                        b.margin = [2.0, 3.0, 4.0, 5.0];
                        b.v_align = r.one(&["top", "middle", "bottom"]).into();
                        b.background = r.one(&["", "#FFFF00"]).into();
                        b.bg_opacity = 0.4;
                        for _ in 0..1 + r.next() % 3 {
                            let mut p = TextPara {
                                align: r.one(&["left", "center", "right"]).into(),
                                ..Default::default()
                            };
                            p.runs.push(TextRun {
                                text: "x".into(),
                                ..Default::default()
                            });
                            for _ in 0..r.next() % 4 {
                                let text = r.one(&TEXTS).to_string();
                                let font = r.one(&FACES_USED).to_string();
                                let size = r.float(-5.0, 20.0);
                                let flags = r.next();
                                p.runs.push(TextRun {
                                    text,
                                    font,
                                    size,
                                    bold: flags & 1 != 0,
                                    italic: flags & 2 != 0,
                                    underline: flags & 4 != 0,
                                    strike: flags & 8 != 0,
                                    br: flags & 0x30 == 0,
                                    ..Default::default()
                                });
                            }
                            p.bullet = r.one(&["", "•"]).into();
                            p.line_spacing = r.float(-1.0, 2.0);
                            b.paras.push(p);
                        }
                        grp.items.extend(layout_text(&b).0);
                    }
                }
            }
            s.groups.push(grp);
        }
        let mut svg = Vec::new();
        write_svg(&mut svg, &s).unwrap();
        hashes[0].write(&svg);
        let (mut img, notes) = rasterise(&s, r.float(0.2, 3.0)).unwrap();
        hashes[1].write(notes.join("\n").as_bytes());
        hashes[1].write(&img.pix);
        let mut marks = Vec::new();
        for i in 0..1 + n % 30 {
            let (a, b) = (r.point(), r.point());
            let mut m = Mark {
                id: format!("s{i}"),
                box_: [a.x, a.y, b.x, b.y],
                ..Default::default()
            };
            m.rot = if i % 3 == 0 {
                r.float(-180.0, 180.0)
            } else {
                0.0
            };
            m.sites = vec![[b.x, a.y]];
            m.ends = vec![[b.y, a.x]];
            if i % 4 == 3 {
                m.path = vec![[a.x, a.y], [b.x, b.y], [a.y, b.x]];
            }
            marks.push(m);
        }
        let key = draw(
            &mut img,
            s.w,
            s.h,
            &marks,
            Overlay {
                ids: true,
                sites: n % 2 == 0,
                glue: n % 3 == 0,
            },
        );
        for k in key {
            hashes[2].write(format!("{} {}\n", k.n, k.id).as_bytes());
        }
        hashes[2].write(&png::encode(&img).unwrap());
    }
    assert_eq!(hashes.map(|h| format!("{:016x}", h.sum())), GO_HASHES);
}

/// A picture is cut to what differs from its paper, less a margin, and its
/// place is given in points; one of one colour is kept whole.
#[test]
fn a_picture_cut_to_its_content() {
    let mut img = gostd::image::Rgba::new(gostd::image::rect(0, 0, 100, 60));
    img.pix.fill(255);
    let whole = crop_region(img.clone(), CONTENT, 2.0);
    assert_eq!((whole.0.bounds().dx(), whole.0.bounds().dy()), (100, 60));
    for (x, y) in [(40, 30), (45, 35)] {
        img.pix[(y * 100 + x) * 4] = 0;
    }
    let (cut, region) = crop_region(img.clone(), CONTENT, 0.5);
    // A margin of 9 points is 5 pixels here.
    assert_eq!((cut.bounds().dx(), cut.bounds().dy()), (16, 16));
    let region: Vec<&str> = region.iter().map(|n| n.0.as_str()).collect();
    assert_eq!(region, ["70", "50", "32", "32"]);
    assert_eq!(cut.pix[(5 * 16 + 5) * 4], 0);
    let (same, none) = crop_region(img, "", 0.5);
    assert_eq!((same.bounds().dx(), none.len()), (100, 0));
}
