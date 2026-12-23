//! Port of the functions of Go's `math` whose results differ in the last
//! bits from Rust's std (which calls the platform's C library): the same
//! bits as Go on amd64, on every platform. `Mod` is `%`, `Round` is
//! `f64::round`, and `Sqrt`, `Floor`, `Ceil`, `Trunc`, `Abs` and `Copysign`
//! are the methods of `f64`.
//!
//! The trigonometric functions are Go's translation of the Cephes library
//! (Stephen L. Moshier), the logarithm of FreeBSD's `e_log.c` (Sun
//! Microsystems, 1993), and the exponential of Naoki Shibata's SLEEF.
//! `e_log.c` came with this notice:
//!
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//!
//! Developed at SunPro, a Sun Microsystems, Inc. business. Permission to
//! use, copy, modify, and distribute this software is freely granted,
//! provided that this notice is preserved.
//!
//! Go's own `Pow` can differ in the last bit on a processor without fused
//! multiply-add, which its exponential uses where it has it; this port always
//! gives the fused result.
#![allow(clippy::excessive_precision)]
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const SHIFT: u32 = 52;
const MASK: u64 = 0x7FF;
const BIAS: i64 = 1023;

/// `math.Max`: NaN when either is NaN, and +0 over -0.
pub fn max(x: f64, y: f64) -> f64 {
    if x == f64::INFINITY || y == f64::INFINITY {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 && x == y {
        return if x.is_sign_negative() { y } else { x };
    }
    if x > y { x } else { y }
}

/// `math.Min`: NaN when either is NaN, and -0 under +0.
pub fn min(x: f64, y: f64) -> f64 {
    if x == f64::NEG_INFINITY || y == f64::NEG_INFINITY {
        return f64::NEG_INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 && x == y {
        return if x.is_sign_negative() { x } else { y };
    }
    if x < y { x } else { y }
}

/// least returns the smaller of a and b, NaN when either is NaN, where [`min`]
/// lets an infinity win.
pub fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        min(a, b)
    }
}

/// greatest returns the larger of a and b, NaN when either is NaN, where [`max`]
/// lets an infinity win.
pub fn greatest(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        max(a, b)
    }
}

/// Go's `int(f)` on amd64: truncation, and the smallest int64 for NaN and
/// for a value outside int64.
pub fn to_int(f: f64) -> i64 {
    if (-9223372036854775808.0..9223372036854775808.0).contains(&f) {
        f as i64
    } else {
        i64::MIN
    }
}

/// `math.Hypot`.
pub fn hypot(p: f64, q: f64) -> f64 {
    let (mut p, mut q) = (p.abs(), q.abs());
    if p.is_infinite() || q.is_infinite() {
        return f64::INFINITY;
    }
    if p.is_nan() || q.is_nan() {
        return f64::NAN;
    }
    if p < q {
        (p, q) = (q, p);
    }
    if p == 0.0 {
        return 0.0;
    }
    q /= p;
    p * (1.0 + q * q).sqrt()
}

/// From this argument on the reduction is Payne and Hanek's.
const REDUCE_THRESHOLD: f64 = (1u64 << 29) as f64;

