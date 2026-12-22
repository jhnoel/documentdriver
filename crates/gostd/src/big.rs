//! Port of the parts of Go's `math/big` the program uses, for exact
//! decimals. Reading, writing, comparing, adding and scaling take linear
//! time in any number of digits; division is for small operands.
use std::cmp::Ordering;
use std::fmt;

const BASE: u64 = 1_000_000_000;

/// `big.Int`: a sign and base 10^9 limbs, least first, no zero on top.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Int {
    neg: bool,
    mag: Vec<u32>,
}

fn trim(mut m: Vec<u32>) -> Vec<u32> {
    while m.last() == Some(&0) {
        m.pop();
    }
    m
}
fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}
fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0;
    for i in 0..a.len().max(b.len()) {
        let v = carry + a.get(i).map_or(0, |&x| x as u64) + b.get(i).map_or(0, |&x| x as u64);
        out.push((v % BASE) as u32);
        carry = v / BASE;
    }
    out.push(carry as u32);
    trim(out)
}
/// `a - b` for `a >= b`.
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut borrow = 0;
    let limb = |(i, &x): (usize, &u32)| {
        let v = x as i64 - borrow - b.get(i).map_or(0, |&y| y as i64);
        borrow = (v < 0) as i64;
        (v + borrow * BASE as i64) as u32
    };
    trim(a.iter().enumerate().map(limb).collect())
}
fn mul_small(a: &[u32], m: u32) -> Vec<u32> {
    let mut carry = 0;
    let mut out: Vec<u32> = Vec::with_capacity(a.len() + 1);
    for &x in a {
        let v = x as u64 * m as u64 + carry;
        out.push((v % BASE) as u32);
        carry = v / BASE;
    }
    out.push(carry as u32);
    trim(out)
}
fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = vec![0u32; a.len() + b.len() + 1];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0;
        for (j, slot) in out[i..].iter_mut().enumerate() {
            if j >= b.len() && carry == 0 {
                break;
            }
            let v = *slot as u64 + x as u64 * b.get(j).map_or(0, |&y| y as u64) + carry;
            *slot = (v % BASE) as u32;
            carry = v / BASE;
        }
    }
    trim(out)
}
/// Quotient and remainder; a zero `b` gives zero and `a`.
fn div_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if b.is_empty() {
        return (Vec::new(), a.to_vec());
    }
    let mut quo = vec![0; a.len()];
    let mut rem: Vec<u32> = Vec::new();
    for i in (0..a.len()).rev() {
        rem.insert(0, a[i]);
        rem = trim(rem);
        // The largest digit whose product still fits.
        let (mut lo, mut hi) = (0, BASE as u32 - 1);
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if cmp_mag(&mul_small(b, mid), &rem).is_le() {
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        rem = sub_mag(&rem, &mul_small(b, lo));
        quo[i] = lo;
    }
    (trim(quo), rem)
}

