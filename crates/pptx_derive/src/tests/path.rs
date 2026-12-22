use super::*;

/// Formats v exactly.
fn exact(v: f64) -> String {
    format_float(v, 'g', -1, 64)
}

/// What is accepted starts with M, has the right number of finite points per
/// command, and survives format_path and a second parse unchanged.
#[test]
fn parse_path_round_trips() {
    for (s, want) in [
        ("M0 0 L10 10 Z", "M 0 0 L 10 10 Z"),
        ("m1,2 l3,4 h5 v-6 z", "M 1 2 L 4 6 L 9 6 L 9 0 Z"),
        (
            "M0 0 C1 2 3 4 5 6 Q7 8 9 10 Z M20 20 30 30 40 40",
            "M 0 0 C 1 2 3 4 5 6 Q 7 8 9 10 Z M 20 20 L 30 30 L 40 40",
        ),
        (
            "M1e3 -2.5e-2 l.5.5 H0 V0",
            "M 1000 -0.025 L 1000.5 0.475 L 0 0.475 L 0 0",
        ),
        ("M0 0H0-0", "M 0 0 L 0 0 L 0 0"),
        (
            "M0 0 L1 1 H2 V3 C4 4 5 5 6 6 Q7 7 8 8 Z m1 1 l1 1 h1 v1 c1 1 1 1 1 1 q1 1 1 1 z",
            "M 0 0 L 1 1 L 2 1 L 2 3 C 4 4 5 5 6 6 Q 7 7 8 8 Z M 1 1 L 2 2 L 3 2 L 3 3 C 4 4 4 4 4 4 Q 5 5 5 5 Z",
        ),
        (
            "M0,0 10,10 20,0 C1,2,3,4,5,6 7,8,9,10,11,12",
            "M 0 0 L 10 10 L 20 0 C 1 2 3 4 5 6 C 7 8 9 10 11 12",
        ),
    ] {
        let cmds = parse_path(s).unwrap();
        for c in &cmds {
            let n = match c.op {
                b'M' | b'L' => 1,
                b'C' => 3,
                b'Q' => 2,
                b'Z' => 0,
                op => panic!("{s}: command {op}"),
            };
            assert_eq!(c.pts.len(), n, "{s}");
        }
        let out = format_path(&cmds, &mut exact);
        assert_eq!(out, want, "{s}");
        assert_eq!(format_path(&parse_path(&out).unwrap(), &mut exact), out);
    }
}

#[test]
fn parse_path_refusals() {
    let e = "path is not in the SVG path subset (M L H V C Q Z)";
    for (s, want) in [
        ("", "empty path"),
        ("1 2", "\"1 2\": a path starts with M"),
        ("L1 2", "\"L1 2\": a path starts with M"),
        ("M0 0 Z 1", "number after Z at 7"),
        (
            "M0 0 S1 1 2 2",
            "smooth curves (S) are not in the subset; give the control points with C or Q",
        ),
        ("M0 0 B", "unknown command \"B\""),
        ("M0", "path ends where a number is expected"),
        ("M0 é", "expected a number at 3, found \"Ã\""),
        ("M0 -", "expected a number at 3, found \"-\""),
        ("M0 1e999", "bad number \"1e999\""),
        ("M1e308 0 l1e308 0", "coordinates overflow"),
    ] {
        let err = parse_path(s).unwrap_err();
        assert!(err.is(&err_path_syntax()), "{s}");
        assert_eq!(err.to_string(), format!("{e}: {want}"), "{s}");
    }
    assert!(
        parse_path("M0 0 A1 1 0 0 1 2 2")
            .unwrap_err()
            .to_string()
            .contains("arcs (A)")
    );
}

#[test]
fn custom_path() {
    let ps = |v: &[[&str; 2]]| v.iter().map(|p| p.map(String::from)).collect();
    let cmd = |op: &str, pts: &[[&str; 2]]| CustomCmd {
        op: op.into(),
        pts: ps(pts),
        ..Default::default()
    };
    let mut c = CustomGeom {
        paths: vec![CustomPath {
            w: "100".into(),
            h: "100".into(),
            cmds: vec![
                cmd("moveTo", &[["0", "0"]]),
                cmd("lnTo", &[["100", "0"]]),
                cmd("cubicBezTo", &[["100", "50"], ["50", "100"], ["0", "100"]]),
                cmd("quadBezTo", &[["0", "50"], ["0", "0"]]),
                cmd("close", &[]),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    let got = custom_path_svg(&c, 200.0, 50.0, 1.0, 2.0, &mut exact).unwrap();
    assert_eq!(got, "M 0 0 L 200 0 C 200 50 100 100 0 100 Q 0 50 0 0 Z");
    assert!(!c.path_uses_guides());
    c.paths[0].cmds.push(cmd("arcTo", &[]));
    assert!(
        custom_path_svg(&c, 200.0, 50.0, 1.0, 1.0, &mut exact)
            .unwrap_err()
            .is(&err_arc())
    );
}
