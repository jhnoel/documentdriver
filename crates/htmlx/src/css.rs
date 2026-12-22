use gostd::{Result, strconv};

gostd::sentinel! {
    /// ErrQuotedName is returned by QuotedName for a value that is not one
    /// quoted CSS string.
    pub fn err_quoted_name = "want one quoted name"
}

/// QuotedName reads a CSS value that is exactly one quoted string, in
/// single or double quotes, with backslash escapes ("\'" is a quote; a
/// backslash before any other character keeps that character): the form pptx and
/// vsdx write font-family in ('Calibri', 'O\'Neil'). Anything before or
/// after the closing quote is ErrQuotedName. It does not trim spaces.
pub fn quoted_name(v: &str) -> Result<String> {
    let mut chars = v.chars();
    let Some(q @ ('\'' | '"')) = chars.next() else {
        return Err(err_quoted_name());
    };
    let mut b = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' {
            // A backslash that ends the value stands for itself; the value
            // is refused all the same, for want of a closing quote.
            b.push(chars.next().unwrap_or(c));
        } else if c == q {
            return if chars.next().is_none() {
                Ok(b)
            } else {
                Err(err_quoted_name())
            };
        } else {
            b.push(c);
        }
    }
    Err(err_quoted_name())
}

/// Measure reads a CSS number with the unit suffix unit ("pt", "%", ""):
/// decimal digits with at most one point and at least one digit, a
/// leading minus only when neg; no exponent, no plus sign, no spaces. It
/// returns None for anything else and for a value that does not fit an
/// f64.
pub fn measure(v: &str, unit: &str, neg: bool) -> Option<f64> {
    let s = v.strip_suffix(unit)?;
    let body = match s.strip_prefix('-') {
        Some(_) if !neg => return None,
        Some(body) => body,
        None => s,
    };
    let (mut dot, mut digit) = (false, false);
    for c in body.bytes() {
        match c {
            b'.' if !dot => dot = true,
            b'0'..=b'9' => digit = true,
            _ => return None,
        }
    }
    if !digit {
        return None;
    }
    strconv::parse_float(s, 64).ok()
}
