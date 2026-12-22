//! Go's `math` functions whose last bit differs between libraries, as the
//! released amd64 build computes them. What std computes exactly (`%` for
//! `math.Mod`, `round`, `sqrt`, `floor`, `trunc`, `abs`) needs no port.
//!
//! Go took these from other libraries. The sine, tangent and arctangent
//! are from the Cephes Math Library Release 2.8, copyright 1984, 1987,
//! 1989, 1992, 2000 by Stephen L. Moshier ("What you see here may be used
//! freely but it comes with no support or guarantee"); `exp` is from the
//! public-domain SLEEF by Naoki Shibata; `log` is from FreeBSD's e_log.c,
//! which came with this notice:
//!
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//!
//! Developed at SunPro, a Sun Microsystems, Inc. business. Permission to
//! use, copy, modify, and distribute this software is freely granted,
//! provided that this notice is preserved.
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

/// `math.Hypot`.
pub fn hypot(p: f64, q: f64) -> f64 {
    let (p, q) = (p.abs(), q.abs());
    if p.is_infinite() || q.is_infinite() {
        return f64::INFINITY;
    }
    if p.is_nan() || q.is_nan() {
        return f64::NAN;
    }
    if p == 0.0 && q == 0.0 {
        return 0.0;
    }
    let (max, min) = if p > q { (p, q) } else { (q, p) };
    let r = min / max;
    max * (r * r + 1.0).sqrt()
}

/// `math.Sin`.
pub fn sin(x: f64) -> f64 {
    sincos(x).0
}

/// `math.Cos`.
pub fn cos(x: f64) -> f64 {
    sincos(x).1
}

/// `math.Sincos`: the sine and the cosine.
pub fn sincos(x: f64) -> (f64, f64) {
    if x == 0.0 {
        return (x, 1.0);
    }
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let (j, z) = octant(x.abs());
    let mut j = j & 7;
    let (mut sin_neg, mut cos_neg) = (x < 0.0, false);
    if j > 3 {
        j -= 4;
        sin_neg = !sin_neg;
        cos_neg = !cos_neg;
    }
    if j > 1 {
        cos_neg = !cos_neg;
    }
    let zz = z * z;
    let mut c = 1.0 - 0.5 * zz
        + zz * zz
            * (((((-1.13585365213876817300e-11 * zz + 2.08757008419747316778e-9) * zz - 2.75573141792967388112e-7) * zz
                + 2.48015872888517045348e-5)
                * zz
                - 1.38888888888730564116e-3)
                * zz
                + 4.16666666666665929218e-2);
    let mut s = z
        + z * zz
            * (((((1.58962301576546568060e-10 * zz - 2.50507477628578072866e-8) * zz + 2.75573136213857245213e-6) * zz
                - 1.98412698295895385996e-4)
                * zz
                + 8.33333333332211858878e-3)
                * zz
                - 1.66666666666666307295e-1);
    if j == 1 || j == 2 {
        (s, c) = (c, s);
    }
    (if sin_neg { -s } else { s }, if cos_neg { -c } else { c })
}

/// `math.Tan`.
pub fn tan(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return f64::NAN;
    }
    let (j, z) = octant(x.abs());
    let zz = z * z;
    let mut y = z;
    if zz > 1e-14 {
        y = z + z
            * (zz * ((-1.30936939181383777646e4 * zz + 1.15351664838587416140e6) * zz - 1.79565251976484877988e7)
                / ((((zz + 1.36812963470692954678e4) * zz - 1.32089234440210967447e6) * zz + 2.50083801823357915839e7) * zz
                    - 5.38695755929454629881e7));
    }
    if j & 2 == 2 {
        y = -1.0 / y;
    }
    if x < 0.0 { -y } else { y }
}

/// Reduces a finite x >= 0 to its octant (rounded up to even; not reduced
/// modulo 8) and the angle from it.
fn octant(x: f64) -> (u64, f64) {
    // Pi/4 in three parts.
    const PI4A: f64 = 7.85398125648498535156e-1;
    const PI4B: f64 = 3.77489470793079817668e-8;
    const PI4C: f64 = 2.69515142907905952645e-15;
    if x >= (1u64 << 29) as f64 {
        return trig_reduce(x);
    }
    let mut j = (x * 1.2732395447351626861510701069801148) as u64; // 4/Pi
    j += j & 1;
    let y = j as f64;
    (j, ((x - y * PI4A) - y * PI4B) - y * PI4C)
}

