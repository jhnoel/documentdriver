use crate::side;
use geom::{GeomBox, Pt};

/// The middle of each edge of a box is on the side it faces, whatever the
/// box's rotation and flips, and some points are on no side.
#[test]
fn sides() {
    let names = ["top", "right", "bottom", "left"];
    for (flip_h, flip_v) in [(false, false), (true, false), (false, true), (true, true)] {
        for rot in [
            0, 10, 44, 45, 46, 90, 134, 135, 136, 180, 225, 269, 270, 315, 316, 350, 360,
        ] {
            let b = GeomBox {
                x: 100.0,
                y: 50.0,
                w: 80.0,
                h: 30.0,
                rot: f64::from(rot),
                flip_h,
                flip_v,
            };
            let mut seen = std::collections::BTreeSet::new();
            for (x, y) in [(40.0, 0.0), (80.0, 15.0), (40.0, 30.0), (0.0, 15.0)] {
                let at = b.matrix().apply(Pt { x, y });
                // The bearing of the edge from the centre, clockwise from up.
                let bearing = (at.x - 140.0).atan2(65.0 - at.y).to_degrees();
                let turns = ((bearing - 45.0) / 90.0 - 1e-6).ceil() as i64;
                let (got, off) = side(&b, at).unwrap();
                assert_eq!(got, names[turns.rem_euclid(4) as usize], "{b:?} {x} {y}");
                assert!(off < 1e-9, "{b:?} {x} {y}: {off}");
                seen.insert(got);
            }
            assert_eq!(seen.len(), 4, "{b:?}");
        }
    }
    let sized = |w: f64, h: f64| GeomBox {
        w,
        h,
        ..Default::default()
    };
    for (x, y, want) in [
        (40.0, 20.0, None),
        (45.0, 20.0, None),
        (0.0, 0.0, None),
        (80.0, 40.0, None),
        (60.0, 20.0, Some(("right", 20.0))),
        (10.0, 0.0, Some(("top", 30.0))),
        (40.0, 45.0, Some(("bottom", 5.0))),
        (-10.0, 20.0, Some(("left", 10.0))),
    ] {
        let got = side(&sized(80.0, 40.0), Pt { x, y });
        assert_eq!(got.map(|g| g.0), want.map(|w| w.0), "{x} {y}");
        if let (Some(got), Some(want)) = (got, want) {
            assert!((got.1 - want.1).abs() < 1e-9, "{x} {y}: {}", got.1);
        }
    }
    for (w, h) in [
        (80.0, 0.0),
        (0.0, 40.0),
        (0.0, 0.0),
        (f64::NAN, 1.0),
        (f64::INFINITY, 1.0),
    ] {
        assert_eq!(side(&sized(w, h), Pt { x: 1.0, y: 1.0 }), None, "{w} {h}");
    }
}
