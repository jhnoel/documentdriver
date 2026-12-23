use crate::*;
use geom::{Affine, GeomBox, Pt};
use gostd::math::{cos, sin};
use gostd::rand::Rand;
use std::f64::consts::PI;

/// A transform of the first seven cells.
fn tr(c: [f64; 7], flip_x: bool, flip_y: bool) -> Transform {
    let [pin_x, pin_y, width, height, loc_pin_x, loc_pin_y, angle] = c;
    Transform {
        pin_x,
        pin_y,
        width,
        height,
        loc_pin_x,
        loc_pin_y,
        angle,
        flip_x,
        flip_y,
    }
}

/// A box of position, size, rotation and vertical flip.
fn bx(c: [f64; 5], flip_v: bool) -> GeomBox {
    let [x, y, w, h, rot] = c;
    GeomBox {
        x,
        y,
        w,
        h,
        rot,
        flip_v,
        ..Default::default()
    }
}

/// The distance between two angles, modulo `turn`.
fn turned(a: f64, b: f64, turn: f64) -> f64 {
    let d = (a - b).abs() % turn;
    d.min(turn - d)
}

/// Asserts that two boxes are the same to `tol`.
fn same_box(name: &str, got: GeomBox, want: GeomBox, tol: f64) {
    let near = |a: f64, b: f64| (a - b).abs() <= tol;
    assert!(
        near(got.x, want.x)
            && near(got.y, want.y)
            && near(got.w, want.w)
            && near(got.h, want.h)
            && turned(got.rot, want.rot, 360.0) <= tol,
        "{name}: {got:?}, want {want:?}"
    );
    assert_eq!(
        (got.flip_h, got.flip_v),
        (want.flip_h, want.flip_v),
        "{name}"
    );
}

/// Asserts that two transforms are the same to 1e-9.
fn same_transform(name: &str, got: &Transform, want: &Transform) {
    for (a, b) in [
        (got.pin_x, want.pin_x),
        (got.pin_y, want.pin_y),
        (got.width, want.width),
        (got.height, want.height),
        (got.loc_pin_x, want.loc_pin_x),
        (got.loc_pin_y, want.loc_pin_y),
    ] {
        assert!((a - b).abs() <= 1e-9, "{name}: {got:?}, want {want:?}");
    }
    assert!(
        turned(got.angle, want.angle, 2.0 * PI) <= 1e-9,
        "{name}: {got:?}, want {want:?}"
    );
    assert_eq!(
        (got.flip_x, got.flip_y),
        (want.flip_x, want.flip_y),
        "{name}"
    );
}

/// Transforms with their view boxes on a page 11 inches high, both ways.
#[test]
fn boxes() {
    let group = page().child(&tr([4.0, 5.0, 2.0, 2.0, 1.0, 1.0, 0.0], false, false));
    let flipped = page().child(&tr([6.0, 5.0, 1.0, 1.0, 0.5, 0.5, 0.0], false, true));
    let turned_group = group.child(&tr(
        [1.5, 1.5, 1.0, 1.0, 0.5, 0.5, 0.5235987755987756],
        false,
        false,
    ));
    let row = |angle, flip_x| tr([2.0, 9.0, 1.0, 0.5, 0.5, 0.25, angle], flip_x, false);
    let flip_h = GeomBox {
        flip_h: true,
        ..bx([108.0, 126.0, 72.0, 36.0, 0.0], false)
    };
    for (name, f, t, want) in [
        (
            "plain",
            page(),
            row(0.0, false),
            bx([108.0, 126.0, 72.0, 36.0, 0.0], false),
        ),
        (
            "quarter turn",
            page(),
            row(PI / 2.0, false),
            bx([108.0, 126.0, 72.0, 36.0, 270.0], false),
        ),
        (
            "negative angle",
            page(),
            row(-0.5235987755982988, false),
            bx([108.0, 126.0, 72.0, 36.0, 30.0], false),
        ),
        ("flip x", page(), row(0.0, true), flip_h),
        (
            "corner pin",
            page(),
            tr([2.0, 9.0, 1.0, 0.5, 0.0, 0.0, PI / 2.0], false, false),
            bx([90.0, 90.0, 72.0, 36.0, 270.0], false),
        ),
        (
            "in a group",
            group,
            tr([0.5, 0.5, 1.0, 1.0, 0.5, 0.5, 0.0], false, false),
            bx([216.0, 432.0, 72.0, 72.0, 0.0], false),
        ),
        (
            "in a flipped group",
            flipped,
            tr([0.5, 0.25, 0.5, 0.5, 0.25, 0.25, 0.0], false, false),
            bx([414.0, 396.0, 36.0, 36.0, 0.0], true),
        ),
        (
            "in a turned group",
            turned_group,
            tr([0.5, 0.5, 0.5, 0.5, 0.25, 0.25, 0.0], false, false),
            bx([306.0, 378.0, 36.0, 36.0, 330.0], false),
        ),
    ] {
        let got = box_(f, &t, 11.0).unwrap();
        same_box(name, got, want, 1e-6);
        let back = unplace(f, got, 11.0, t.loc_pin_x / t.width, t.loc_pin_y / t.height).unwrap();
        same_transform(name, &back, &t);
    }
    assert_eq!(point(page(), 1.0, 10.0, 11.0), Pt { x: 72.0, y: 72.0 });
    assert_eq!(point(group, 0.0, 0.0, 11.0), Pt { x: 216.0, y: 504.0 });
    assert_eq!(
        site(page(), &row(0.0, false), 0.5, 0.5, 11.0),
        Pt { x: 144.0, y: 126.0 }
    );
}