/// Payne-Hanek reduction for large x.
fn trig_reduce(x: f64) -> (u64, f64) {
    const M: u64 = (1 << 52) - 1;
    let bits = x.to_bits();
    let at = (bits >> 52 & 0x7FF) as usize + 61 - 1023 - 52;
    let ix = bits & M | 1 << 52;
    let (digit, shift) = (at / 64, at % 64);
    let word = |i: usize| ((M_PI4[digit + i] as u128) << 64 | M_PI4[digit + i + 1] as u128) << shift >> 64;
    let (z0, z1, z2) = (word(0) as u64, word(1) as u64 as u128, word(2) as u64 as u128);
    let mid = z1 * ix as u128 + (z2 * ix as u128 >> 64);
    let lo = mid as u64;
    let hi = z0.wrapping_mul(ix).wrapping_add((mid >> 64) as u64);
    let mut j = hi >> 61;
    let frac = (((hi as u128) << 64 | lo as u128) << 3 >> 64) as u64;
    let lz = frac.leading_zeros() as u64;
    // Go shifts by the width when a word is all zero, which gives zero.
    let up = |v: u64, n: u64| v.checked_shl(n as u32).unwrap_or(0);
    let down = |v: u64, n: u64| v.checked_shr(n as u32).unwrap_or(0);
    let m = up(frac, lz + 1) | down(lo, 64 - (lz + 1).min(64));
    let mut z = f64::from_bits(m >> 12 | (1023 - (lz + 1)) << 52);
    if j & 1 == 1 {
        j = (j + 1) & 7;
        z -= 1.0;
    }
    (j, z * FRAC_PI_4)
}

/// The binary digits of 4/Pi, for `trig_reduce`.
static M_PI4: [u64; 20] = [
    0x0000000000000001,
    0x45f306dc9c882a53,
    0xf84eafa3ea69bb81,
    0xb6c52b3278872083,
    0xfca2c757bd778ac3,
    0x6e48dc74849ba5c0,
    0x0c925dd413a32439,
    0xfc3bd63962534e7d,
    0xd1046bea5d768909,
    0xd338e04d68befc82,
    0x7323ac7306a673e9,
    0x3908bf177bf25076,
    0x3ff12fffbc0b301f,
    0xde5e2316b414da3e,
    0xda6cfd9e4f96136e,
    0x9e8c7ecd3cbfd45a,
    0xea4f758fd7cbe2f6,
    0x7a0e73ef14a525d4,
    0xd7f6bf623f1aba10,
    0xac06608df8f6d757,
];

/// The arctangent of 0 <= x <= 0.66.
fn xatan(x: f64) -> f64 {
    let z = x * x;
    let z = z
        * ((((-8.750608600031904122785e-01 * z - 1.615753718733365076637e+01) * z - 7.500855792314704667340e+01) * z
            - 1.228866684490136173410e+02)
            * z
            - 6.485021904942025371773e+01)
        / (((((z + 2.485846490142306297962e+01) * z + 1.650270098316988542046e+02) * z + 4.328810604912902668951e+02) * z
            + 4.853903996359136964868e+02)
            * z
            + 1.945506571482613964425e+02);
    x * z + x
}

/// The arctangent of x > 0.
fn satan(x: f64) -> f64 {
    const MOREBITS: f64 = 6.123233995736765886130e-17; // pi/2 = FRAC_PI_2 + MOREBITS
    if x <= 0.66 {
        return xatan(x);
    }
    // tan(3*pi/8)
    if x > 2.41421356237309504880 {
        return FRAC_PI_2 - xatan(1.0 / x) + MOREBITS;
    }
    FRAC_PI_4 + xatan((x - 1.0) / (x + 1.0)) + 0.5 * MOREBITS
}

/// `math.Atan`.
pub fn atan(x: f64) -> f64 {
    if x == 0.0 {
        x
    } else if x > 0.0 {
        satan(x)
    } else {
        -satan(-x)
    }
}

