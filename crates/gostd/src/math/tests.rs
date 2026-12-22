//! The wanted bits are what Go 1.27 returns on amd64.
use super::*;

/// Asserts that `got` has the bits `want`.
fn same(name: &str, x: u64, got: f64, want: u64) {
    assert_eq!(
        got.to_bits(),
        want,
        "{name} of {:e}: {got:e}",
        f64::from_bits(x)
    );
}

#[test]
fn trigonometry() {
    for v in TRIG {
        let x = f64::from_bits(v[0]);
        same("sin", v[0], sin(x), v[1]);
        same("cos", v[0], cos(x), v[2]);
        same("tan", v[0], tan(x), v[3]);
        same("atan", v[0], atan(x), v[4]);
        assert_eq!(sincos(x), (sin(x), cos(x)));
    }
    for v in ARC {
        same("asin", v[0], asin(f64::from_bits(v[0])), v[1]);
        same("acos", v[0], acos(f64::from_bits(v[0])), v[2]);
    }
    assert!(sin(f64::INFINITY).is_nan() && cos(f64::NAN).is_nan() && tan(f64::INFINITY).is_nan());
    assert!(asin(1.5).is_nan() && acos(-1.5).is_nan() && atan2(f64::NAN, 1.0).is_nan());
}

#[test]
fn pairs() {
    for v in PAIRS {
        let (x, y) = (f64::from_bits(v[0]), f64::from_bits(v[1]));
        same("atan2", v[0], atan2(x, y), v[2]);
        same("hypot", v[0], hypot(x, y), v[3]);
    }
    assert_eq!(hypot(f64::NAN, f64::NEG_INFINITY), f64::INFINITY);
    assert!(hypot(f64::NAN, 1.0).is_nan() && hypot(0.0, f64::NAN).is_nan());
}

#[test]
fn powers() {
    for v in POWERS {
        same(
            "pow",
            v[0],
            pow(f64::from_bits(v[0]), f64::from_bits(v[1])),
            v[2],
        );
    }
    assert!(pow(-8.0, 0.3).is_nan() && pow(f64::NAN, 2.0).is_nan());
    assert_eq!(pow(f64::NAN, 0.0), 1.0);
}

#[test]
fn fractions() {
    assert_eq!(frexp(-3.0), (-0.75, 2));
    assert_eq!(frexp(5e-324), (0.5, -1073));
    assert_eq!(frexp(0.0), (0.0, 0));
    assert_eq!(ldexp(0.5, -1073), 5e-324);
    assert_eq!(ldexp(-0.75, 2), -3.0);
    assert_eq!(ldexp(1.0, 1024), f64::INFINITY);
    assert_eq!(ldexp(-1.0, -2000).to_bits(), (-0.0f64).to_bits());
}

