use super::*;

/// Checks the fact connector_xfrm rests on: every tabulated connector path
/// starts at the local top-left and ends at the local bottom-right, whatever
/// its adjust values.
#[test]
fn paths_run_corner_to_corner() {
    let ps: Vec<&str> = PRESET_TABLE
        .iter()
        .filter(|(_, d)| !d.paths.is_empty())
        .map(|(n, _)| *n)
        .collect();
    assert!(ps.len() >= 10, "only {} connector presets", ps.len());
    for prst in ps {
        assert!(is_connector_preset(prst));
        let g = connector_geom(prst, &[], 3000.0, 2000.0, identity()).unwrap();
        assert_eq!(
            (g.from, g.to),
            (
                Pt { x: 0.0, y: 0.0 },
                Pt {
                    x: 3000.0,
                    y: 2000.0
                }
            ),
            "{prst}"
        );
    }
}

/// The slide and some groups to put connectors in.
fn test_parents() -> Vec<(&'static str, Parent)> {
    let child = |p: Parent, xfrm: Xfrm, ch: [f64; 4]| {
        p.child(GroupXfrm {
            xfrm,
            ch_x: ch[0],
            ch_y: ch[1],
            ch_w: ch[2],
            ch_h: ch[3],
        })
        .unwrap()
    };
    let b = |x, y, w, h, rot, flip_h, flip_v| Xfrm {
        x,
        y,
        w,
        h,
        rot,
        flip_h,
        flip_v,
    };
    let rot90 = child(
        root(),
        b(500.0, 500.0, 1000.0, 1000.0, 90.0, false, false),
        [7.0, 3.0, 1000.0, 1000.0],
    );
    vec![
        ("slide", root()),
        (
            "flipped",
            child(
                root(),
                b(100.0, 50.0, 2000.0, 1000.0, 0.0, true, false),
                [0.0, 0.0, 4000.0, 2000.0],
            ),
        ),
        ("rotated 90", rot90),
        (
            "rotated 33",
            child(
                root(),
                b(10.0, 20.0, 3000.0, 1000.0, 33.0, false, true),
                [0.0, 0.0, 1500.0, 1500.0],
            ),
        ),
        (
            "nested",
            child(
                rot90,
                b(0.0, 0.0, 500.0, 500.0, 180.0, true, false),
                [0.0, 0.0, 500.0, 500.0],
            ),
        ),
    ]
}

#[test]
fn xfrm_round_trip() {
    let mut seed = 1u64;
    let mut coord = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64 * 1e6 - 5e5
    };
    let cases = [
        ("straightConnector1", ""),
        ("bentConnector3", "h"),
        ("bentConnector3", "v"),
        ("curvedConnector3", ""),
    ];
    for (name, p) in test_parents() {
        for _ in 0..200 {
            let (from, to) = (
                Pt {
                    x: coord(),
                    y: coord(),
                },
                Pt {
                    x: coord(),
                    y: coord(),
                },
            );
            for (prst, first) in cases {
                let x = connector_xfrm(from, to, first, None, p).unwrap();
                let g = connector_geom(prst, &[], x.w, x.h, x.matrix().then(p.m)).unwrap();
                let off = |a: Pt, b: Pt| (a.x - b.x).hypot(a.y - b.y);
                assert!(
                    off(g.from, from) <= 1e-6 && off(g.to, to) <= 1e-6,
                    "{name} {prst}: {g:?}, {from:?} {to:?}"
                );
                assert!(
                    first.is_empty() || g.first == first,
                    "{name} {prst}: first {}, want {first}",
                    g.first
                );
                assert!(
                    !first.is_empty() || x.rot == 0.0,
                    "{name}: new straight connector rotated {}",
                    x.rot
                );
            }
        }
    }
}

#[test]
fn xfrm_keeps_expressible_encoding() {
    // A connector stored rotated by 180 with both flips: endpoints in the
    // same quadrant keep that encoding.
    let cur = Xfrm {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 500.0,
        rot: 180.0,
        flip_h: true,
        flip_v: true,
    };
    let g = connector_geom("straightConnector1", &[], cur.w, cur.h, cur.matrix()).unwrap();
    let to = Pt {
        x: g.to.x + 300.0,
        y: g.to.y + 100.0,
    };
    let x = connector_xfrm(g.from, to, "", Some(&cur), root()).unwrap();
    assert!(
        x.rot == 180.0 && x.flip_h && x.flip_v && near(x.w, 1300.0) && near(x.h, 600.0),
        "{x:?}"
    );
    // Endpoints that would need other flips fall back to rotation 0, with
    // the flips they need.
    let x = connector_xfrm(
        to,
        Pt {
            x: to.x + 10.0,
            y: to.y - 10.0,
        },
        "",
        Some(&cur),
        root(),
    )
    .unwrap();
    assert!(x.rot == 0.0 && !x.flip_h && x.flip_v, "{x:?}");
    // An elbow whose first segment changes falls back to 90 degrees.
    let elbow = Xfrm {
        w: 1000.0,
        h: 500.0,
        ..Default::default()
    };
    let x = connector_xfrm(
        Pt::default(),
        Pt {
            x: 1000.0,
            y: 500.0,
        },
        "v",
        Some(&elbow),
        root(),
    )
    .unwrap();
    assert_eq!(x.rot, 90.0);
}

