use gostd::big::{Int, Rat};

/// maxExactDigits bounds the stored values exactShift takes: a plain
/// decimal of at most this many characters (Visio writes at most 17
/// significant digits), so the exact sum stays small.
pub(crate) const MAX_EXACT_DIGITS: usize = 40;

/// exactShift returns the stored value v + plus - minus computed
/// exactly, in the shortest plain decimal form ("3.09375", "-0.5",
/// "0"); ok is false when any of the three is not a plain decimal
/// ([-]digits[.digits], at most maxExactDigits characters), and the
/// caller computes in floats. Group cells moved by a group's
/// translation go through it, so moving a member into a group and back
/// out gives its stored value back byte for byte (hunt3 finding 10).
pub(crate) fn exact_shift(v: &str, plus: &str, minus: &str) -> Option<String> {
    let rat = |s: &str| {
        if plain_decimal(s) {
            Rat::set_string(s)
        } else {
            None
        }
    };
    let sum = rat(v)?.add(&rat(plus)?).add(&rat(minus)?.neg());
    decimal_string(&sum)
}

/// plainDecimal reports whether s is [-]digits[.digits] with at least
/// one digit and at most maxExactDigits characters.
pub(crate) fn plain_decimal(s: &str) -> bool {
    if s.len() > MAX_EXACT_DIGITS {
        return false;
    }
    let (mut digits, mut dot) = (0, false);
    for c in s.strip_prefix('-').unwrap_or(s).bytes() {
        match c {
            b'0'..=b'9' => digits += 1,
            b'.' if !dot => dot = true,
            _ => return false,
        }
    }
    digits > 0
}

/// decimalString formats r, a sum of plain decimals, as its exact
/// shortest decimal (the fewest places that hold it exactly, so no
/// trailing zero); ok is false when r has no decimal form of at most
/// maxExactDigits places.
pub(crate) fn decimal_string(r: &Rat) -> Option<String> {
    let ten = Int::new(10);
    let mut scale = Int::new(1);
    for places in 0..=MAX_EXACT_DIGITS {
        if scale.rem(r.denom()).sign() == 0 {
            return Some(r.float_string(places));
        }
        scale = scale.mul(&ten);
    }
    None
}

/// groupOrigin returns the exact lower-left corner of a group's local
/// space in its container, PinX - LocPinX and PinY - LocPinY from the
/// stored values pin and loc, when the group is neither turned nor
/// flipped (its transform t is then that translation alone); ok is
/// false otherwise or when a value is not a plain decimal.
pub(crate) fn group_origin(
    t: &vsdx_place::Transform,
    pin_x: &str,
    pin_y: &str,
    loc_x: &str,
    loc_y: &str,
) -> Option<[String; 2]> {
    if t.angle != 0.0 || t.flip_x || t.flip_y {
        return None;
    }
    Some([
        exact_shift(pin_x, "0", loc_x)?,
        exact_shift(pin_y, "0", loc_y)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use gostd::strconv::format_float;

    /// exact_shift's rows (exact sums in the shortest decimal, refusals of
    /// what is not a plain decimal) and its round trip.
    #[test]
    fn exact_shift_rows() {
        for (v, plus, minus, want) in [
            ("3.631840585988066", "0", "0", Some("3.631840585988066")),
            ("0.1", "0.2", "0", Some("0.3")),
            ("1.5", "0", "1.5", Some("0")),
            ("-0.25", "0", "0.5", Some("-0.75")),
            ("2.50", "0", "0", Some("2.5")),
            (".5", "1.", "0", Some("1.5")),
            ("1E-3", "0", "0", None),
            ("1/3", "0", "0", None),
            ("", "0", "0", None),
            ("-", "0", "0", None),
            ("1.2.3", "0", "0", None),
            (
                "0.12345678901234567890123456789012345678901",
                "0",
                "0",
                None,
            ),
        ] {
            assert_eq!(
                exact_shift(v, plus, minus).as_deref(),
                want,
                "{v} + {plus} - {minus}"
            );
        }
        let mut x = 0.1f64;
        for i in 0..500 {
            x = x * 3.7 + 0.123456789;
            while x > 20.0 {
                x -= 19.75;
            }
            let text = |f: f64| format_float(f, 'f', -1, 64);
            let (v, a, b) = (text(x), text(x / (f64::from(i % 7) + 1.3)), text(x / 3.1));
            let there = exact_shift(&v, &a, &b).unwrap();
            assert_eq!(exact_shift(&there, &b, &a), Some(v));
        }
    }
}