/// The binary digits of 4/pi: 4/pi = sum of M_PI4[i] * 2^(-64*i).
const M_PI4: [u64; 20] = [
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

/// Go's `x << n`, 0 from 64 on.
fn shl(x: u64, n: u32) -> u64 {
    x.checked_shl(n).unwrap_or(0)
}

/// Go's `x >> n`, 0 from 64 on.
fn shr(x: u64, n: u32) -> u64 {
    x.checked_shr(n).unwrap_or(0)
}

/// Reduces finite `x`, at least 2^29, to its octant (0 to 7) and the rest
/// within pi/4 (Payne-Hanek range reduction).
fn trig_reduce(x: f64) -> (u64, f64) {
    let mut ix = x.to_bits();
    let exp = ((ix >> SHIFT) & MASK) as i64 - BIAS - i64::from(SHIFT);
    ix &= !(MASK << SHIFT);
    ix |= 1 << SHIFT;
    let at = (exp + 61) as u32;
    let (digit, bitshift) = ((at / 64) as usize, at % 64);
    let d = |i: usize| M_PI4.get(digit + i).copied().unwrap_or(0);
    let z = |i: usize| shl(d(i), bitshift) | shr(d(i + 1), 64 - bitshift);
    let (z0, z1, z2) = (z(0), z(1), z(2));
    let z2hi = ((u128::from(z2) * u128::from(ix)) >> 64) as u64;
    let z1x = u128::from(z1) * u128::from(ix);
    let (lo, c) = (z1x as u64).overflowing_add(z2hi);
    let mut hi = z0
        .wrapping_mul(ix)
        .wrapping_add((z1x >> 64) as u64)
        .wrapping_add(u64::from(c));
    let mut j = hi >> 61;
    hi = hi << 3 | lo >> 61;
    let lz = hi.leading_zeros();
    let e = (BIAS - i64::from(lz) - 1) as u64;
    hi = shl(hi, lz + 1) | shr(lo, 64 - (lz + 1).min(64));
    hi >>= 64 - SHIFT;
    hi |= e << SHIFT;
    let mut z = f64::from_bits(hi);
    if j & 1 == 1 {
        j = (j + 1) & 7;
        z -= 1.0;
    }
    (j, z * FRAC_PI_4)
}

/// Reduces finite `x`, not negative, to its even octant and the rest.
fn reduce(x: f64) -> (u64, f64) {
    const PI4A: f64 = 7.85398125648498535156e-1; // pi/4 split into three parts
    const PI4B: f64 = 3.77489470793079817668e-8;
    const PI4C: f64 = 2.69515142907905952645e-15;
    if x >= REDUCE_THRESHOLD {
        return trig_reduce(x);
    }
    let mut j = (x * (4.0 / PI)) as u64;
    let mut y = j as f64;
    if j & 1 == 1 {
        j += 1;
        y += 1.0;
    }
    (j & 7, ((x - y * PI4A) - y * PI4B) - y * PI4C)
}

/// `math.Sincos`: the sine and the cosine of `x` radians.
pub fn sincos(x: f64) -> (f64, f64) {
    if x == 0.0 {
        return (x, 1.0);
    }
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let (mut sin_sign, mut cos_sign) = (x < 0.0, false);
    let (mut j, z) = reduce(x.abs());
    if j > 3 {
        j -= 4;
        (sin_sign, cos_sign) = (!sin_sign, !cos_sign);
    }
    if j > 1 {
        cos_sign = !cos_sign;
    }
    let zz = z * z;
    let mut cos = 1.0 - 0.5 * zz
        + zz * zz
            * (((((-1.13585365213876817300e-11 * zz + 2.08757008419747316778e-9) * zz
                - 2.75573141792967388112e-7)
                * zz
                + 2.48015872888517045348e-5)
                * zz
                - 1.38888888888730564116e-3)
                * zz
                + 4.16666666666665929218e-2);
    let mut sin = z + z
        * zz
        * (((((1.58962301576546568060e-10 * zz - 2.50507477628578072866e-8) * zz
            + 2.75573136213857245213e-6)
            * zz
            - 1.98412698295895385996e-4)
            * zz
            + 8.33333333332211858878e-3)
            * zz
            - 1.66666666666666307295e-1);
    if j == 1 || j == 2 {
        (sin, cos) = (cos, sin);
    }
    (
        if sin_sign { -sin } else { sin },
        if cos_sign { -cos } else { cos },
    )
}

/// `math.Sin`.
pub fn sin(x: f64) -> f64 {
    sincos(x).0
}

/// `math.Cos`.
pub fn cos(x: f64) -> f64 {
    sincos(x).1
}

/// `math.Tan`.
pub fn tan(x: f64) -> f64 {
    if x == 0.0 {
        return x;
    }
    if !x.is_finite() {
        return f64::NAN;
    }
    let (j, z) = reduce(x.abs());
    let zz = z * z;
    let mut y = z;
    if zz > 1e-14 {
        let p = (-1.30936939181383777646e4 * zz + 1.15351664838587416140e6) * zz
            - 1.79565251976484877988e7;
        let q = (((zz + 1.36812963470692954678e4) * zz - 1.32089234440210967447e6) * zz
            + 2.50083801823357915839e7)
            * zz
            - 5.38695755929454629881e7;
        y = z + z * (zz * p / q);
    }
    if j & 2 == 2 {
        y = -1.0 / y;
    }
    if x < 0.0 { -y } else { y }
}

/// The arctangent series, for `x` in 0 to 0.66.
fn xatan(x: f64) -> f64 {
    let z = x * x;
    let p = (((-8.750608600031904122785e-01 * z - 1.615753718733365076637e+01) * z
        - 7.500855792314704667340e+01)
        * z
        - 1.228866684490136173410e+02)
        * z
        - 6.485021904942025371773e+01;
    let q = ((((z + 2.485846490142306297962e+01) * z + 1.650270098316988542046e+02) * z
        + 4.328810604912902668951e+02)
        * z
        + 4.853903996359136964868e+02)
        * z
        + 1.945506571482613964425e+02;
    let z = z * p / q;
    x * z + x
}

/// The arctangent of a positive `x`.
fn satan(x: f64) -> f64 {
    const MORE_BITS: f64 = 6.123233995736765886130e-17; // pi/2 = FRAC_PI_2 + MORE_BITS
    const TAN3PIO8: f64 = 2.41421356237309504880; // tan(3*pi/8)
    if x <= 0.66 {
        return xatan(x);
    }
    if x > TAN3PIO8 {
        return FRAC_PI_2 - xatan(1.0 / x) + MORE_BITS;
    }
    FRAC_PI_4 + xatan((x - 1.0) / (x + 1.0)) + 0.5 * MORE_BITS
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
        return if x.is_sign_positive() {
            y
        } else {
            PI.copysign(y)
        };
    }
    if x == 0.0 {
        return FRAC_PI_2.copysign(y);
    }
    if x.is_infinite() {
        let a = match (x > 0.0, y.is_infinite()) {
            (true, true) => FRAC_PI_4,
            (true, false) => 0.0,
            (false, true) => 2.35619449019234492884698253745962716, // 3*pi/4
            (false, false) => PI,
        };
        return a.copysign(y);
    }
    if y.is_infinite() {
        return FRAC_PI_2.copysign(y);
    }
    let q = atan(y / x);
    if x < 0.0 {
        return if q <= 0.0 { q + PI } else { q - PI };
    }
    q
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
    let t = if a > 0.7 {
        FRAC_PI_2 - satan(t / a)
    } else {
        satan(a / t)
    };
    if x < 0.0 { -t } else { t }
}

