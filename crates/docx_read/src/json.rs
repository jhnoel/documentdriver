use gostd::json::Value;
use gostd::strconv::push_uint;
use gostd::strings::bytes::each_special;
use gostd::strings::push;
use std::collections::BTreeMap;

/// Object is a JSON object. Its keys are written in sorted (byte) order.
pub type Object = BTreeMap<String, Value>;

/// Builds an [`Object`] of the given members.
macro_rules! object {
    ($($k:expr => $v:expr),* $(,)?) => {
        $crate::Object::from([$(($k.to_string(), gostd::json::Value::from($v))),*])
    };
}
pub(crate) use object;

/// Encode writes v as JSON, pretty-printed with two-space indents or
/// compact. v may hold nil, bool,
/// string, the integer types, []any, []Object, []string and Object.
/// Strings escape only '"', '\\' and control characters (\b, \f, \n, \r,
/// \t, else \u00xx with lowercase hex); everything else is written as is.
pub fn encode(v: &Value, pretty: bool) -> gostd::Result<String> {
    let mut b = String::new();
    encode_(&mut b, v, pretty, 0)?;
    Ok(b)
}

/// encode writes v as JSON to builder b, reporting unsupported types.
pub(crate) fn encode_(b: &mut String, v: &Value, pretty: bool, depth: usize) -> gostd::Result<()> {
    match v {
        Value::Null => b.push_str("null"),
        Value::Bool(x) => b.push_str(if *x { "true" } else { "false" }),
        Value::Int(x) => {
            if *x < 0 {
                b.push('-');
            }
            push_uint(b, x.unsigned_abs());
        }
        // A section's length in points (points).
        Value::Number(x) => b.push_str(x),
        Value::String(x) => write_string(b, x),
        Value::Array(x) => return encode_array(b, x, pretty, depth),
        Value::Object(x) => return encode_object(b, x, pretty, depth),
        Value::Float(_) => gostd::bail!("read: cannot encode float64 as JSON"),
        Value::Raw(_) => gostd::bail!("read: cannot encode json.RawMessage as JSON"),
    }
    Ok(())
}

/// newline writes a newline and depth indent to builder b.
pub(crate) fn newline(b: &mut String, depth: usize) {
    b.push('\n');
    for _ in 0..depth {
        b.push_str("  ");
    }
}

/// encodeArray writes items as a JSON array, reporting an encoding error.
pub(crate) fn encode_array(
    b: &mut String,
    items: &[Value],
    pretty: bool,
    depth: usize,
) -> gostd::Result<()> {
    if items.is_empty() {
        b.push_str("[]");
        return Ok(());
    }
    b.push('[');
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            b.push(',');
        }
        if pretty {
            newline(b, depth + 1);
        }
        encode_(b, it, pretty, depth + 1)?;
    }
    if pretty {
        newline(b, depth);
    }
    b.push(']');
    Ok(())
}

/// encodeObject writes object members sorted by key as JSON, reporting errors.
pub(crate) fn encode_object(
    b: &mut String,
    o: &Object,
    pretty: bool,
    depth: usize,
) -> gostd::Result<()> {
    if o.is_empty() {
        b.push_str("{}");
        return Ok(());
    }
    b.push('{');
    encode_members(b, o, pretty, depth)?;
    if pretty {
        newline(b, depth);
    }
    b.push('}');
    Ok(())
}

/// encode_members writes the members of o, an object at depth, sorted by
/// key and separated, without what surrounds them.
pub(crate) fn encode_members(
    b: &mut String,
    o: &Object,
    pretty: bool,
    depth: usize,
) -> gostd::Result<()> {
    for (i, (k, v)) in o.iter().enumerate() {
        if i > 0 {
            b.push(',');
        }
        if pretty {
            newline(b, depth + 1);
        }
        write_string(b, k);
        b.push(':');
        if pretty {
            b.push(' ');
        }
        encode_(b, v, pretty, depth + 1)?;
    }
    Ok(())
}

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// writeString writes s as a quoted JSON string to builder b.
pub(crate) fn write_string(b: &mut String, s: &str) {
    b.reserve(s.len() + 2);
    b.push('"');
    let mut start = 0;
    let special = |c| c < 0x20 || c == b'"' || c == b'\\';
    each_special(s.as_bytes(), special, |i, c| {
        let short = match c {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            0x08 => "\\b",
            0x0c => "\\f",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            _ => "\\u00",
        };
        // c is ASCII, so both ends are character boundaries.
        push(b, &s[start..i]);
        push(b, short);
        if short.len() > 2 {
            b.push(HEX_DIGITS[usize::from(c >> 4)] as char);
            b.push(HEX_DIGITS[usize::from(c & 0xf)] as char);
        }
        start = i + 1;
    });
    push(b, &s[start..]);
    b.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An escape is found wherever it stands, beside others or alone.
    #[test]
    fn strings_escape_at_every_place() {
        for n in 0..50 {
            for (c, want) in [
                ("\"", "\\\""),
                ("\n", "\\n"),
                ("\x1f", "\\u001f"),
                ("\\\\", "\\\\\\\\"),
            ] {
                let (before, after) = ("é".repeat(n / 3), "x".repeat(50 - n));
                let mut got = String::new();
                write_string(&mut got, &[&before, c, &after].concat());
                assert_eq!(got, format!("\"{before}{want}{after}\""));
            }
        }
    }

    #[test]
    fn encode_matches_serde() {
        let v = object! {
            "b" => Vec::<Value>::new(), "a" => object! {}, "s" => "q\"\\\u{8}\u{c}\n\r\t\x01\x7f/<é😀\u{2028}", "n" => Value::Null,
            "i" => -3, "u" => 4u32, "t" => true, "l" => vec![Value::from(1), Value::from("x")],
        };
        assert_eq!(
            encode(&v.into(), false).unwrap(),
            "{\"a\":{},\"b\":[],\"i\":-3,\"l\":[1,\"x\"],\"n\":null,\"s\":\"q\\\"\\\\\\b\\f\\n\\r\\t\\u0001\x7f/<é😀\u{2028}\",\"t\":true,\"u\":4}"
        );
        let v = object! { "a" => vec![Value::from(1), object! { "k" => "v" }.into()], "e" => Vec::<Value>::new() };
        assert_eq!(
            encode(&v.into(), true).unwrap(),
            "{\n  \"a\": [\n    1,\n    {\n      \"k\": \"v\"\n    }\n  ],\n  \"e\": []\n}"
        );
        assert!(encode(&object! { "x" => 1.5 }.into(), false).is_err());
    }
}