impl Int {
    /// `big.NewInt`.
    pub fn new(n: i64) -> Int {
        Int {
            neg: n < 0,
            ..Int::from_u64(n.unsigned_abs())
        }
    }
    /// `Int.SetUint64`.
    pub fn from_u64(n: u64) -> Int {
        Int {
            neg: false,
            mag: trim(vec![
                (n % BASE) as u32,
                (n / BASE % BASE) as u32,
                (n / BASE / BASE) as u32,
            ]),
        }
    }
    fn of(neg: bool, mag: Vec<u32>) -> Int {
        Int {
            neg: neg && !mag.is_empty(),
            mag,
        }
    }
    /// `Int.SetString` in base 10: a sign, if any, and digits.
    pub fn set_string(s: &str) -> Option<Int> {
        let neg = s.starts_with('-');
        let d = s.strip_prefix(['+', '-']).unwrap_or(s).as_bytes();
        if d.is_empty() || !d.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let limb = |c: &[u8]| c.iter().fold(0, |n, &b| n * 10 + (b - b'0') as u32);
        Some(Int::of(neg, trim(d.rchunks(9).map(limb).collect())))
    }
    /// 10 to the `n`.
    pub fn pow10(n: usize) -> Int {
        let mut mag = vec![0; n / 9];
        mag.push(10u32.pow((n % 9) as u32));
        Int { neg: false, mag }
    }
    /// `Int.Sign`: -1, 0 or 1.
    pub fn sign(&self) -> i64 {
        if self.mag.is_empty() {
            0
        } else if self.neg {
            -1
        } else {
            1
        }
    }
    /// `Int.Neg`.
    pub fn neg(&self) -> Int {
        Int::of(!self.neg, self.mag.clone())
    }
    /// `Int.Abs`.
    pub fn abs(&self) -> Int {
        Int::of(false, self.mag.clone())
    }
    /// `Int.Add`.
    pub fn add(&self, o: &Int) -> Int {
        if self.neg == o.neg {
            return Int::of(self.neg, add_mag(&self.mag, &o.mag));
        }
        match cmp_mag(&self.mag, &o.mag) {
            Ordering::Less => Int::of(o.neg, sub_mag(&o.mag, &self.mag)),
            _ => Int::of(self.neg, sub_mag(&self.mag, &o.mag)),
        }
    }
    /// `Int.Sub`.
    pub fn sub(&self, o: &Int) -> Int {
        self.add(&o.neg())
    }
    /// `Int.Mul`.
    pub fn mul(&self, o: &Int) -> Int {
        Int::of(self.neg != o.neg, mul_mag(&self.mag, &o.mag))
    }
    /// `Int.Lsh`.
    pub fn lsh(&self, n: usize) -> Int {
        let mag = (0..n).fold(self.mag.clone(), |m, _| mul_small(&m, 2));
        Int::of(self.neg, mag)
    }
    /// `Int.Quo`, toward zero; by zero (a panic in Go) it is zero.
    pub fn quo(&self, o: &Int) -> Int {
        Int::of(self.neg != o.neg, div_mag(&self.mag, &o.mag).0)
    }
    /// `Int.Rem`, with the sign of `self`; by zero (a panic in Go) it is `self`.
    pub fn rem(&self, o: &Int) -> Int {
        Int::of(self.neg, div_mag(&self.mag, &o.mag).1)
    }
    /// `Int.GCD` of the absolute values.
    pub fn gcd(&self, o: &Int) -> Int {
        let (mut a, mut b) = (self.abs(), o.abs());
        while b.sign() != 0 {
            (a, b) = (b.clone(), a.rem(&b));
        }
        a
    }
}

impl PartialOrd for Int {
    fn partial_cmp(&self, o: &Int) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
/// `Int.Cmp`.
impl Ord for Int {
    fn cmp(&self, o: &Int) -> Ordering {
        match (self.neg, o.neg) {
            (false, false) => cmp_mag(&self.mag, &o.mag),
            (true, true) => cmp_mag(&o.mag, &self.mag),
            (neg, _) => {
                if neg {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
        }
    }
}
/// `Int.String`.
impl fmt::Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = self.mag.last().map_or("0".to_string(), u32::to_string);
        self.mag
            .iter()
            .rev()
            .skip(1)
            .for_each(|l| s += &format!("{l:09}"));
        f.pad_integral(!self.neg, "", &s)
    }
}

/// `big.Rat`: a fraction in lowest terms with a positive denominator.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rat {
    num: Int,
    den: Int,
}

impl Default for Rat {
    fn default() -> Rat {
        Rat {
            num: Int::default(),
            den: Int::new(1),
        }
    }
}

