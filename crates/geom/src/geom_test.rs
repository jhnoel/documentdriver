use crate::*;

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// The two-decimal view form.
#[test]
#[allow(clippy::approx_constant)]
fn format_num_rows() {
    for (f, want) in [
        (0.0, "0"),
        (-0.001, "0"),
        (1.5, "1.5"),
        (2.005, "2"),
        (72.0, "72"),
        (-3.14159, "-3.14"),
        (0.126, "0.13"),
        (100.0, "100"),
    ] {
        assert_eq!(format_num(f), want);
    }
}

/// Right angles give exact values.
#[test]
fn sin_cos_deg_exact() {
    for (deg, want) in [
        (0.0, (0.0, 1.0)),
        (90.0, (1.0, 0.0)),
        (180.0, (0.0, -1.0)),
        (270.0, (-1.0, 0.0)),
        (-90.0, (-1.0, 0.0)),
        (450.0, (1.0, 0.0)),
    ] {
        assert_eq!(sin_cos_deg(deg), want, "{deg}");
    }
}

/// GeomBox::matrix then decompose is the identity on boxes (rotation
/// normalised to [0, 360)).
#[test]
fn decompose_round_trip() {
    let mut s = 1u64;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..2000 {
        let b = GeomBox {
            x: rnd() * 1000.0 - 500.0,
            y: rnd() * 1000.0 - 500.0,
            w: rnd() * 300.0 + 1.0,
            h: rnd() * 300.0 + 1.0,
            rot: norm_deg(rnd() * 720.0),
            flip_h: rnd() < 0.5,
            flip_v: rnd() < 0.5,
        };
        let (got, skew) = decompose(b.matrix(), b.w, b.h, b.flip_v, 1e-6).unwrap();
        assert!(skew <= 1e-6);
        let turn = (got.rot - b.rot).abs();
        assert!(
            (got.flip_h, got.flip_v) == (b.flip_h, b.flip_v)
                && near(got.x, b.x, 1e-6)
                && near(got.y, b.y, 1e-6)
                && near(got.w, b.w, 1e-6)
                && near(got.h, b.h, 1e-6)
                && turn.min(360.0 - turn) <= 1e-6,
            "{b:?} gives {got:?}"
        );
    }
}

/// A sheared map is refused beyond the tolerance and accepted within it.
#[test]
fn decompose_skew() {
    let shear = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.1,
        d: 1.0,
        ..Affine::default()
    };
    let err = decompose(shear, 10.0, 10.0, false, 0.5).unwrap_err();
    assert!(err.is(&err_skew()));
    assert_eq!(
        err.to_string(),
        "transform is not expressible as box, rotation and flips (skew): axes 5.71 degrees from perpendicular"
    );
    assert!(decompose(shear, 10.0, 10.0, false, 2.0).is_ok());
}

/// m.then(inverse) is the identity and a singular map is refused.
#[test]
fn invert() {
    let m = rotate(30.0)
        .then(scale(2.0, 3.0))
        .then(translate(5.0, -7.0));
    let p = m.then(m.invert().unwrap()).apply(Pt { x: 3.0, y: 4.0 });
    assert!(near(p.x, 3.0, 1e-9) && near(p.y, 4.0, 1e-9), "{p:?}");
    assert!(scale(0.0, 1.0).invert().is_none());
    assert_eq!(m.then(identity()), m);
}
