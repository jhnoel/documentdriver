use super::*;

/// Asserts a box, given in points.
fn box_eq(got: Xfrm, want: [f64; 5], fh: bool, fv: bool) {
    let g = [got.x / PT, got.y / PT, got.w / PT, got.h / PT, got.rot];
    assert!(
        g.iter().zip(want).all(|(a, b)| near(*a, b)) && (got.flip_h, got.flip_v) == (fh, fv),
        "{g:?} {got:?}, want {want:?}"
    );
}

/// A group of the given frame whose child space is at the origin.
fn group(xfrm: Xfrm, ch_w: f64, ch_h: f64) -> GroupXfrm {
    GroupXfrm {
        xfrm,
        ch_w: ch_w * PT,
        ch_h: ch_h * PT,
        ..Default::default()
    }
}

#[test]
fn place_top_level() {
    let mut x = xf(100.0, 50.0, 40.0, 20.0);
    (x.rot, x.flip_h) = (30.0, true);
    let p = place(x, root()).unwrap();
    box_eq(p.box_, [100.0, 50.0, 40.0, 20.0, 30.0], true, false);
    // The local origin of a flipped shape maps to its right edge before
    // rotation: centre (120, 60) plus R(30) * (20, -10).
    let (s, c) = 30f64.to_radians().sin_cos();
    assert!(pt_near(
        p.m.apply(Pt::default()),
        120.0 + 20.0 * c + 10.0 * s,
        60.0 + 20.0 * s - 10.0 * c
    ));
}

#[test]
fn place_in_groups() {
    // Child space 0..400 x 0..200 shown at 500,300 at half size.
    let mut g = group(xf(500.0, 300.0, 200.0, 100.0), 400.0, 200.0);
    let p = place(xf(100.0, 50.0, 100.0, 100.0), root().child(g).unwrap()).unwrap();
    box_eq(p.box_, [550.0, 325.0, 50.0, 50.0, 0.0], false, false);
    // The child at the left of child space lands at the right, flipped.
    g.xfrm.flip_h = true;
    let cp = root().child(g).unwrap();
    let mut c = xf(0.0, 0.0, 100.0, 100.0);
    box_eq(
        place(c, cp).unwrap().box_,
        [650.0, 300.0, 50.0, 50.0, 0.0],
        true,
        false,
    );
    // A child flipped itself is unflipped on the slide.
    c.flip_h = true;
    box_eq(
        place(c, cp).unwrap().box_,
        [650.0, 300.0, 50.0, 50.0, 0.0],
        false,
        false,
    );
    // Group at 100,300 100x50 rotated 90 with identity child space.
    let mut g = group(xf(100.0, 300.0, 100.0, 50.0), 100.0, 50.0);
    (g.ch_x, g.ch_y, g.xfrm.rot) = (100.0 * PT, 300.0 * PT, 90.0);
    let cp = root().child(g).unwrap();
    let mut c = xf(100.0, 300.0, 50.0, 50.0);
    box_eq(
        place(c, cp).unwrap().box_,
        [125.0, 275.0, 50.0, 50.0, 90.0],
        false,
        false,
    );
    // Rotations add through groups.
    c.rot = 45.0;
    assert!(near(place(c, cp).unwrap().box_.rot, 135.0));
}

#[test]
fn place_nested() {
    // Each level maps x -> 10 + 2x, so 0 -> 10 -> 30 -> 70; size 10 -> 80.
    let mut parent = root();
    for _ in 0..3 {
        parent = parent
            .child(group(xf(10.0, 10.0, 200.0, 200.0), 100.0, 100.0))
            .unwrap();
    }
    box_eq(
        place(xf(0.0, 0.0, 10.0, 10.0), parent).unwrap().box_,
        [70.0, 70.0, 80.0, 80.0, 0.0],
        false,
        false,
    );
}