/// `math.Atan2`.
pub fn atan2(y: f64, x: f64) -> f64 {
    if y.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if y == 0.0 {
        return if x.is_sign_negative() { PI } else { 0.0 }.copysign(y);
    }
    if x == 0.0 {
        return FRAC_PI_2.copysign(y);
    }
    if x.is_infinite() {
        let a = match (x > 0.0, y.is_infinite()) {
            (true, true) => FRAC_PI_4,
            (true, false) => 0.0,
            (false, true) => 2.356194490192344928846982537459627163, // 3*Pi/4
            (false, false) => PI,
        };
        return a.copysign(y);
    }
    if y.is_infinite() {
        return FRAC_PI_2.copysign(y);
    }
    let q = atan(y / x);
    if x >= 0.0 {
        q
    } else if q <= 0.0 {
        q + PI
    } else {
        q - PI
    }
}

/// `math.Asin`.
pub fn asin(x: f64) -> f64 {
    if x == 0.0 {
        return x;
    }
    let a = x.abs();
    if a.is_nan() || a > 1.0 {
        return f64::NAN;
    }
    let t = (1.0 - a * a).sqrt();
    let t = if a > 0.7 { FRAC_PI_2 - satan(t / a) } else { satan(a / t) };
    if x < 0.0 { -t } else { t }
}

/// `math.Acos`.
pub fn acos(x: f64) -> f64 {
    FRAC_PI_2 - asin(x)
}

/// `math.Exp`, as on a processor with fused multiply-add.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > 7.09782712893384e+02 {
        return f64::INFINITY;
    }
    if x == f64::NEG_INFINITY {
        return 0.0;
    }
    let k = (x * std::f64::consts::LOG2_E).round_ties_even();
    if k < -2000.0 {
        return 0.0;
    }
    let x = k.mul_add(-0.69314718055966295651160180568695068359375, x);
    let x = k.mul_add(-0.28235290563031577122588448175013436025525412068e-12, x) * 0.0625;
    let p = [
        1.9841269841269841270e-4,
        1.3888888888888888889e-3,
        8.3333333333333333333e-3,
        4.1666666666666666667e-2,
        1.6666666666666666667e-1,
        0.5,
        1.0,
    ];
    let mut y = p.iter().fold(2.4801587301587301587e-5f64, |a, &c| a.mul_add(x, c)) * x;
    for _ in 0..3 {
        y *= y + 2.0;
    }
    y = (y + 2.0).mul_add(y, 1.0);
    let e = k as i64 + 1023;
    if e >= 0x7FF {
        return f64::INFINITY;
    }
    if e > 0 {
        return y * f64::from_bits((e as u64) << 52);
    }
    if e < -52 {
        return 0.0;
    }
    y * f64::from_bits(((e + 1022) as u64) << 52) * f64::from_bits(1 << 52)
}

/// `math.Log`.
pub fn log(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    // The assembly does not normalise a subnormal.
    let bits = x.to_bits();
    let mut f1 = f64::from_bits(bits & ((1 << 52) - 1) | 0x3FE0000000000000);
    let mut k = (bits >> 52) as f64 - 1022.0;
    if f1 < SQRT_2 / 2.0 {
        f1 *= 2.0;
        k -= 1.0;
    }
    let f = f1 - 1.0;
    let s = f / (2.0 + f);
    let s2 = s * s;
    let s4 = s2 * s2;
    let t1 = s2
        * (6.666666666666735130e-01
            + s4 * (2.857142874366239149e-01 + s4 * (1.818357216161805012e-01 + s4 * 1.479819860511658591e-01)));
    let t2 = s4 * (3.999999999940941908e-01 + s4 * (2.222219843214978396e-01 + s4 * 1.531383769920937332e-01));
    let r = t1 + t2;
    let hfsq = 0.5 * f * f;
    k * 6.93147180369123816490e-01 - ((hfsq - (s * (hfsq + r) + k * 1.90821492927058770002e-10)) - f)
}

/// `math.Frexp`: x is the fraction (1/2 <= |f| < 1) times 2 to the
/// exponent; zero, an infinity and NaN are returned with exponent 0.
pub fn frexp(x: f64) -> (f64, i64) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let (x, sub) = if x.abs() < f64::MIN_POSITIVE { (x * (1u64 << 52) as f64, -52) } else { (x, 0) };
    let bits = x.to_bits();
    let e = (bits >> 52 & 0x7FF) as i64 - 1022;
    (f64::from_bits(bits & !(0x7FF << 52) | 1022 << 52), e + sub)
}