/// `math.Acos`.
pub fn acos(x: f64) -> f64 {
    FRAC_PI_2 - asin(x)
}

/// `math.Frexp`: the fraction, from 1/2 to under 1, and the power of two.
pub fn frexp(f: f64) -> (f64, i64) {
    if f == 0.0 || !f.is_finite() {
        return (f, 0);
    }
    let (f, e) = normalize(f);
    let x = f.to_bits();
    let exp = e + ((x >> SHIFT) & MASK) as i64 - BIAS + 1;
    (
        f64::from_bits(x & !(MASK << SHIFT) | ((BIAS - 1) as u64) << SHIFT),
        exp,
    )
}

/// A normal number and the power of two that make up finite `x`.
fn normalize(x: f64) -> (f64, i64) {
    if x.abs() < f64::MIN_POSITIVE {
        (x * (1u64 << 52) as f64, -52)
    } else {
        (x, 0)
    }
}

/// `math.Ldexp`: `frac` times two to the power `exp`.
pub fn ldexp(frac: f64, exp: i64) -> f64 {
    if frac == 0.0 || !frac.is_finite() {
        return frac;
    }
    let (frac, e) = normalize(frac);
    let x = frac.to_bits();
    let mut exp = exp.saturating_add(e + ((x >> SHIFT) & MASK) as i64 - BIAS);
    if exp < -1075 {
        return 0f64.copysign(frac);
    }
    if exp > 1023 {
        return f64::INFINITY.copysign(frac);
    }
    let mut m = 1.0;
    if exp < -1022 {
        exp += 53;
        m = 1.0 / (1u64 << 53) as f64;
    }
    m * f64::from_bits(x & !(MASK << SHIFT) | ((exp + BIAS) as u64) << SHIFT)
}

/// `math.Log`.
fn log(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    // Go's amd64 code takes the bits of a subnormal number as they are, so
    // its logarithm is wrong there; so is this one.
    let bits = x.to_bits();
    let mut f1 = f64::from_bits(bits & 0x000F_FFFF_FFFF_FFFF | 0.5f64.to_bits());
    let mut k = (((bits >> SHIFT) & MASK) as i64 - (BIAS - 1)) as f64;
    if f1 <= std::f64::consts::FRAC_1_SQRT_2 {
        k -= 1.0;
        f1 *= 2.0;
    }
    let f = f1 - 1.0;
    let s = f / (2.0 + f);
    let s2 = s * s;
    let s4 = s2 * s2;
    let t1 = s2
        * (6.666666666666735130e-01
            + s4 * (2.857142874366239149e-01
                + s4 * (1.818357216161805012e-01 + s4 * 1.479819860511658591e-01)));
    let t2 = s4
        * (3.999999999940941908e-01
            + s4 * (2.222219843214978396e-01 + s4 * 1.531383769920937332e-01));
    let r = t1 + t2;
    let hfsq = 0.5 * f * f;
    k * 6.93147180369123816490e-01
        - ((hfsq - (s * (hfsq + r) + k * 1.90821492927058770002e-10)) - f)
}