/// Frames that cannot hold a box without skew, and values not finite.
#[test]
fn skew() {
    let sheared = Frame {
        m: Affine {
            a: 1.0,
            c: 0.3,
            d: 1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let t = tr([1.0, 1.0, 2.0, 2.0, 1.0, 1.0, PI / 4.0], false, false);
    assert!(box_(sheared, &t, 11.0).unwrap_err().is(&geom::err_skew()));
    let want = bx([10.0, 10.0, 50.0, 50.0, 30.0], false);
    let stretched = Frame {
        m: geom::scale(2.0, 1.0),
        ..Default::default()
    };
    let nan = GeomBox {
        x: f64::NAN,
        ..want
    };
    for (f, b) in [(stretched, want), (Frame::default(), want), (page(), nan)] {
        assert!(
            unplace(f, b, 11.0, 0.5, 0.5)
                .unwrap_err()
                .is(&geom::err_skew())
        );
    }
}

/// A random transform.
fn random_transform(r: &mut Rand) -> Transform {
    let w = 0.1 + 2.9 * r.float64();
    let h = 0.1 + 2.9 * r.float64();
    let cells = [
        -5.0 + 20.0 * r.float64(),
        -5.0 + 20.0 * r.float64(),
        w,
        h,
        r.float64() * w,
        r.float64() * h,
        -PI + 2.0 * PI * r.float64(),
    ];
    tr(cells, r.float64() < 0.5, r.float64() < 0.5)
}

/// Random transforms nested 1 to 4 deep: the box's corners are where the
/// stored formula puts them, and unplace gives the transform back.
#[test]
fn random_boxes() {
    let mut r = Rand::new_pcg(1, 2);
    for i in 0..5000 {
        let depth = 1 + r.int_n(4) as usize;
        let chain: Vec<Transform> = (0..depth).map(|_| random_transform(&mut r)).collect();
        let shape = &chain[depth - 1];
        let f = chain[..depth - 1].iter().fold(page(), |f, g| f.child(g));
        let b = box_(f, shape, 11.0).unwrap();
        for (x, y) in [
            (0.0, 0.0),
            (shape.width, 0.0),
            (0.0, shape.height),
            (shape.width, shape.height),
        ] {
            let got = b.matrix().apply(Pt {
                x: 72.0 * x,
                y: 72.0 * y,
            });
            let (mut x, mut y) = (x, shape.height - y);
            for t in chain.iter().rev() {
                let dx = (x - t.loc_pin_x) * if t.flip_x { -1.0 } else { 1.0 };
                let dy = (y - t.loc_pin_y) * if t.flip_y { -1.0 } else { 1.0 };
                let (s, c) = (sin(t.angle), cos(t.angle));
                (x, y) = (t.pin_x + c * dx - s * dy, t.pin_y + s * dx + c * dy);
            }
            assert!(
                (got.x - 72.0 * x).abs() <= 1e-6 && (got.y - 72.0 * (11.0 - y)).abs() <= 1e-6,
                "case {i}: {chain:?}"
            );
        }
        let back = unplace(
            f,
            b,
            11.0,
            shape.loc_pin_x / shape.width,
            shape.loc_pin_y / shape.height,
        )
        .unwrap();
        same_transform(&format!("case {i}"), &back, shape);
    }
}

/// text_box inverts text_cells_for on random shapes in random groups.
#[test]
fn random_text_boxes() {
    let mut r = Rand::new_pcg(3, 4);
    for i in 0..5000 {
        let t = random_transform(&mut r);
        let f = if i % 3 == 0 {
            page().child(&random_transform(&mut r))
        } else {
            page()
        };
        let rot = geom::norm_deg(-360.0 + 720.0 * r.float64());
        let want = bx(
            [
                -100.0 + 800.0 * r.float64(),
                -100.0 + 1000.0 * r.float64(),
                1.0 + 299.0 * r.float64(),
                1.0 + 99.0 * r.float64(),
                rot,
            ],
            false,
        );
        let c = text_cells_for(want, &t, f, 11.0).unwrap();
        same_box(&format!("case {i}"), text_box(c, &t, f, 11.0), want, 1e-6);
    }
}

/// The default text block is the shape's box, and an empty box or one
/// that is not a number is refused.
#[test]
fn text_box_limits() {
    let t = tr([2.0, 9.5, 2.0, 1.0, 1.0, 0.5, 0.0], false, false);
    same_box(
        "default",
        text_box(default_text(&t), &t, page(), 11.0),
        bx([72.0, 72.0, 144.0, 72.0, 0.0], false),
        1e-9,
    );
    for w in [0.0, f64::NAN, f64::INFINITY] {
        assert!(
            text_cells_for(bx([0.0, 0.0, w, 1.0, 0.0], false), &t, page(), 11.0)
                .unwrap_err()
                .is(&err_text_box())
        );
    }
}