/// `math.Ldexp`: frac times 2 to the exp.
pub fn ldexp(frac: f64, exp: i64) -> f64 {
    let (f, e) = frexp(frac);
    if f == 0.0 || !f.is_finite() {
        return f;
    }
    let e = e.saturating_add(exp) - 1; // the exponent of a 1.x fraction
    if e < -1075 {
        return 0f64.copysign(f);
    }
    if e > 1023 {
        return f64::INFINITY.copysign(f);
    }
    // One rounding only, in the last step.
    let (e, m) = if e < -1022 { (e + 53, 1.0 / (1u64 << 53) as f64) } else { (e, 1.0) };
    m * f64::from_bits(f.to_bits() & !(0x7FF << 52) | ((e + 1023) as u64) << 52)
}

/// Reports whether x is an odd integer.
fn is_odd_int(x: f64) -> bool {
    x.abs() < (1u64 << 53) as f64 && x.fract() == 0.0 && x as i64 & 1 == 1
}

/// `math.Pow`.
pub fn pow(x: f64, y: f64) -> f64 {
    if y == 0.0 || x == 1.0 {
        return 1.0;
    }
    if y == 1.0 {
        return x;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return match (y < 0.0, x.is_sign_negative() && is_odd_int(y)) {
            (true, true) => f64::NEG_INFINITY,
            (true, false) => f64::INFINITY,
            (false, true) => x,
            (false, false) => 0.0,
        };
    }
    if y.is_infinite() {
        return if x == -1.0 {
            1.0
        } else if (x.abs() < 1.0) == (y > 0.0) {
            0.0
        } else {
            f64::INFINITY
        };
    }
    if x == f64::NEG_INFINITY {
        return pow(1.0 / x, -y); // pow(-0, -y)
    }
    if x == f64::INFINITY {
        return if y < 0.0 { 0.0 } else { f64::INFINITY };
    }
    if y == 0.5 {
        return x.sqrt();
    }
    if y == -0.5 {
        return 1.0 / x.sqrt();
    }
    let (mut yi, mut yf) = (y.abs().trunc(), y.abs().fract());
    if yf != 0.0 && x < 0.0 {
        return f64::NAN;
    }
    if yi >= (1u64 << 63) as f64 {
        // y is even; the result over- or underflows.
        return if x == -1.0 {
            1.0
        } else if (x.abs() < 1.0) == (y > 0.0) {
            0.0
        } else {
            f64::INFINITY
        };
    }
    // The answer is a1 * 2**ae.
    let (mut a1, mut ae) = (1.0, 0i64);
    if yf != 0.0 {
        if yf > 0.5 {
            yf -= 1.0;
            yi += 1.0;
        }
        a1 = exp(yf * log(x));
    }
    let (mut x1, mut xe) = frexp(x);
    let mut i = yi as i64;
    while i != 0 {
        if !(-(1 << 12)..=1 << 12).contains(&xe) {
            // The exponent is out of range whatever follows.
            ae += xe;
            break;
        }
        if i & 1 == 1 {
            a1 *= x1;
            ae += xe;
        }
        x1 *= x1;
        xe <<= 1;
        if x1 < 0.5 {
            x1 += x1;
            xe -= 1;
        }
        i >>= 1;
    }
    if y < 0.0 {
        a1 = 1.0 / a1;
        ae = -ae;
    }
    ldexp(a1, ae)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A polynomial or a step that differs from Go's changes one of these.
    #[test]
    fn bits_as_go() {
        assert_eq!([sin(0.3), cos(0.3), tan(0.3), atan(0.3)].map(f64::to_bits), [0x3fd2e9cd95baba33, 0x3fee921dd42f09ba, 0x3fd3cc2a44e29998, 0x3fd2a73a661eaf06]);
        assert_eq!([sin(-2.5), cos(-2.5), tan(-2.5), atan(-2.5)].map(f64::to_bits), [0xbfe326af0dcfcab0, 0xbfe9a2f7ef858b7d, 0x3fe7e79b4e00bb15, 0xbff30b6d796a4da8]);
        assert_eq!([sin(7.0), cos(7.0), tan(7.0), atan(7.0)].map(f64::to_bits), [0x3fe50608c26d0a08, 0x3fe81ff79ed92017, 0x3febe2e6e13eea79, 0x3ff6dcc57bb565fc]);
        assert_eq!([sin(100.25), cos(100.25), tan(100.25), atan(100.25)].map(f64::to_bits), [0xbfd1bf00980dc35d, 0x3feebec72ba6b0ec, 0xbfd278694556d190, 0x3ff8f92010a9ab6d]);
        assert_eq!([sin(1e10), cos(1e10), tan(1e10), atan(1e10)].map(f64::to_bits), [0xbfdf334c7896a4e4, 0x3febf098901c931a, 0xbfe1de000f443f51, 0x3ff921fb543d4de0]);
        assert_eq!([sin(1e300), cos(1e300), tan(1e300), atan(1e300)].map(f64::to_bits), [0xbfea2c16b010e386, 0xbfe2699022adc4c1, 0x3ff6be411f37ac76, 0x3ff921fb54442d18]);
        assert_eq!([asin(0.1), acos(0.1), exp(0.1)].map(f64::to_bits), [0x3fb9a49276037884, 0x3ff787b22ce3f590, 0x3ff1aec7b35a00d4]);
        assert_eq!([asin(-0.6), acos(-0.6), exp(-0.6)].map(f64::to_bits), [0xbfe4978fa3269ee0, 0x4001b6e192ebbe44, 0x3fe18fdd6b9604e3]);
        assert_eq!([asin(0.95), acos(0.95), exp(0.95)].map(f64::to_bits), [0x3ff40d41159f3409, 0x3fd452e8fa93e43c, 0x4004af888bbdb3f0]);
        assert_eq!([pow(0.7, 2.4), log(0.7), hypot(0.7, 2.4), atan2(0.7, 2.4)].map(f64::to_bits), [0x3fdb30bcb6ea848e, 0xbfd6d3c324e13f50, 0x4004000000000000, 0x3fd229aec47638dd]);
        assert_eq!([pow(3.3, -1.7), log(3.3), hypot(3.3, -1.7), atan2(3.3, -1.7)].map(f64::to_bits), [0x3fc0d107d1c660a2, 0x3ff31a4e7240c777, 0x400db277a148f510, 0x40005f36f5a0daa6]);
        assert_eq!([pow(123.456, 0.4166666666666667), log(123.456), hypot(123.456, 0.4166666666666667), atan2(123.456, 0.4166666666666667)].map(f64::to_bits), [0x401dc0a3979a5bc8, 0x401343774f3e2362, 0x405edd3a9fc1255c, 0x3ff91428603e7492]);
    }

    #[test]
    fn special_values() {
        const INF: f64 = f64::INFINITY;
        assert_eq!((hypot(-INF, f64::NAN), hypot(0.0, -0.0), hypot(3.0, -4.0)), (INF, 0.0, 5.0));
        assert_eq!((atan2(0.0, -1.0), atan2(-0.0, -1.0), atan2(INF, -INF)), (PI, -PI, 3.0 * FRAC_PI_4));
        assert!(atan2(-0.0, 1.0).is_sign_negative() && sin(-0.0).is_sign_negative());
        assert!([sin(INF), cos(f64::NAN), tan(-INF), asin(1.1), acos(-2.0), log(-1.0), pow(-8.0, 0.3)].iter().all(|v| v.is_nan()));
        assert_eq!((exp(-INF), exp(710.0), exp(-800.0), log(0.0)), (0.0, INF, 0.0, -INF));
        assert_eq!((pow(-0.0, -3.0), pow(-0.0, -2.0), pow(-INF, 3.0), pow(-1.0, INF)), (-INF, INF, -INF, 1.0));
        assert_eq!((pow(2.0, -1074.0), pow(-3.0, 3.0), pow(4.0, 0.5), pow(0.5, 1e300)), (5e-324, -27.0, 2.0, 0.0));
        assert_eq!((frexp(5e-324), frexp(-3.0), ldexp(0.5, -1073), ldexp(0.75, 2)), ((0.5, -1073), (-0.75, 2), 5e-324, 3.0));
    }
}