impl Rat {
    /// `big.NewRat`; a zero `den` (a panic in Go) counts as 1.
    pub fn new(num: Int, den: Int) -> Rat {
        if den.sign() == 0 {
            return Rat {
                num,
                den: Int::new(1),
            };
        }
        let g = num.gcd(&den);
        let num = if den.sign() < 0 { num.neg() } else { num };
        Rat {
            num: num.quo(&g),
            den: den.abs().quo(&g),
        }
    }
    /// `Rat.SetString` of a plain decimal, `[+-]digits[.digits]` with a
    /// digit on either side; None for Go's other forms (a/b, exponents).
    pub fn set_string(s: &str) -> Option<Rat> {
        let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
        if !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Rat::new(
            Int::set_string(&format!("{whole}{frac}"))?,
            Int::pow10(frac.len()),
        ))
    }
    /// `Rat.Num`.
    pub fn num(&self) -> &Int {
        &self.num
    }
    /// `Rat.Denom`.
    pub fn denom(&self) -> &Int {
        &self.den
    }
    /// `Rat.Sign`.
    pub fn sign(&self) -> i64 {
        self.num.sign()
    }
    /// `Rat.Neg`.
    pub fn neg(&self) -> Rat {
        Rat {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }
    /// `Rat.Add`.
    pub fn add(&self, o: &Rat) -> Rat {
        Rat::new(
            self.num.mul(&o.den).add(&o.num.mul(&self.den)),
            self.den.mul(&o.den),
        )
    }
    /// `Rat.FloatString`: `prec` digits after the point, halves away from zero.
    pub fn float_string(&self, prec: usize) -> String {
        let scaled = self.num.abs().mul(&Int::pow10(prec));
        let (mut q, r) = (scaled.quo(&self.den), scaled.rem(&self.den));
        if r.add(&r) >= self.den {
            q = q.add(&Int::new(1));
        }
        let digits = format!("{:0>1$}", q.to_string(), prec + 1);
        let (whole, frac) = digits.split_at(digits.len() - prec);
        let sign = if self.sign() < 0 { "-" } else { "" };
        if prec == 0 {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{frac}")
        }
    }
}
impl PartialOrd for Rat {
    fn partial_cmp(&self, o: &Rat) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
/// `Rat.Cmp`.
impl Ord for Rat {
    fn cmp(&self, o: &Rat) -> Ordering {
        self.num.mul(&o.den).cmp(&o.num.mul(&self.den))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers() {
        let max = Int::new(1).lsh(127).sub(&Int::new(1));
        assert_eq!(max.to_string(), i128::MAX.to_string());
        assert_eq!(
            Int::set_string("-0170141183460469231731687303715884105728").unwrap(),
            max.neg().sub(&Int::new(1))
        );
        assert_eq!(
            (
                Int::new(i64::MIN).to_string(),
                Int::from_u64(u64::MAX).to_string()
            ),
            (i64::MIN.to_string(), u64::MAX.to_string())
        );
        assert!(
            Int::set_string("-0") == Some(Int::default())
                && Int::set_string("+").is_none()
                && Int::set_string("1_0").is_none()
        );
        for (a, b) in [
            (i128::MAX / 7, 12345678901234567890123i128),
            (-98765432109876543210987, 1_000_000_007),
            (5, 9),
        ] {
            let int = |n: i128| Int::set_string(&n.to_string()).unwrap();
            assert_eq!(
                (int(a).quo(&int(b)), int(a).rem(&int(b))),
                (int(a / b), int(a % b))
            );
            assert_eq!(
                (int(a / 10).mul(&int(b % 10)), int(a).cmp(&int(b))),
                (int(a / 10 * (b % 10)), a.cmp(&b))
            );
        }
    }

    #[test]
    fn rationals() {
        let r = |s: &str| Rat::set_string(s).unwrap();
        let sum = r("1.25").add(&r("-.75")).add(&r("2.59375"));
        assert_eq!(
            (sum.float_string(5), sum.denom().to_string()),
            ("3.09375".into(), "32".into())
        );
        assert_eq!(
            (
                r("-0.5").float_string(0),
                r("0.05").float_string(1),
                r("-0.04").float_string(1)
            ),
            ("-1".into(), "0.1".into(), "-0.0".into())
        );
        assert!(
            Rat::set_string(".").is_none()
                && Rat::set_string("1.-2").is_none()
                && r("5.") == r("5")
        );
        assert_eq!(Rat::default().add(&r("0")).float_string(0), "0");
    }
}
