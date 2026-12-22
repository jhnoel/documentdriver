use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;

/// MinShownSizeTwips and MaxShownSizeTwips bound the w:sz values read
/// shows, as the length they store in twips (HpsMeasure): font-size from
/// 0.5pt to 100000pt.
pub const MIN_SHOWN_SIZE_TWIPS: i64 = 10;

pub const MAX_SHOWN_SIZE_TWIPS: i64 = 2000000;

/// RunFont is the font name a w:rFonts n gives the text read shows: its
/// w:ascii, else its w:hAnsi, as written. An empty name (blank, or only
/// quotes) names no font and is passed over. ok is false when n names
/// none.
pub fn run_font(n: impl Into<Option<Node>>) -> Option<Cow<'static, str>> {
    let n = n.into()?;
    ["ascii", "hAnsi"]
        .into_iter()
        .filter_map(|a| attr(n, a))
        .find(|v| !unquoted(v).is_empty())
}

/// unquoted returns font name v without the space, and then the quotes,
/// around it.
fn unquoted(v: &str) -> &str {
    gostd::strings::trim_func(v, gostd::unicode::is_space).trim_matches(['\'', '"'])
}

/// fontShown reports whether read can show font name v as a CSS
/// font-family: at most 127 bytes once trimmed of space and quotes, no
/// control characters, none of ; < > { } \ !, no url( and not "unset".
pub(crate) fn font_shown(v: &str) -> bool {
    let t = gostd::strings::trim_func(v, gostd::unicode::is_space);
    unquoted(v).len() <= 127
        && !t.contains(|r: char| gostd::unicode::is_control(r) || ";<>{}\\!".contains(r))
        && !ascii::lower(t).contains("url(")
        && !ascii::equal_fold(t, "unset")
}

/// BadRunValue returns, for a run property element n (a child of a
/// w:rPr) that read shows, why its value is one read cannot show: a value
/// outside its schema type, or one CSS cannot carry (a font size out of
/// range, a font name CSS cannot hold). It returns "" for a value read
/// shows and for every other element. Read and the write side's direct
/// formatting both leave a bad value out, property by property, and keep
/// the run's other properties: the text shows what it inherits.
pub fn bad_run_value(n: impl Into<Option<Node>>) -> &'static str {
    // By local name, as read collects run properties.
    let Some(n) = n.into().filter(|&n| is_element(n)) else {
        return "";
    };
    let bad = |ctype: &str, val: &str| ooxml_schema::check_attr(ctype, "val", val).is_err();
    let stored = attr(n, "val");
    let (has, val) = (stored.is_some(), stored.as_deref().unwrap_or(""));
    match n.local() {
        "b" | "i" | "strike" if has && bad("w:CT_OnOff", val) => "not an on/off value",
        "u" if has && !matches!(val, "0" | "false" | "off") && bad("w:CT_Underline", val) => {
            "not an underline style"
        }
        "vertAlign" if bad("w:CT_VerticalAlignRun", val) => "not a vertical alignment",
        "color" if bad("w:CT_Color", val) => "not a color (six hex digits or auto)",
        "highlight" if bad("w:CT_Highlight", val) => "not a highlight color",
        "sz" if !hps_measure(val)
            .is_some_and(|t| (MIN_SHOWN_SIZE_TWIPS..=MAX_SHOWN_SIZE_TWIPS).contains(&t)) =>
        {
            "not a font size read can show (0.5pt to 100000pt)"
        }
        "rFonts" if run_font(n).is_some_and(|name| !font_shown(&name)) => {
            "a font name CSS cannot hold"
        }
        _ => "",
    }
}

/// BadRunValueShown is how a note names a bad run property value n: its
/// element and the value, the font name for a w:rFonts.
pub fn bad_run_value_shown(n: Node) -> String {
    let local = n.local();
    let v = if local == "rFonts" {
        run_font(n).unwrap_or_default()
    } else {
        attr_or(n, "val")
    };
    format!("w:{local} \"{v}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_names() {
        assert_eq!(unquoted(" '\"Arial\"' "), "Arial");
        assert_eq!(unquoted(" '' "), "");
        assert!(font_shown(&format!("'{}'", "a".repeat(127))));
        assert!(!font_shown(&"a".repeat(128)));
        for v in ["a;b", "a\\b", "a\u{7f}b", "URL(x)", " UnSet "] {
            assert!(!font_shown(v), "{v:?}");
        }
        assert!(font_shown("'unset'"));
    }
}
