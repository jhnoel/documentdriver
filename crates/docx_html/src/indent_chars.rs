use crate::*;
use gostd::strconv::quote;
use gostd::strings::trim_space;
use std::collections::BTreeMap;

/// IndentCharsAttr is the paragraph attribute that holds character-unit
/// indents: "left:2;first-line:-1.5", read's form of w:ind's w:leftChars
/// (w:startChars), w:rightChars (w:endChars), w:firstLineChars and
/// w:hangingChars (a negative first-line), each the stored hundredths of
/// a character divided by 100.
pub const INDENT_CHARS_ATTR: &str = "data-indent-chars";

/// IndentChars is a paragraph's character-unit indents (IndentCharsAttr),
/// each in hundredths of a character: the start margin, the end margin
/// and the first line (negative for a hanging indent).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IndentChars {
    pub left: Opt<i64>,
    pub right: Opt<i64>,
    pub first_line: Opt<i64>,
}

/// AttrError is a refusal of an attribute's value, named by the
/// attribute: an operation reports it at its html field's @attribute
/// (contract §2: ops[n].html@data-indent-chars).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttrError {
    pub attr: String,
    pub msg: String,
}

impl gostd::ErrorValue for AttrError {
    fn message(&self) -> String {
        format!("{}: {}", self.attr, self.msg)
    }
}

/// attr_err is an AttrError refusing attribute attr with msg.
pub(crate) fn attr_err(attr: &str, msg: String) -> gostd::Error {
    gostd::Error::of(AttrError {
        attr: attr.to_string(),
        msg,
    })
}

/// indentCharsErr is a refusal of a data-indent-chars value.
pub(crate) fn indent_chars_err(msg: impl Into<String>) -> gostd::Error {
    attr_err(INDENT_CHARS_ATTR, msg.into())
}

/// ParseIndentChars parses a data-indent-chars value: one or more
/// "key:number" separated by ";" (a trailing ";" and spaces around each
/// part allowed), the keys left, right and first-line each at most once,
/// the number a decimal of at most two fraction digits (hundredths of a
/// character, w:leftChars's unit) within the 32-bit range Word stores.
pub fn parse_indent_chars(s: &str) -> gostd::Result<IndentChars> {
    let mut out = IndentChars::default();
    let s = match s.rsplit_once(';') {
        Some((head, last)) if trim_space(last).is_empty() => head,
        _ => s,
    };
    for part in s.split(';') {
        let pair = part
            .split_once(':')
            .map(|(k, v)| (trim_space(k), trim_space(v)));
        let Some((key, num)) = pair.filter(|(k, _)| !k.is_empty()) else {
            return Err(indent_chars_err(
                "is key:number pairs separated by ; (left:2;first-line:-1.5)",
            ));
        };
        let slot = match key {
            "left" => &mut out.left,
            "right" => &mut out.right,
            "first-line" => &mut out.first_line,
            _ => {
                return Err(indent_chars_err(format!(
                    "unknown key {}; the keys are left, right and first-line",
                    quote(key)
                )));
            }
        };
        if slot.ok {
            return Err(indent_chars_err(format!("key {key} is given twice")));
        }
        let Some(v) = parse_hundredths(num) else {
            return Err(indent_chars_err(format!(
                "{key}: {} is not a number of characters in hundredths (2, 1.5, -0.25)",
                quote(num)
            )));
        };
        *slot = some(v);
    }
    Ok(out)
}

/// parseHundredths parses -?[0-9]+(\.[0-9]{1,2})? as hundredths, false
/// for anything else or a value outside the 32-bit range.
pub(crate) fn parse_hundredths(s: &str) -> Option<i64> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let (abs, neg) = match s.strip_prefix('-') {
        Some(abs) => (abs, true),
        None => (s, false),
    };
    let (whole, frac) = match abs.split_once('.') {
        Some((whole, frac)) => (whole, Some(frac)),
        None => (abs, None),
    };
    if !digits(whole) || whole.len() > 10 || frac.is_some_and(|f| !digits(f) || f.len() > 2) {
        return None;
    }
    // At most ten digits and two: no overflow.
    let v = whole.parse::<i64>().ok()? * 100
        + format!("{:0<2}", frac.unwrap_or("")).parse::<i64>().ok()?;
    let v = if neg { -v } else { v };
    i32::try_from(v).ok().map(i64::from)
}

/// checkIndentChars checks a paragraph's data-indent-chars value s
/// against its inline style css (checked by ParagraphProperties; ""
/// for none): the value parses, and no indent is given both ways, in
/// characters and as a length.
pub(crate) fn check_indent_chars(s: &str, css: &str) -> gostd::Result<()> {
    let ic = parse_indent_chars(s)?;
    let decls = declarations(css)?;
    // Each key with the paragraph CSS property that states the same
    // indent as a length.
    for (key, property, set) in [
        ("left", "margin-left", ic.left.ok),
        ("right", "margin-right", ic.right.ok),
        ("first-line", "text-indent", ic.first_line.ok),
    ] {
        if set && decls.iter().any(|d| d.name == property) {
            return Err(indent_chars_err(format!(
                "{key} is given both in characters and as {property}; give each indent one way"
            )));
        }
    }
    Ok(())
}

/// indentCharsInto adds to the w:ind attributes indent (by name) those
/// of ic, each named as side names it (model.Side: w:startChars in a
/// Strict part): a first line of zero or more is w:firstLineChars, a
/// negative one w:hangingChars of its magnitude.
pub(crate) fn indent_chars_into(
    indent: &mut BTreeMap<String, i64>,
    ic: IndentChars,
    side: &dyn Fn(&str) -> String,
) {
    if ic.left.ok {
        indent.insert(side("leftChars"), ic.left.v);
    }
    if ic.right.ok {
        indent.insert(side("rightChars"), ic.right.v);
    }
    if ic.first_line.ok {
        let (name, v) = if ic.first_line.v < 0 {
            ("hangingChars", ic.first_line.v.wrapping_neg())
        } else {
            ("firstLineChars", ic.first_line.v)
        };
        indent.insert(name.to_string(), v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indent_chars_values() {
        let ic = parse_indent_chars(" left : 2 ;first-line:-1.5; ").expect("parses");
        assert_eq!(
            ic,
            IndentChars {
                left: some(200),
                right: Opt::default(),
                first_line: some(-150)
            }
        );
        for (input, want) in [
            (
                "",
                "data-indent-chars: is key:number pairs separated by ; (left:2;first-line:-1.5)",
            ),
            (
                ";;",
                "data-indent-chars: is key:number pairs separated by ; (left:2;first-line:-1.5)",
            ),
            (
                "top:1",
                "data-indent-chars: unknown key \"top\"; the keys are left, right and first-line",
            ),
            (
                "left:1;left:2",
                "data-indent-chars: key left is given twice",
            ),
            (
                "left:1.234",
                "data-indent-chars: left: \"1.234\" is not a number of characters in hundredths (2, 1.5, -0.25)",
            ),
        ] {
            assert_eq!(
                parse_indent_chars(input).expect_err(input).to_string(),
                want
            );
        }
        assert_eq!(parse_hundredths("-21474836.48"), Some(-2147483648));
        assert_eq!(parse_hundredths("0.5"), Some(50));
        for bad in ["21474836.48", "1.", ".5", "+1", "--1", "99999999999"] {
            assert_eq!(parse_hundredths(bad), None, "{bad}");
        }
    }
}