#[test]
fn xfrm_singular() {
    let p = Parent {
        m: geom::Affine::default(),
        flip_h: false,
        flip_v: false,
    };
    let err = connector_xfrm(Pt::default(), Pt { x: 1.0, y: 1.0 }, "", None, p).unwrap_err();
    assert!(err.is(&err_inexpressible()));
}

/// A connector on the slide.
fn conn_of(prst: &str, adj: &[Adjust], x: Xfrm) -> Connector {
    connector_geom(prst, adj, x.w, x.h, place(x, root()).unwrap().m).unwrap()
}

#[test]
fn straight() {
    let mut x = xf(200.0, 100.0, 100.0, 50.0);
    let c = conn_of("straightConnector1", &[], x);
    assert!(pt_near(c.from, 200.0, 100.0) && pt_near(c.to, 300.0, 150.0) && c.first.is_empty());
    x.flip_v = true;
    let c = conn_of("straightConnector1", &[], x);
    assert!(pt_near(c.from, 200.0, 150.0) && pt_near(c.to, 300.0, 100.0));
    (x.flip_v, x.flip_h) = (false, true);
    let c = conn_of("line", &[], x);
    assert!(pt_near(c.from, 300.0, 100.0) && pt_near(c.to, 200.0, 150.0));
}

#[test]
fn elbow() {
    let c = conn_of(
        "bentConnector3",
        &adj("adj1", "val 25000"),
        xf(150.0, 150.0, 150.0, 100.0),
    );
    assert!(
        c.first == "h" && c.elbows.len() == 2 && pt_near(c.to, 300.0, 250.0),
        "{c:?}"
    );
    assert!(
        pt_near(c.elbows[0], 187.5, 150.0) && pt_near(c.elbows[1], 187.5, 250.0),
        "{c:?}"
    );
    // Rotated 90: the first segment runs down.
    let mut x = xf(375.0, 125.0, 100.0, 50.0);
    x.rot = 90.0;
    let c = conn_of("bentConnector2", &[], x);
    assert!(c.first == "v" && pt_near(c.from, 450.0, 100.0), "{c:?}");
    assert!(
        pt_near(c.elbows[0], 450.0, 200.0) && pt_near(c.to, 400.0, 200.0),
        "{c:?}"
    );
    // connectors.pptx (LibreOffice sd/qa) id 6: rot 270, flipV, glued at
    // the top centre of a rectangle at (2555742, 1836736) 720000 square.
    let c6 = Xfrm {
        x: 1708787.0,
        y: 629780.0,
        w: 840410.0,
        h: 1573501.0,
        rot: 270.0,
        flip_h: false,
        flip_v: true,
    };
    let g = conn_of("bentConnector2", &[], c6);
    assert!(
        near(g.from.x, 2555742.0 + 360000.0 + 0.5)
            && near(g.from.y, 1836736.0 - 0.5)
            && g.first == "v",
        "{g:?}"
    );
    // bentConnector4 and 5 have three and four elbows.
    let x = xf(0.0, 0.0, 100.0, 100.0);
    assert_eq!(conn_of("bentConnector4", &[], x).elbows.len(), 3);
    assert_eq!(conn_of("bentConnector5", &[], x).elbows.len(), 4);
}

#[test]
fn curved() {
    let c = conn_of(
        "curvedConnector3",
        &adj("adj1", "val 30000"),
        xf(0.0, 0.0, 100.0, 40.0),
    );
    assert!(
        pt_near(c.from, 0.0, 0.0) && pt_near(c.to, 100.0, 40.0),
        "{c:?}"
    );
    assert!(
        !c.curve.is_empty() && c.first.is_empty() && c.elbows.is_empty(),
        "{c:?}"
    );
    assert!(
        connector_geom("rect", &[], 1.0, 1.0, identity())
            .unwrap_err()
            .is(&err_not_connector())
    );
}
