use crate::*;
use cli::{Encoded, PlanStruct};
use gostd::strconv;

impl Plan {
    /// CanonicalJSON is the plan's canonical JSON: keys sorted, nulls left
    /// out, values normalised, Points as an integer when whole, SignedPoints
    /// and other floats as formatFloat writes them, no HTML or U+2028/U+2029
    /// escaping. Its hash, without the redline fields (SeedJSON), seeds the
    /// ids an apply makes, so a change to these bytes changes the ids of every
    /// output. The plan must come from
    /// ParsePlan or NewPlan.
    pub fn canonical_json(&self) -> String {
        let mut b = String::new();
        write_canonical(&mut b, &self.encode_struct());
        b
    }

    /// SeedJSON is the canonical JSON whose hash seeds the ids an apply makes:
    /// the plan's without its redline fields, so the same edits get the same
    /// ids however they are marked.
    pub fn seed_json(&self) -> String {
        let mut v = self.encode_struct();
        drop_member(&mut v, "redline");
        if let Encoded::Object(members) = &mut v {
            for (key, val) in members {
                if let ("ops", Encoded::Array(ops)) = (key.as_str(), val) {
                    for op in ops {
                        drop_member(op, "redline");
                    }
                }
            }
        }
        let mut b = String::new();
        write_canonical(&mut b, &v);
        b
    }
}

/// drop removes the members named key from object v.
fn drop_member(v: &mut Encoded, key: &str) {
    if let Encoded::Object(members) = v {
        members.retain(|(k, _)| k != key);
    }
}

/// writeCanonical writes v compactly, object members sorted by key.
pub(crate) fn write_canonical(b: &mut String, v: &Encoded) {
    match v {
        Encoded::Null => b.push_str("null"),
        Encoded::Bool(x) => b.push_str(if *x { "true" } else { "false" }),
        Encoded::U64(x) => b.push_str(&x.to_string()),
        Encoded::I64(x) => b.push_str(&x.to_string()),
        Encoded::F64(x) => b.push_str(&format_float(*x)),
        Encoded::String(s) => write_string(b, s),
        Encoded::Array(items) => {
            b.push('[');
            for (i, e) in items.iter().enumerate() {
                if i > 0 {
                    b.push(',');
                }
                write_canonical(b, e);
            }
            b.push(']');
        }
        Encoded::Object(members) => {
            let mut ms: Vec<&(String, Encoded)> = members
                .iter()
                .filter(|(_, val)| !matches!(val, Encoded::Null))
                .collect();
            ms.sort_by(|x, y| x.0.cmp(&y.0));
            b.push('{');
            for (i, (key, val)) in ms.into_iter().enumerate() {
                if i > 0 {
                    b.push(',');
                }
                write_string(b, key);
                b.push(':');
                write_canonical(b, val);
            }
            b.push('}');
        }
    }
}

/// writeString quotes s, escaping only '"', '\\' and control
/// characters.
pub(crate) fn write_string(b: &mut String, s: &str) {
    b.push('"');
    for c in s.chars() {
        match c {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            '\u{8}' => b.push_str("\\b"),
            '\u{c}' => b.push_str("\\f"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            c if c < ' ' => b.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => b.push(c),
        }
    }
    b.push('"');
}

/// formatFloat formats a finite float64 for CanonicalJSON: the shortest round-trip digits, positional when the
/// decimal exponent is in -5..=15 (whole values end in ".0"), otherwise
/// scientific with an explicit exponent sign ("1e+16", "1.5e-7").
pub(crate) fn format_float(f: f64) -> String {
    if f == 0.0 {
        return if f.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let mut b = String::new();
    if f < 0.0 {
        b.push('-');
    }
    let sci = strconv::format_float(f.abs(), 'e', -1, 64); // d.ddde±XX
    let Some((mant, exp)) = sci
        .split_once('e')
        .and_then(|(m, e)| Some((m, e.parse::<i64>().ok()?)))
    else {
        return sci; // unreachable for a finite number
    };
    let digits = mant.replacen('.', "", 1);
    let n = digits.len() as i64;
    let zeros = |k: i64| "0".repeat(k.max(0) as usize);
    match exp {
        -5..=15 if n - 1 <= exp => {
            b.push_str(&digits);
            b.push_str(&zeros(exp + 1 - n));
            b.push_str(".0");
        }
        0..=15 => {
            let (whole, part) = digits.split_at(exp as usize + 1);
            b.push_str(&format!("{whole}.{part}"));
        }
        -5..=-1 => {
            b.push_str("0.");
            b.push_str(&zeros(-exp - 1));
            b.push_str(&digits);
        }
        _ => {
            let (whole, part) = digits.split_at(1);
            b.push_str(whole);
            if n > 1 {
                b.push('.');
                b.push_str(part);
            }
            b.push_str(&format!(
                "e{}{}",
                if exp >= 0 { '+' } else { '-' },
                exp.abs()
            ));
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_floats() {
        for (f, want) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (1.5, "1.5"),
            (72.0, "72.0"),
            (0.05, "0.05"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.5e16, "1.5e+16"),
            (1e-5, "0.00001"),
            (1e-6, "1e-6"),
            (1.25e-7, "1.25e-7"),
            (123456789012345.6, "123456789012345.6"),
            (4.611686018427388e17, "4.611686018427388e+17"),
            (-2.5, "-2.5"),
            (1e300, "1e+300"),
        ] {
            assert_eq!(format_float(f), want, "{f:e}");
        }
    }

    #[test]
    fn writes_members_sorted_and_strings_unescaped() {
        let v = Encoded::Object(vec![
            (
                "b".into(),
                Encoded::String("<&>\u{2028}é\"\\\n\t\r\u{8}\u{c}\u{1}\u{7f}".into()),
            ),
            ("n".into(), Encoded::Null),
            (
                "a".into(),
                Encoded::Array(vec![
                    Encoded::Null,
                    Encoded::I64(-1),
                    Encoded::U64(2),
                    Encoded::Bool(true),
                ]),
            ),
        ]);
        let mut b = String::new();
        write_canonical(&mut b, &v);
        assert_eq!(
            b,
            "{\"a\":[null,-1,2,true],\"b\":\"<&>\u{2028}é\\\"\\\\\\n\\t\\r\\b\\f\\u0001\u{7f}\"}"
        );
    }
}