#[test]
fn extremes() {
    assert!(max(f64::NAN, 1.0).is_nan() && min(1.0, f64::NAN).is_nan());
    assert_eq!(max(-0.0, 0.0).to_bits(), 0);
    assert_eq!(min(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(max(f64::NAN, f64::INFINITY), f64::INFINITY);
}

#[test]
fn int_conversion() {
    assert_eq!(to_int(-2.9), -2);
    for f in [f64::NAN, f64::INFINITY, 1e300, -1e300, 9.3e18] {
        assert_eq!(to_int(f), i64::MIN);
    }
}

/// x, Sin(x), Cos(x), Tan(x), Atan(x).
const TRIG: &[[u64; 5]] = &[
    [
        0x3fd3333333333333,
        0x3fd2e9cd95baba33,
        0x3fee921dd42f09ba,
        0x3fd3cc2a44e29998,
        0x3fd2a73a661eaf06,
    ],
    [
        0xbff0000000000000,
        0xbfeaed548f090cee,
        0x3fe14a280fb5068c,
        0xbff8eb245cbee3a5,
        0xbfe921fb54442d18,
    ],
    [
        0x3ff921fb54442d18,
        0x3ff0000000000000,
        0x3c91a62633145c00,
        0x434d02967c31cdc0,
        0x3ff00fe987ed02ff,
    ],
    [
        0x400921fb54442d18,
        0x3ca1a62633145c00,
        0xbff0000000000000,
        0xbca1a62633145c00,
        0x3ff433b8a322ddd2,
    ],
    [
        0x4004000000000000,
        0x3fe326af0dcfcab0,
        0xbfe9a2f7ef858b7d,
        0xbfe7e79b4e00bb15,
        0x3ff30b6d796a4da8,
    ],
    [
        0xc01d000000000000,
        0xbfea56adb62a27b8,
        0x3fe22c6f50dc3fbf,
        0xbff7303fbb8a82ea,
        0xbff6f08f07435fec,
    ],
    [
        0x3e112e0be826d695,
        0x3e112e0be826d695,
        0x3ff0000000000000,
        0x3e112e0be826d695,
        0x3e112e0be826d695,
    ],
    [0x1, 0x1, 0x3ff0000000000000, 0x1, 0x1],
    [
        0x41c0000000000000,
        0x3fd4e67c0e2622df,
        0xbfee3edd2dfeef90,
        0xbfd61cd8e0ffa035,
        0x3ff921fb53c42d18,
    ],
    [
        0x41e65a0bc0000000,
        0x3fef958b458cc91a,
        0xbfc4917f746fa4f0,
        0xc01891b289d24f04,
        0x3ff921fb542d4508,
    ],
    [
        0x4480f0cf064dd592,
        0xbfeb453ab76bf398,
        0x3fe0be2cef01c8f3,
        0xbffa0f79c1b6b259,
        0x3ff921fb54442d18,
    ],
    [
        0xfe37e43c8800759c,
        0x3fea2c16b010e386,
        0xbfe2699022adc4c1,
        0xbff6be411f37ac76,
        0xbff921fb54442d18,
    ],
];

/// x, Asin(x), Acos(x).
const ARC: &[[u64; 3]] = &[
    [0x0, 0x0, 0x3ff921fb54442d18],
    [0x3fd3333333333333, 0x3fd380159e14f6ff, 0x3ff441f5ecbeef58],
    [0xbfe3333333333333, 0xbfe4978fa3269ee0, 0x4001b6e192ebbe44],
    [0x3fe6666666666666, 0x3fe8d00e692afd95, 0x3fe973e83f5d5c9b],
    [0x3fe6b851eb851eb8, 0x3fe94391bfac8e4b, 0x3fe90064e8dbcbe5],
    [0x3fe999999999999a, 0x3fedac670561bb50, 0x3fe4978fa3269ee0],
    [0xbfeff7ced916872b, 0xbff86ac9ad18f805, 0x4008c66280ae928e],
    [0x3ff0000000000000, 0x3ff921fb54442d18, 0x0],
    [0xbff0000000000000, 0xbff921fb54442d18, 0x400921fb54442d18],
];

/// x, y, Atan2(x, y), Hypot(x, y).
const PAIRS: &[[u64; 4]] = &[
    [
        0x3ff0000000000000,
        0xc008000000000000,
        0x40068f095fdf593c,
        0x40094c583ada5b53,
    ],
    [
        0xc000000000000000,
        0x3fe6666666666666,
        0xbff3bef63199bba2,
        0x4000f3a25ab4c3b7,
    ],
    [
        0x3fb999999999999a,
        0x3f50624dd2f1a9fc,
        0x3ff8f905eb2def21,
        0x3fb999ed7be64e8a,
    ],
    [
        0x0,
        0xbff0000000000000,
        0x400921fb54442d18,
        0x3ff0000000000000,
    ],
    [
        0x8000000000000000,
        0x4000000000000000,
        0x8000000000000000,
        0x4000000000000000,
    ],
    [0x0, 0x0, 0x0, 0x0],
    [
        0x7ff0000000000000,
        0xfff0000000000000,
        0x4002d97c7f3321d2,
        0x7ff0000000000000,
    ],
    [
        0xfff0000000000000,
        0x4008000000000000,
        0xbff921fb54442d18,
        0x7ff0000000000000,
    ],
    [
        0x4008000000000000,
        0xfff0000000000000,
        0x400921fb54442d18,
        0x7ff0000000000000,
    ],
    [0x1, 0x1, 0x3fe921fb54442d18, 0x1],
    [
        0x12688b70e62b,
        0x80000000000017b8,
        0x3ff921fb5458cab1,
        0x12688b70e62b,
    ],
    [
        0x7fc55c576d815726,
        0x7fcc7b1f3cac7433,
        0x3fe4978fa3269ee1,
        0x7fd1ccf385ebc8a0,
    ],
    [
        0x7fee42d130773b76,
        0x7fee42d130773b76,
        0x3fe921fb54442d18,
        0x7ff0000000000000,
    ],
];

/// x, y, Pow(x, y).
const POWERS: &[[u64; 3]] = &[
    [0x3fe6666666666666, 0x4003333333333333, 0x3fdb30bcb6ea848e],
    [0x3fc999999999999a, 0x3fdaaaaaaaaaaaab, 0x3fe05d67ea37fcb9],
    [0x3feccccccccccccd, 0x4003333333333333, 0x3fe8d9aea11bd80f],
    [0x3ff199999999999a, 0xc01c000000000000, 0x3fe06bca92ef4a05],
    [0x4024000000000000, 0x402e99999999999a, 0x431c5ab8d611dccb],
    [0x4000000000000000, 0x3fe0000000000000, 0x3ff6a09e667f3bcd],
    [0x4000000000000000, 0xbfe0000000000000, 0x3fe6a09e667f3bcc],
    [0xc000000000000000, 0x4008000000000000, 0xc020000000000000],
    [0x8000000000000000, 0xc008000000000000, 0xfff0000000000000],
    [0x0, 0xc000000000000000, 0x7ff0000000000000],
    [0xfff0000000000000, 0x4008000000000000, 0xfff0000000000000],
    [0x3fe0000000000000, 0x7ff0000000000000, 0x0],
    [0xbff0000000000000, 0x43e158e460913d00, 0x3ff0000000000000],
    [0x4000000000000000, 0xc090c80000000000, 0x1],
    [0x4000000000000000, 0x4090000000000000, 0x7ff0000000000000],
    [0x12688b70e62b, 0x3ff8000000000000, 0x0],
    [0x4008000000000000, 0xc085e40000000000, 0x0],
];

/// The processor's own is the reference; Windows' is the one that is wrong.
#[cfg(not(windows))]
#[test]
fn fused_is_rounded_once() {
    let mut s = 1u64;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    // A number of either sign with an exponent of at most e.
    let mut number = |e: u64| {
        let exponent = 1023 - e + next() % (2 * e + 1);
        f64::from_bits(next() & (1 << 63) | exponent << 52 | next() >> 12)
    };
    for i in 0..200_000 {
        let e = [0, 1, 3, 30, 60, 120][i % 6];
        let (x, y) = (number(e), number(e));
        // Every fourth sum nearly cancels, where the lost bits show.
        let z = if i % 4 == 0 {
            -(x * y) * (1.0 + number(1) * f64::EPSILON)
        } else {
            number(e)
        };
        assert_eq!(
            fused(x, y, z).to_bits(),
            x.mul_add(y, z).to_bits(),
            "{x:e} * {y:e} + {z:e}"
        );
    }
}