#[test]
fn place_skew() {
    let cp = root()
        .child(group(xf(0.0, 0.0, 200.0, 100.0), 100.0, 100.0))
        .unwrap();
    let mut c = xf(10.0, 10.0, 50.0, 50.0);
    c.rot = 30.0;
    assert!(place(c, cp).unwrap_err().is(&err_skew()));
    // A right-angle rotation stays a rectangle with exchanged scales: centre
    // (35,35) -> (70,35); local x axis (width 50) runs down at scale 1, local
    // y axis (height 50) runs left at scale 2.
    c.rot = 90.0;
    box_eq(
        place(c, cp).unwrap().box_,
        [45.0, -15.0, 50.0, 100.0, 90.0],
        false,
        false,
    );
    // A tiny skew (whole-EMU rounding) is accepted and reported.
    let g = GroupXfrm {
        xfrm: Xfrm {
            w: 1000001.0,
            h: 1000000.0,
            ..Default::default()
        },
        ch_w: 1000000.0,
        ch_h: 1000000.0,
        ..Default::default()
    };
    let c = Xfrm {
        w: 500000.0,
        h: 500000.0,
        rot: 30.0,
        ..Default::default()
    };
    let skew = place(c, root().child(g).unwrap()).unwrap().skew;
    assert!(skew > 0.0 && skew <= 1e-3, "{skew}");
}

#[test]
fn degenerate_group() {
    let err = root()
        .child(group(xf(0.0, 0.0, 10.0, 10.0), 0.0, 0.0))
        .unwrap_err();
    assert!(err.is(&err_degenerate_group()));
    // The slide's own spTree frame is all zeros: scale 1.
    root().child(GroupXfrm::default()).unwrap();
}

#[test]
fn unplace_round_trip() {
    let turned = |mut x: Xfrm, rot, flip_h, flip_v| {
        (x.rot, x.flip_h, x.flip_v) = (rot, flip_h, flip_v);
        x
    };
    let mut g1 = group(
        turned(xf(100.0, 300.0, 100.0, 50.0), 90.0, true, false),
        100.0,
        50.0,
    );
    (g1.ch_x, g1.ch_y) = (7.0 * PT, 3.0 * PT);
    let groups = [
        group(xf(500.0, 300.0, 200.0, 100.0), 400.0, 200.0),
        g1,
        group(
            turned(xf(10.0, 20.0, 300.0, 300.0), 33.0, false, true),
            150.0,
            150.0,
        ),
    ];
    let children = [
        xf(10.0, 20.0, 30.0, 40.0),
        turned(xf(5.0, 6.0, 70.0, 20.0), 17.0, true, false),
        turned(xf(50.0, 60.0, 10.0, 90.0), 270.0, false, true),
    ];
    for g in groups {
        let cp = root().child(g).unwrap();
        for c in children {
            let p = place(c, cp).unwrap();
            let back = unplace(p.box_, cp).unwrap();
            // The same slide-space result is what matters; the stored
            // encoding may trade a flip pair for a half turn.
            let again = place(back, cp).unwrap();
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                let a = again.m.apply(Pt {
                    x: x * back.w,
                    y: y * back.h,
                });
                let b = p.m.apply(Pt {
                    x: x * c.w,
                    y: y * c.h,
                });
                assert!(
                    (a.x - b.x).hypot(a.y - b.y) <= 1e-3,
                    "{g:?} {c:?}: {a:?}, want {b:?}"
                );
            }
        }
    }
}

#[test]
fn unplace_inexpressible() {
    let cp = root()
        .child(group(xf(0.0, 0.0, 200.0, 100.0), 100.0, 100.0))
        .unwrap();
    let mut want = xf(10.0, 10.0, 50.0, 50.0);
    want.rot = 30.0;
    assert!(unplace(want, cp).unwrap_err().is(&err_inexpressible()));
    // Unrotated boxes are fine under any scale.
    want.rot = 0.0;
    box_eq(
        unplace(want, cp).unwrap(),
        [5.0, 10.0, 25.0, 50.0, 0.0],
        false,
        false,
    );
}
