//! Port of the parts of Go's `strconv` the program uses.
use crate::unicode::{self, utf8};
use crate::{Error, ErrorValue, Result, errors, sentinel};
use std::fmt::Write;

sentinel!(
    /// `strconv.ErrRange`: a value is out of range for the target type.
    pub fn err_range = "value out of range"
);
sentinel!(
    /// `strconv.ErrSyntax`: a value does not have the right syntax.
    pub fn err_syntax = "invalid syntax"
);

/// `*strconv.NumError`: a failed conversion.
pub struct NumError {
    /// The failing function ("ParseInt", "Atoi", ...).
    pub func: &'static str,
    /// The input.
    pub num: String,
    /// The reason: `err_range()`, `err_syntax()` or a bad base or bit size.
    pub err: Error,
}

impl ErrorValue for NumError {
    fn message(&self) -> String {
        format!(
            "strconv.{}: parsing {}: {}",
            self.func,
            quote(&self.num),
            self.err
        )
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        vec![self.err.clone()]
    }
}

/// Why a conversion failed.
enum Fault {
    Range,
    Syntax,
    Base(i64),
    BitSize(i64),
}

fn num_error(func: &'static str, s: &str, f: Fault) -> Error {
    let err = match f {
        Fault::Range => err_range(),
        Fault::Syntax => err_syntax(),
        Fault::Base(b) => errors::new(format!("invalid base {b}")),
        Fault::BitSize(b) => errors::new(format!("invalid bit size {b}")),
    };
    Error::of(NumError {
        func,
        num: s.to_string(),
        err,
    })
}

fn pair<T>(func: &'static str, s: &str, (v, f): (T, Option<Fault>)) -> (T, Option<Error>) {
    (v, f.map(|f| num_error(func, s, f)))
}

fn result<T>((v, e): (T, Option<Error>)) -> Result<T> {
    match e {
        None => Ok(v),
        Some(e) => Err(e),
    }
}

fn is_lower_letter(c: u8) -> bool {
    c.is_ascii_lowercase()
}

/// Go's `lower`: the ASCII lower case letter of `c`, if `c` is a letter.
fn lower(c: u8) -> u8 {
    c | (b'x' - b'X')
}

/// Reports whether the underscores in `s` only separate digits.
fn underscore_ok(mut s: &[u8]) -> bool {
    let mut saw = b'^';
    if let [b'+' | b'-', rest @ ..] = s {
        s = rest;
    }
    let mut hex = false;
    if s.len() >= 2 && s[0] == b'0' && matches!(lower(s[1]), b'b' | b'o' | b'x') {
        saw = b'0';
        hex = lower(s[1]) == b'x';
        s = &s[2..];
    }
    for &c in s {
        if c.is_ascii_digit() || hex && matches!(lower(c), b'a'..=b'f') {
            saw = b'0';
        } else if c == b'_' {
            if saw != b'0' {
                return false;
            }
            saw = b'_';
        } else {
            if saw == b'_' {
                return false;
            }
            saw = b'!';
        }
    }
    saw != b'_'
}

fn uint(s0: &[u8], base: i64, bits: i64) -> (u64, Option<Fault>) {
    let mut s = s0;
    if s.is_empty() {
        return (0, Some(Fault::Syntax));
    }
    let mut radix = base as u64;
    if base == 0 {
        radix = 10;
        if s[0] == b'0' {
            let (r, skip) = match s.get(1).map(|&c| lower(c)) {
                Some(b'b') if s.len() >= 3 => (2, 2),
                Some(b'o') if s.len() >= 3 => (8, 2),
                Some(b'x') if s.len() >= 3 => (16, 2),
                _ => (8, 1),
            };
            radix = r;
            s = &s[skip..];
        }
    } else if !(2..=36).contains(&base) {
        return (0, Some(Fault::Base(base)));
    }
    if !(0..=64).contains(&bits) {
        return (0, Some(Fault::BitSize(bits)));
    }
    let max = if bits == 0 || bits == 64 {
        u64::MAX
    } else {
        (1 << bits) - 1
    };
    let mut underscores = false;
    let mut n: u64 = 0;
    for &c in s {
        let d = match c {
            b'_' if base == 0 => {
                underscores = true;
                continue;
            }
            b'0'..=b'9' => c - b'0',
            _ if is_lower_letter(lower(c)) => lower(c) - b'a' + 10,
            _ => return (0, Some(Fault::Syntax)),
        } as u64;
        if d >= radix {
            return (0, Some(Fault::Syntax));
        }
        match n.checked_mul(radix).and_then(|n| n.checked_add(d)) {
            Some(v) if v <= max => n = v,
            _ => return (max, Some(Fault::Range)),
        }
    }
    if underscores && !underscore_ok(s0) {
        return (0, Some(Fault::Syntax));
    }
    (n, None)
}

