use gostd::{Result, strconv};

gostd::sentinel! {
    /// ErrQuotedName is returned by QuotedName for a value that is not one
    /// quoted CSS string.
    pub fn err_quoted_name = "want one quoted name"
}

/// QuotedName reads a CSS value that is exactly one quoted string, in
/// single or double quotes, with backslash escapes ("\'" is a quote, a line
/// break is as QuoteName writes it, and a backslash before anything else
/// keeps the character that follows): the form pptx and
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
            if let Some((r, rest)) = line_break(chars.as_str()) {
                b.push(r);
                chars = rest.chars();
                continue;
            }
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

/// line_break reads what follows the backslash of a line break's escape,
/// as QuoteName writes it: the line break, and the text after the escape.
fn line_break(s: &str) -> Option<(char, &str)> {
    [("a ", '\n'), ("c ", '\x0c'), ("d ", '\r')]
        .into_iter()
        .find_map(|(esc, r)| Some((r, s.strip_prefix(esc)?)))
}

/// QuoteName writes s as one single-quoted CSS string, which QuotedName
/// reads back as s and which no content of s can end early: a quote, a
/// backslash and the line breaks of CSS are escaped.
pub fn quote_name(s: &str) -> String {
    let mut b = String::with_capacity(s.len() + 2);
    b.push('\'');
    for c in s.chars() {
        match c {
            '\\' | '\'' => b.extend(['\\', c]),
            '\n' => b.push_str("\\a "),
            '\x0c' => b.push_str("\\c "),
            '\r' => b.push_str("\\d "),
            _ => b.push(c),
        }
    }
    b.push('\'');
    b
}

/// VarRef writes a reference to the CSS variable name, var(--accent1). It
/// is None for a name that is not of ASCII letters, digits and hyphens
/// alone, which could say more than a name.
pub fn var_ref(name: &str) -> Option<String> {
    (!name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
        .then(|| format!("var(--{name})"))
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