/// `math.FMA`. MinGW's, which [`f64::mul_add`] calls on Windows, is not
/// correctly rounded.
fn fma(x: f64, y: f64, z: f64) -> f64 {
    if cfg!(all(windows, target_env = "gnu")) {
        fused(x, y, z)
    } else {
        x.mul_add(y, z)
    }
}

/// `x * y + z` rounded once, by plain arithmetic (Boldo and Melquiond): the
/// product and the sums exactly, as pairs, and the small parts rounded to odd.
/// It holds where no step over- or underflows, as in [`exp`].
fn fused(x: f64, y: f64, z: f64) -> f64 {
    let split = |a: f64| {
        let c = a * 134_217_729.0; // 2^27 + 1
        let hi = c - (c - a);
        (hi, a - hi)
    };
    let two_sum = |a: f64, b: f64| {
        let s = a + b;
        let t = s - a;
        (s, (a - (s - t)) + (b - t))
    };
    let ((xh, xl), (yh, yl)) = (split(x), split(y));
    let uh = x * y;
    let ul = xl * yl - (((uh - xh * yh) - xl * yh) - xh * yl);
    let (th, tl) = two_sum(z, ul);
    let (vh, vl) = two_sum(uh, th);
    let (mut w, rest) = two_sum(tl, vl);
    if rest != 0.0 && w.to_bits() & 1 == 0 {
        // Toward the lost part: the next number away from zero when both
        // have one sign, else the one before.
        let up = (rest > 0.0) == (w > 0.0);
        w = f64::from_bits(if up { w.to_bits() + 1 } else { w.to_bits() - 1 });
    }
    vh + w
}

/// `math.Exp`, as Go computes it on a processor with fused multiply-add.
fn exp(x: f64) -> f64 {
    const LN2U: f64 = 0.69314718055966295651160180568695068359375;
    const LN2L: f64 = 0.28235290563031577122588448175013436025525412068e-12;
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == f64::NEG_INFINITY {
        return 0.0;
    }
    if x > 7.09782712893384e+02 {
        return f64::INFINITY;
    }
    let n = (std::f64::consts::LOG2_E * x).round_ties_even() as i32;
    let k = f64::from(n);
    let mut r = fma(-k, LN2U, x);
    r = fma(-k, LN2L, r);
    r *= 0.0625;
    let mut t = 2.4801587301587301587e-5;
    for c in [
        1.9841269841269841270e-4,
        1.3888888888888888889e-3,
        8.3333333333333333333e-3,
        4.1666666666666666667e-2,
        1.6666666666666666667e-1,
        0.5,
        1.0,
    ] {
        t = fma(r, t, c);
    }
    r *= t;
    for _ in 0..3 {
        r *= r + 2.0;
    }
    r = fma(r + 2.0, r, 1.0);
    let e = i64::from(n) + BIAS;
    if e <= 0 {
        if e < -52 {
            return 0.0;
        }
        return r * f64::from_bits(((e + BIAS - 1) as u64) << SHIFT) * f64::from_bits(1 << SHIFT);
    }
    if e >= 0x7FF {
        return f64::INFINITY;
    }
    r * f64::from_bits((e as u64) << SHIFT)
}

/// Reports whether `x` is an odd integer.
fn is_odd_int(x: f64) -> bool {
    x.abs() < (1u64 << 53) as f64 && x.trunc() == x && x as i64 & 1 == 1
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
        let odd = x.is_sign_negative() && is_odd_int(y);
        return match (y < 0.0, odd) {
            (true, true) => f64::NEG_INFINITY,
            (true, false) => f64::INFINITY,
            (false, true) => x,
            (false, false) => 0.0,
        };
    }
    if y.is_infinite() {
        if x == -1.0 {
            return 1.0;
        }
        return if (x.abs() < 1.0) == (y > 0.0) {
            0.0
        } else {
            f64::INFINITY
        };
    }
    if x.is_infinite() {
        if x < 0.0 {
            return pow(1.0 / x, -y); // pow(-0, -y)
        }
        return if y < 0.0 { 0.0 } else { f64::INFINITY };
    }
    if y == 0.5 {
        return x.sqrt();
    }
    if y == -0.5 {
        return 1.0 / x.sqrt();
    }
    let mut yi = y.abs().trunc();
    let mut yf = y.abs() - yi;
    if yf != 0.0 && x < 0.0 {
        return f64::NAN;
    }
    if yi >= (1u64 << 63) as f64 {
        if x == -1.0 {
            return 1.0;
        }
        return if (x.abs() < 1.0) == (y > 0.0) {
            0.0
        } else {
            f64::INFINITY
        };
    }
    // The answer is a1 * 2^ae.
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
            // The result under- or overflows; stop before xe does.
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
mod tests;