fn int(s: &[u8], base: i64, bits: i64) -> (i64, Option<Fault>) {
    if s.is_empty() {
        return (0, Some(Fault::Syntax));
    }
    let neg = s[0] == b'-';
    let digits = if neg || s[0] == b'+' { &s[1..] } else { s };
    let un = match uint(digits, base, bits) {
        (n, None | Some(Fault::Range)) => n,
        (_, f) => return (0, f),
    };
    let cutoff = 1u64 << (if bits == 0 { 64 } else { bits } - 1);
    if !neg && un >= cutoff {
        return ((cutoff - 1) as i64, Some(Fault::Range));
    }
    if neg && un > cutoff {
        return ((cutoff as i64).wrapping_neg(), Some(Fault::Range));
    }
    let n = un as i64;
    (if neg { n.wrapping_neg() } else { n }, None)
}

/// `strconv.ParseInt`; an error has value `NumError`.
pub fn parse_int(s: &str, base: i64, bits: i64) -> Result<i64> {
    result(parse_int_value(s, base, bits))
}

/// `strconv.ParseInt` with the value Go returns beside an error: the
/// nearest limit when out of range, else 0.
pub fn parse_int_value(s: &str, base: i64, bits: i64) -> (i64, Option<Error>) {
    pair("ParseInt", s, int(s.as_bytes(), base, bits))
}

/// `strconv.ParseUint`; an error has value `NumError`.
pub fn parse_uint(s: &str, base: i64, bits: i64) -> Result<u64> {
    result(parse_uint_value(s, base, bits))
}

/// `strconv.ParseUint` with the value Go returns beside an error: the
/// largest value when out of range, else 0.
pub fn parse_uint_value(s: &str, base: i64, bits: i64) -> (u64, Option<Error>) {
    pair("ParseUint", s, uint(s.as_bytes(), base, bits))
}

/// `strconv.Atoi`.
pub fn atoi(s: &str) -> Result<i64> {
    result(atoi_value(s))
}

/// `strconv.Atoi` with the value Go returns beside an error.
pub fn atoi_value(s: &str) -> (i64, Option<Error>) {
    pair("Atoi", s, int(s.as_bytes(), 10, 0))
}

