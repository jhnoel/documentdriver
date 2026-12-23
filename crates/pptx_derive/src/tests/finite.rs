use super::*;

/// A custom geometry with one guide, one site and one path point.
fn custom(gd: &str, site: [&str; 3], pt: [&str; 2]) -> CustomGeom {
    CustomGeom {
        gd: adj("g", gd),
        cxn: vec![site.map(String::from)],
        paths: vec![CustomPath {
            cmds: vec![CustomCmd {
                op: "moveTo".into(),
                pts: vec![pt.map(String::from)],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn place_wants_finite_numbers() {
    let g = GroupXfrm {
        xfrm: Xfrm {
            w: 9e18,
            h: 9e18,
            ..Default::default()
        },
        ch_w: 1.0,
        ch_h: 1.0,
        ..Default::default()
    };
    let mut p = root();
    for n in 1..=20 {
        p = p.child(g).unwrap();
        match place(xf(1.0, 1.0, 1.0, 1.0), p) {
            Ok(_) => assert!(n < 17, "level {n} is placed"),
            Err(err) => {
                assert!(n >= 17, "level {n}: {err}");
                assert_eq!(err.to_string(), "transform is not finite");
            }
        }
    }
}

#[test]
fn guides_and_points_are_finite() {
    let at = ["0", "1", "2"];
    let shown = |c: &CustomGeom, kx: f64| {
        custom_paths(c, 10.0, 10.0, kx, 1.0, &mut format_num).map(|p| p[0].d.clone())
    };
    assert_eq!(
        shown(&custom("val 1", at, ["g", "2"]), 1.0).unwrap(),
        "M 1 2"
    );
    for (gd, pt, kx, want) in [
        (
            "*/ 1e308 1e308 1",
            ["1", "2"],
            1.0,
            "guide g: \"*/ 1e308 1e308 1\": result is not finite",
        ),
        ("val inf", ["1", "2"], 1.0, "guide g: unknown guide \"inf\""),
        ("val 1", ["nan", "2"], 1.0, "unknown guide \"nan\""),
        (
            "val 1",
            ["1e308", "2"],
            100.0,
            "path 0: point is not finite",
        ),
    ] {
        let err = shown(&custom(gd, at, pt), kx).unwrap_err();
        assert_eq!(err.to_string(), want);
    }
    let big = geom::scale(1e10, 1.0);
    for (site, want) in [
        (["0", "inf", "2"], "site 0: unknown guide \"inf\""),
        (["nan", "1", "2"], "site 0: unknown guide \"nan\""),
        (["0", "1e308", "2"], "site 0: point is not finite"),
    ] {
        let err = custom_sites(&custom("val 1", site, ["1", "2"]), 10.0, 10.0, big).unwrap_err();
        assert_eq!(err.to_string(), want);
    }
    let c = custom("val 1", ["0", "9000000000000000000", "2"], ["1", "2"]);
    assert_eq!(
        show_custom(&c, 1e300, 1.0).unwrap_err().to_string(),
        "site 0: coordinate \"9000000000000000000\" is not finite"
    );
    let a = adj("adj1", "val 1e306");
    assert_eq!(
        connector_geom("bentConnector3", &a, 10.0, 10.0, big)
            .unwrap_err()
            .to_string(),
        "bentConnector3: point is not finite"
    );
}