/// `strconv.ParseBool`.
pub fn parse_bool(s: &str) -> Result<bool> {
    match s {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Ok(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Ok(false),
        _ => Err(num_error("ParseBool", s, Fault::Syntax)),
    }
}

/// inf, infinity and nan in any case, with Go's rules for signs.
fn special(s: &[u8]) -> Option<f64> {
    let (neg, signed, t) = match s {
        [b'+', t @ ..] => (false, true, t),
        [b'-', t @ ..] => (true, true, t),
        _ => (false, false, s),
    };
    if t.eq_ignore_ascii_case(b"inf") || t.eq_ignore_ascii_case(b"infinity") {
        return Some(if neg {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    (!signed && t.eq_ignore_ascii_case(b"nan")).then_some(f64::NAN)
}

/// A float literal in parts.
struct Literal {
    /// The mantissa's digits without underscores, with their point.
    digits: String,
    /// The exponent, cut off after five digits as in Go.
    exp: i64,
    neg: bool,
    hex: bool,
}

/// Splits a literal; None when Go does not accept it.
fn read_float(s: &[u8]) -> Option<Literal> {
    let mut i = 0;
    let neg = s.first() == Some(&b'-');
    if neg || s.first() == Some(&b'+') {
        i = 1;
    }
    let hex = i + 2 < s.len() && s[i] == b'0' && lower(s[i + 1]) == b'x';
    if hex {
        i += 2;
    }
    let (mut underscores, mut dot, mut any) = (false, false, false);
    let mut digits = String::with_capacity(s.len() + 6);
    while i < s.len() {
        match s[i] {
            b'_' => underscores = true,
            b'.' if dot => break,
            b'.' => {
                dot = true;
                digits.push('.');
            }
            c if c.is_ascii_digit() || hex && c.is_ascii_hexdigit() => {
                any = true;
                digits.push(c as char);
            }
            _ => break,
        }
        i += 1;
    }
    if !any {
        return None;
    }
    let mut exp = 0i64;
    if i < s.len() && lower(s[i]) == if hex { b'p' } else { b'e' } {
        i += 1;
        let minus = s.get(i) == Some(&b'-');
        if minus || s.get(i) == Some(&b'+') {
            i += 1;
        }
        if !s.get(i)?.is_ascii_digit() {
            return None;
        }
        while i < s.len() && (s[i].is_ascii_digit() || s[i] == b'_') {
            if s[i] == b'_' {
                underscores = true;
            } else if exp < 10000 {
                exp = exp * 10 + (s[i] - b'0') as i64;
            }
            i += 1;
        }
        if minus {
            exp = -exp;
        }
    } else if hex {
        return None;
    }
    if i != s.len() || underscores && !underscore_ok(s) {
        return None;
    }
    Some(Literal {
        digits,
        exp,
        neg,
        hex,
    })
}

/// Go's `atofHex` with its mantissa scan; the value is unsigned.
fn hex_float(l: &Literal, bits: i64) -> (f64, Option<Fault>) {
    let (mantbits, expbits, bias) = if bits == 32 {
        (23u32, 8u32, -127i64)
    } else {
        (52, 11, -1023)
    };
    let (mut mant, mut trunc, mut nd, mut used, mut dp, mut dot) =
        (0u64, false, 0i64, 0i64, 0i64, false);
    for c in l.digits.bytes() {
        if c == b'.' {
            dot = true;
            dp = nd;
            continue;
        }
        if c == b'0' && nd == 0 {
            dp -= 1;
            continue;
        }
        nd += 1;
        if used < 16 {
            mant = mant << 4 | (c as char).to_digit(16).unwrap_or(0) as u64;
            used += 1;
        } else if c != b'0' {
            trunc = true;
        }
    }
    if !dot {
        dp = nd;
    }
    if mant == 0 {
        return (0.0, None);
    }
    let max_exp = (1 << expbits) + bias - 2;
    let min_exp = bias + 1;
    let mut exp = dp * 4 + l.exp - used * 4 + mantbits as i64;
    while mant >> (mantbits + 2) == 0 {
        mant <<= 1;
        exp -= 1;
    }
    mant |= trunc as u64;
    while mant >> (1 + mantbits + 2) != 0 {
        mant = mant >> 1 | mant & 1;
        exp += 1;
    }
    while mant > 1 && exp < min_exp - 2 {
        mant = mant >> 1 | mant & 1;
        exp += 1;
    }
    let mut round = mant & 3;
    mant >>= 2;
    round |= mant & 1;
    exp += 2;
    if round == 3 {
        mant += 1;
        if mant == 1 << (1 + mantbits) {
            mant >>= 1;
            exp += 1;
        }
    }
    if mant >> mantbits == 0 {
        exp = bias;
    }
    let mut fault = None;
    if exp > max_exp {
        mant = 1 << mantbits;
        exp = max_exp + 1;
        fault = Some(Fault::Range);
    }
    let b =
        mant & ((1 << mantbits) - 1) | (((exp - bias) & ((1 << expbits) - 1)) as u64) << mantbits;
    (
        if bits == 32 {
            f32::from_bits(b as u32) as f64
        } else {
            f64::from_bits(b)
        },
        fault,
    )
}

fn float(s: &[u8], bits: i64) -> (f64, Option<Fault>) {
    if let Some(f) = special(s) {
        return (f, None);
    }
    let Some(mut l) = read_float(s) else {
        return (0.0, Some(Fault::Syntax));
    };
    let (f, fault) = if l.hex {
        hex_float(&l, bits)
    } else {
        // Rust's parser rounds correctly for any number of digits.
        if l.exp != 0 {
            let _ = write!(l.digits, "e{}", l.exp);
        }
        let v = if bits == 32 {
            l.digits.parse::<f32>().map(f64::from)
        } else {
            l.digits.parse::<f64>()
        };
        match v {
            Ok(f) if f.is_infinite() => (f, Some(Fault::Range)),
            Ok(f) => (f, None),
            Err(_) => return (0.0, Some(Fault::Syntax)),
        }
    };
    (if l.neg { -f } else { f }, fault)
}

/// `strconv.ParseFloat`; an error has value `NumError`.
pub fn parse_float(s: &str, bits: i64) -> Result<f64> {
    result(parse_float_value(s, bits))
}

/// `strconv.ParseFloat` with the value Go returns beside an error: an
/// infinity when out of range, else 0.
pub fn parse_float_value(s: &str, bits: i64) -> (f64, Option<Error>) {
    pair("ParseFloat", s, float(s.as_bytes(), bits))
}

/// Decimal digits: 0.d1d2d3... times ten to the `dp`.
struct Digits {
    d: String,
    dp: i64,
}

/// Reads the digits from Rust's `{:e}` form of a finite positive number.
fn digits_of(e: &str) -> Digits {
    let (m, x) = e.split_once('e').unwrap_or((e, "0"));
    let d: String = m
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(char::from)
        .collect();
    let d = d.trim_end_matches('0').to_string();
    let dp = if d.is_empty() {
        0
    } else {
        x.parse::<i64>().unwrap_or(0) + 1
    };
    Digits { d, dp }
}

/// The shortest digits that read back as `a`, and as Go the even ones of
/// two that are equally near, where Rust takes the larger.
fn shortest(a: f64, bits: i64) -> Digits {
    if bits == 64
        && let Some(d) = few_decimals(a)
    {
        return d;
    }
    let mut d = digits_of(&if bits == 32 {
        format!("{:e}", a as f32)
    } else {
        format!("{a:e}")
    });
    let Some(n) = exact_ending_in_5(a) else {
        return d;
    };
    if n.to_string().len() != d.d.len() + 1 {
        return d;
    }
    let even = n / 10 + n / 10 % 2;
    let text = even.to_string();
    let e = format!("{text}e{}", d.dp - text.len() as i64);
    let same = if bits == 32 {
        e.parse() == Ok(a as f32)
    } else {
        e.parse() == Ok(a)
    };
    if same && text.len() == d.d.len() {
        d.d = text.trim_end_matches('0').to_string();
    }
    d
}

/// The digits of `a` when it has at most three decimals, as lengths do.
/// Decimals of up to 15 digits all read as different numbers, so one that
/// reads as `a` is the shortest that does: any shorter one would have the
/// same value. A quotient of two exact numbers is the number nearest to
/// it, as a decimal reads.
fn few_decimals(a: f64) -> Option<Digits> {
    if !(0.001..1e12).contains(&a) {
        return None;
    }
    let unit = [(0, 1.0), (1, 10.0), (2, 100.0), (3, 1000.0)];
    unit.into_iter().find_map(|(decimals, unit)| {
        let n = (a * unit).round();
        (n / unit == a).then(|| {
            let mut d = String::with_capacity(20);
            push_uint(&mut d, n as u64);
            let dp = d.len() as i64 - decimals;
            d.truncate(d.trim_end_matches('0').len());
            Digits { d, dp }
        })
    })
}

/// All significant digits of `a`, when they are few and end in 5: only
/// then can two shorter decimals be equally near.
fn exact_ending_in_5(a: f64) -> Option<u128> {
    let b = a.to_bits();
    let mant = b & ((1 << 52) - 1) | 1 << 52;
    let exp = (b >> 52) as i64 - 1075 + mant.trailing_zeros() as i64;
    let mant = (mant >> mant.trailing_zeros()) as u128;
    // a = mant * 2^exp with mant odd. As a decimal it is mant * 5^-exp
    // over a power of ten, or (mant / 5^exp) times one.
    match exp {
        -26..=-1 => Some(mant * 5u128.pow(-exp as u32)),
        0..=22 => {
            let p = 5u128.pow(exp as u32);
            (mant.is_multiple_of(p) && (mant / p).is_multiple_of(5)).then(|| mant / p)
        }
        _ => None,
    }
}

/// Appends d.ddde±dd with `prec` digits after the point.
fn exponent_form(out: &mut String, d: &Digits, prec: i64, letter: char) {
    let b = d.d.as_bytes();
    out.push(b.first().map_or('0', |&c| c as char));
    if prec > 0 {
        out.push('.');
        for i in 1..=prec as usize {
            out.push(b.get(i).map_or('0', |&c| c as char));
        }
    }
    let exp = if b.is_empty() { 0 } else { d.dp - 1 };
    let _ = write!(
        out,
        "{letter}{}{:02}",
        if exp < 0 { '-' } else { '+' },
        exp.abs()
    );
}

/// Appends ddd.ddd with `prec` digits after the point.
fn plain_form(out: &mut String, d: &Digits, prec: i64) {
    out.reserve((d.dp.max(1) + 1).saturating_add(prec.max(0)).clamp(0, 400) as usize);
    let digit = |i: i64| {
        if i < 0 {
            '0'
        } else {
            d.d.as_bytes().get(i as usize).map_or('0', |&c| c as char)
        }
    };
    if d.dp > 0 {
        (0..d.dp).for_each(|i| out.push(digit(i)));
    } else {
        out.push('0');
    }
    if prec > 0 {
        out.push('.');
        (0..prec).for_each(|i| out.push(digit(d.dp + i)));
    }
}

/// Appends `a`, which is not negative, with `prec` decimals and reports
/// true, when the digits fit exact integer arithmetic; nothing otherwise.
/// Coordinates are printed by the thousand, and std's exact formatting is
/// several times slower on short decimals.
fn fixed(out: &mut String, a: f64, prec: i64) -> bool {
    if !(0..=15).contains(&prec) || a >= (1u64 << 53) as f64 {
        return false;
    }
    let bits = a.to_bits();
    let (exp, frac) = ((bits >> 52) as i64, bits & ((1 << 52) - 1));
    // a = m / 2^shift, and shift is not negative below 2^53.
    let (m, shift) = if exp == 0 {
        (frac, 1074)
    } else {
        (frac | 1 << 52, 1075 - exp)
    };
    let unit = 10u64.pow(prec as u32);
    let scaled = m as u128 * unit as u128; // under 2^103
    let mut q = 0;
    if shift < 128 {
        q = scaled >> shift;
        let rest = scaled - (q << shift);
        let half = (1u128 << shift) >> 1;
        // Half to even; without a fraction there is nothing to round.
        if rest > 0 && (rest > half || rest == half && q & 1 == 1) {
            q += 1;
        }
    }
    // Most numbers printed fit u64, whose division is the machine's.
    let (int, dec) = match u64::try_from(q) {
        Ok(q) => (q / unit, q % unit),
        Err(_) => ((q / unit as u128) as u64, (q % unit as u128) as u64),
    };
    // The digits from the last to the first: 15 decimals, a point and an
    // integer part of at most 16.
    let mut text = [b'0'; 40];
    let mut at = text.len();
    let mut put = |c: u8| {
        at -= 1;
        text[at] = c;
    };
    let mut rest = dec;
    for _ in 0..prec {
        put(b'0' + (rest % 10) as u8);
        rest /= 10;
    }
    if prec > 0 {
        put(b'.');
    }
    rest = int;
    loop {
        put(b'0' + (rest % 10) as u8);
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    out.extend(text[at..].iter().map(|&c| char::from(c)));
    true
}

/// Appends the text of `f` as `format_float` gives it.
pub(crate) fn float_text(out: &mut String, f: f64, fmt: char, prec: i64, bits: i64) {
    let f = if bits == 32 { f as f32 as f64 } else { f };
    if f.is_nan() {
        return out.push_str("NaN");
    }
    if f.is_infinite() {
        return out.push_str(if f > 0.0 { "+Inf" } else { "-Inf" });
    }
    if f.is_sign_negative() {
        out.push('-');
    }
    let a = f.abs();
    let letter = if fmt.is_ascii_uppercase() { 'E' } else { 'e' };
    if prec < 0 {
        let d = shortest(a, bits);
        let nd = d.d.len() as i64;
        match fmt {
            'e' | 'E' => exponent_form(out, &d, (nd - 1).max(0), letter),
            'f' | 'F' => plain_form(out, &d, (nd - d.dp).max(0)),
            _ => {
                let exp = d.dp - 1;
                if !(-4..6).contains(&exp) {
                    exponent_form(out, &d, (nd - 1).max(0), letter);
                } else {
                    plain_form(out, &d, (nd - d.dp).max(0));
                }
            }
        }
        return;
    }
    match fmt {
        'e' | 'E' => exponent_form(
            out,
            &digits_of(&format!("{:.*e}", prec as usize, a)),
            prec,
            letter,
        ),
        'f' | 'F' if !fixed(out, a, prec) => {
            let _ = write!(out, "{:.*}", prec as usize, a);
        }
        'f' | 'F' => {}
        _ => {
            let prec = prec.max(1);
            let d = digits_of(&format!("{:.*e}", prec as usize - 1, a));
            let nd = d.d.len() as i64;
            let exp = d.dp - 1;
            let eprec = if prec > nd && nd >= d.dp { nd } else { prec };
            if exp < -4 || exp >= eprec {
                exponent_form(out, &d, (prec.min(nd) - 1).max(0), letter);
            } else {
                plain_form(out, &d, (nd - d.dp).max(0));
            }
        }
    }
}

/// `strconv.FormatFloat` for the formats e, E, f, g and G; `prec` -1 is
/// the shortest text that reads back as the same number.
pub fn format_float(f: f64, fmt: char, prec: i64, bits: i64) -> String {
    let mut s = String::new();
    float_text(&mut s, f, fmt, prec, bits);
    s
}

/// `strconv.AppendFloat`.
pub fn append_float(b: &mut Vec<u8>, f: f64, fmt: char, prec: i64, bits: i64) {
    b.extend_from_slice(format_float(f, fmt, prec, bits).as_bytes());
}

/// `strconv.FormatUint`.
pub fn format_uint(mut n: u64, base: i64) -> String {
    if base == 10 {
        return n.to_string();
    }
    let base = base.clamp(2, 36) as u64;
    let mut b = Vec::new();
    loop {
        b.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % base) as usize] as char);
        n /= base;
        if n == 0 {
            return b.iter().rev().collect();
        }
    }
}

/// `strconv.FormatInt`.
pub fn format_int(n: i64, base: i64) -> String {
    let s = format_uint(n.unsigned_abs(), base);
    if n < 0 { format!("-{s}") } else { s }
}

/// Appends n in decimal, as `write!` does, without a formatter.
pub fn push_uint(out: &mut String, n: u64) {
    let mut unit = 10u64.pow(n.checked_ilog10().unwrap_or(0));
    while unit > 0 {
        out.push(char::from(b'0' + (n / unit % 10) as u8));
        unit /= 10;
    }
}

/// `strconv.Itoa`.
pub fn itoa(n: i64) -> String {
    n.to_string()
}

/// `strconv.FormatBool`.
pub fn format_bool(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

/// `strconv.AppendInt`.
pub fn append_int(b: &mut Vec<u8>, n: i64, base: i64) {
    b.extend_from_slice(format_int(n, base).as_bytes());
}

/// `strconv.AppendUint`.
pub fn append_uint(b: &mut Vec<u8>, n: u64, base: i64) {
    b.extend_from_slice(format_uint(n, base).as_bytes());
}

/// `strconv.IsPrint`.
pub fn is_print(r: char) -> bool {
    unicode::is_print(r)
}

/// Appends `r` as it stands in a literal delimited by `quote`.
fn escape_rune(out: &mut String, r: char, quote: char) {
    match r {
        _ if r == quote || r == '\\' => {
            out.push('\\');
            out.push(r);
        }
        _ if unicode::is_print(r) => out.push(r),
        '\x07' => out.push_str("\\a"),
        '\x08' => out.push_str("\\b"),
        '\x0c' => out.push_str("\\f"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\x0b' => out.push_str("\\v"),
        _ => {
            let c = r as u32;
            let _ = match c {
                0..0x20 | 0x7F => write!(out, "\\x{c:02x}"),
                0x80..0x10000 => write!(out, "\\u{c:04x}"),
                _ => write!(out, "\\U{c:08x}"),
            };
        }
    }
}

/// `strconv.Quote`: `s` as a double-quoted Go string literal.
pub fn quote(s: &str) -> String {
    if let std::borrow::Cow::Owned(b) = crate::os::bytes(s) {
        return quote_bytes(&b);
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    s.chars().for_each(|r| escape_rune(&mut out, r, '"'));
    out.push('"');
    out
}

/// `strconv.Quote` of bytes that may not be UTF-8: an invalid byte is `\xNN`.
pub fn quote_bytes(s: &[u8]) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for (i, r, w) in utf8::runes(s) {
        if w == 1 && r == utf8::RUNE_ERROR {
            let _ = write!(out, "\\x{:02x}", s[i]);
        } else {
            escape_rune(&mut out, r, '"');
        }
    }
    out.push('"');
    out
}

/// `strconv.QuoteRune`: `r` as a single-quoted Go character literal.
pub fn quote_rune(r: char) -> String {
    let mut out = String::from("'");
    escape_rune(&mut out, r, '\'');
    out.push('\'');
    out
}

/// `strconv.AppendQuote`.
pub fn append_quote(b: &mut Vec<u8>, s: &str) {
    b.extend_from_slice(quote(s).as_bytes());
}

/// `strconv.UnquoteChar`: the value, whether it is a character rather
/// than a byte, and what follows it; None is Go's ErrSyntax.
fn unquote_char(s: &[u8], quote: u8) -> Option<(u32, bool, &[u8])> {
    let c = *s.first()?;
    if c == quote {
        return None;
    }
    if c >= 0x80 {
        let (r, w) = utf8::decode_rune(s);
        return Some((r as u32, true, &s[w..]));
    }
    if c != b'\\' {
        return Some((c as u32, false, &s[1..]));
    }
    let c = *s.get(1)?;
    let s = &s[2..];
    let number = |n: usize, radix: u32| {
        s.get(..n)?.iter().try_fold(0u32, |v, &b| {
            Some(
                v.wrapping_mul(radix)
                    .wrapping_add((b as char).to_digit(radix)?),
            )
        })
    };
    let simple = |v: u8| Some((v as u32, false, s));
    match c {
        b'a' => simple(7),
        b'b' => simple(8),
        b'f' => simple(12),
        b'n' => simple(b'\n'),
        b'r' => simple(b'\r'),
        b't' => simple(b'\t'),
        b'v' => simple(11),
        b'\\' => simple(b'\\'),
        b'\'' | b'"' if c == quote => simple(c),
        b'x' => Some((number(2, 16)?, false, &s[2..])),
        b'u' | b'U' => {
            let n = if c == b'u' { 4 } else { 8 };
            let r = char::from_u32(number(n, 16)?)?;
            Some((r as u32, true, &s[n..]))
        }
        b'0'..=b'7' => {
            let v = ((c - b'0') as u32) << 6 | number(2, 8)?;
            (v <= 255).then_some((v, false, &s[2..]))
        }
        _ => None,
    }
}

/// `strconv.Unquote` as bytes: `\xNN` can make text that is not UTF-8.
pub fn unquote_bytes(s: &str) -> Result<Vec<u8>> {
    unquoted(s.as_bytes()).ok_or_else(err_syntax)
}

fn unquoted(s: &[u8]) -> Option<Vec<u8>> {
    if s.len() < 2 {
        return None;
    }
    let quote = s[0];
    if quote == b'`' {
        let end = 1 + s[1..].iter().position(|&c| c == b'`')?;
        return (end + 1 == s.len())
            .then(|| s[1..end].iter().copied().filter(|&c| c != b'\r').collect());
    }
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let mut rest = &s[1..];
    let mut out = Vec::with_capacity(s.len());
    while !rest.is_empty() && rest[0] != quote {
        if rest[0] == b'\n' {
            return None;
        }
        let (v, multibyte, tail) = unquote_char(rest, quote)?;
        rest = tail;
        match char::from_u32(v) {
            Some(r) if multibyte => utf8::append_rune(&mut out, r),
            _ => out.push(v as u8),
        }
        if quote == b'\'' {
            break;
        }
    }
    (rest == [quote]).then_some(out)
}

/// `strconv.Unquote`; bytes that are not UTF-8 become U+FFFD.
pub fn unquote(s: &str) -> Result<String> {
    unquote_bytes(s).map(|b| utf8::lossy(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The integer path prints what std's exact formatting prints: ties go
    /// to even, and the limits of the path hold.
    /// few_decimals gives the digits the general way gives, for every
    /// number it takes.
    #[test]
    fn few_decimals_are_the_shortest() {
        let mut x = 88172645463325252u64;
        let mut taken = 0;
        for i in 0..200_000u64 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let near =
                (x % 1_000_000_007) as f64 / [1.0, 8.0, 10.0, 20.0, 100.0, 1000.0][i as usize % 6];
            for a in [
                near,
                near * 1.1,
                f64::from_bits(near.to_bits() + 1),
                i as f64 / 1000.0,
                f64::from_bits(x >> 1),
                near * 1e6,
            ] {
                if a.is_finite()
                    && let Some(d) = few_decimals(a)
                {
                    let want = digits_of(&format!("{a:e}"));
                    assert_eq!((d.d, d.dp), (want.d, want.dp), "{a}");
                    taken += 1;
                }
            }
        }
        assert!(taken > 400_000, "{taken}");
    }

    #[test]
    fn push_uint_is_display() {
        let powers = (0..20).map(|e| 10u64.pow(e));
        for n in powers.flat_map(|p| [p - 1, p, p + 1]).chain([u64::MAX]) {
            let mut s = String::from("n");
            push_uint(&mut s, n);
            assert_eq!(s, format!("n{n}"));
        }
    }

    #[test]
    fn fixed_matches_std() {
        let mut values = vec![
            0.0,
            0.5,
            1.5,
            2.5,
            0.125,
            0.375,
            1.005,
            0.0005,
            5e-324,
            1e-300,
            1e-40,
            9.999999,
            99.995,
            4503599627370495.5,
            9007199254740991.0,
        ];
        let mut s = 0x9e3779b97f4a7c15u64;
        for i in 0..200_000 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            values.push(match i % 4 {
                0 => (s >> 40) as f64 / 1000.0,
                1 => (s >> 44) as f64 / 64.0,
                2 => f64::from_bits(s >> 1),
                _ => (s >> 11) as f64 / (1u64 << 53) as f64,
            });
        }
        let mut taken = 0;
        for (i, &v) in values.iter().enumerate().filter(|(_, v)| v.is_finite()) {
            for prec in if i < 15 {
                0..=15
            } else {
                (i % 16) as i64..=(i % 16) as i64
            } {
                let mut got = String::new();
                if fixed(&mut got, v, prec) {
                    taken += 1;
                    assert_eq!(got, format!("{v:.*}", prec as usize), "{v:e} {prec}");
                } else {
                    assert!(got.is_empty() && v >= 9007199254740992.0);
                }
            }
        }
        assert!(taken > 150_000);
    }

    /// format_float prints what std prints, whichever path it takes, where
    /// a shortcut is easiest to get wrong: signed zeros, subnormals, exact
    /// ties at the last decimal, and from 2^53, where the integer path
    /// ends, to 1e21.
    #[test]
    fn float_edges_match_std() {
        let subnormal = f64::from_bits((1 << 52) - 1);
        let mut values = vec![
            0.0,
            5e-324,
            1e-320,
            subnormal,
            f64::MIN_POSITIVE,
            0.004,
            0.005,
            0.995,
            0.9999999999999999,
            f64::MAX,
        ];
        // An odd m over 2^(prec+1) lies halfway between two texts of prec
        // decimals.
        for prec in 0..=17 {
            values.extend(
                [1u64, 3, 5, 7, 1023, 1025, (1 << 40) + 1, (1 << 53) - 1]
                    .map(|m| m as f64 / (2u64 << prec) as f64),
            );
        }
        for near in [
            2f64.powi(52),
            2f64.powi(53),
            2f64.powi(54),
            2f64.powi(63),
            2f64.powi(64),
        ]
        .into_iter()
        .chain((15..=22).map(|e| 10f64.powi(e)))
        {
            values.extend([
                near.next_down(),
                near,
                near.next_up(),
                near + 2048.0,
                near / 3.0,
                near * 1.1,
            ]);
        }
        for v in values.iter().flat_map(|&v| [v, -v]) {
            for prec in 0..=17 {
                assert_eq!(
                    format_float(v, 'f', prec, 64),
                    format!("{v:.*}", prec as usize),
                    "{v:e} {prec}"
                );
            }
            // The shortest text reads back, and is as short as std's.
            let text = format_float(v, 'f', -1, 64);
            assert_eq!(
                text.parse::<f64>().unwrap().to_bits(),
                v.to_bits(),
                "{text}"
            );
            assert_eq!(text.len(), format!("{v}").len(), "{text}");
        }
    }

    #[test]
    fn quoting() {
        assert_eq!(
            quote("a\"\\\n\x07\x01\x7f\u{a0}é\u{200b}\u{e0001}'"),
            r#""a\"\\\n\a\x01\x7f\u00a0é\u200b\U000e0001'""#
        );
        assert_eq!(quote_bytes(b"a\xff\xe2\x82"), r#""a\xff\xe2\x82""#);
        assert_eq!(
            (quote_rune('\'').as_str(), quote_rune('"').as_str()),
            (r"'\''", "'\"'")
        );
        assert_eq!(unquote(r#""a\n\u00e9\x41\101""#).unwrap(), "a\néAA");
        assert_eq!(unquote("`a\r\\n`").unwrap(), "a\\n");
        for bad in [
            "",
            "\"",
            "a",
            "\"a",
            "'ab'",
            "\"a\nb\"",
            r#""\'""#,
            r#""\ud800""#,
            r#""\400""#,
            "\"a\"b",
        ] {
            assert_eq!(
                unquote(bad).unwrap_err().to_string(),
                "invalid syntax",
                "{bad:?}"
            );
        }
    }

    #[test]
    fn integers() {
        let e = parse_int("99999999999999999999", 10, 64).unwrap_err();
        assert_eq!(
            e.to_string(),
            "strconv.ParseInt: parsing \"99999999999999999999\": value out of range"
        );
        assert!(e.is(&err_range()) && e.with_as::<NumError, _>(|n| n.func == "ParseInt").unwrap());
        assert_eq!(parse_int_value("-129", 10, 8).0, -128);
        assert_eq!(parse_int("-9223372036854775808", 10, 64).unwrap(), i64::MIN);
        assert_eq!(parse_uint_value("4294967296", 10, 32).0, 4294967295);
        assert_eq!(parse_int("0x_1F", 0, 64).unwrap(), 31);
        assert_eq!(atoi("+7").unwrap(), 7);
        assert_eq!(
            atoi("1_0").unwrap_err().to_string(),
            "strconv.Atoi: parsing \"1_0\": invalid syntax"
        );
        assert!(parse_uint("+1", 10, 64).unwrap_err().is(&err_syntax()));
        assert_eq!(
            (format_int(-255, 16).as_str(), format_uint(35, 36).as_str()),
            ("-ff", "z")
        );
    }

    #[test]
    fn floats_in() {
        for (s, want) in [
            ("1.", 1.0),
            (".5e1", 5.0),
            ("+1E-2", 0.01),
            ("0x1p-2", 0.25),
            ("0x1.8P1", 3.0),
            ("-iNf", f64::NEG_INFINITY),
            ("Infinity", f64::INFINITY),
            ("0x_1p0", 1.0),
            ("1e-99999", 0.0),
            ("4.9e-324", 5e-324),
        ] {
            assert_eq!(parse_float(s, 64).unwrap(), want, "{s}");
        }
        for s in [
            "", ".", "1e", "0x1", "1_", "1__0", "+nan", "infin", "1 ", "e5", "0x.p1", "1.2.3",
        ] {
            assert!(parse_float(s, 64).unwrap_err().is(&err_syntax()), "{s}");
        }
        let (f, e) = parse_float_value("-1e400", 64);
        assert!(f == f64::NEG_INFINITY && e.unwrap().is(&err_range()));
        assert!(parse_float("3.5e38", 32).is_err() && parse_float("3.5e38", 64).is_ok());
    }

    #[test]
    fn floats_out() {
        for (f, fmt, prec, want) in [
            (0.1, 'f', -1, "0.1"),
            (1e21, 'f', -1, "1000000000000000000000"),
            (1e21, 'g', -1, "1e+21"),
            (1e5, 'g', -1, "100000"),
            (1234567.0, 'g', -1, "1.234567e+06"),
            (1e-5, 'g', -1, "1e-05"),
            (0.0001, 'g', -1, "0.0001"),
            (-0.0, 'g', -1, "-0"),
            (0.0, 'e', -1, "0e+00"),
            (1234.5, 'e', -1, "1.2345e+03"),
            (2.5, 'f', 0, "2"),
            (3.5, 'f', 0, "4"),
            (0.125, 'f', 2, "0.12"),
            (100.0, 'g', 3, "100"),
            (1000.0, 'g', 3, "1e+03"),
            (1234567.0, 'g', 6, "1.23457e+06"),
            (0.5, 'f', 3, "0.500"),
            (f64::INFINITY, 'f', 2, "+Inf"),
            (f64::NAN, 'g', 3, "NaN"),
            (0.0, 'g', 6, "0"),
            (9.96, 'g', 2, "10"),
            // Halfway between two shortest forms: the even digit.
            (2f64.powi(-25), 'e', -1, "2.9802322387695312e-08"),
        ] {
            assert_eq!(format_float(f, fmt, prec, 64), want);
        }
    }
}
