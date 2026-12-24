//! List attributes read writes (rulings B14, B18, B19): data-list names
//! the numbering definition a list belongs to (its w:numId, a decimal
//! from 1 to 2147483647), data-level the level in it, data-format its
//! number format when type cannot say it and data-level-text the level's
//! number text as stored (%n standing for level n's number). They are
//! lowered onto the list's paragraphs for the list builder; a value that
//! cannot be built is refused at the attribute (AttrError). data-marker
//! is derived from the level text and ignored on input.

use crate::*;
use gostd::strconv::quote;

/// maxListLevel is the last level of a numbering definition (w:ilvl 0..8).
pub(crate) const MAX_LIST_LEVEL: u32 = 8;

impl Lower<'_> {
    /// listAttributes completes li, a list element n's list (its id, format
    /// and start set) with its level, data-list, data-format, data-level-text
    /// and whether its start was given.
    pub(crate) fn list_attributes(&self, n: &htmlx::Node, mut li: List) -> gostd::Result<List> {
        if let Some(outer) = self.lists.last() {
            (li.parent, li.level) = (outer.id, outer.level + 1);
        }
        if let Some(v) = n.attr("data-level") {
            let Some(level) = parse_u32(v).filter(|lv| (1..=MAX_LIST_LEVEL + 1).contains(lv))
            else {
                return Err(attr_err(
                    "data-level",
                    format!(
                        "{} is not a list level: data-level is a whole number from 1 to 9",
                        quote(v)
                    ),
                ));
            };
            li.level = i64::from(level) - 1;
        }
        if let Some(v) = n.attr("data-format") {
            li.format = list_format(n, &li.format, v)?;
        }
        if let Some(v) = n.attr("data-list") {
            if !list_number(v) {
                return Err(attr_err(
                    "data-list",
                    format!(
                        "{} is not a list number: data-list is the number read shows, a decimal from 1 to 2147483647 without leading zeros; leave it out for a list of its own",
                        quote(v)
                    ),
                ));
            }
            li.key = some(v.to_string());
        }
        if let Some(v) = n.attr("data-level-text") {
            check_level_text(v, li.level)?;
            li.level_text = some(v.to_string());
        }
        li.start_set = has_attr(n, "start");
        Ok(li)
    }
}

/// ListNumber reports whether s is a list number data-list may carry: a
/// w:numId as Word writes one, a decimal from 1 to 2147483647 with no
/// sign and no leading zero.
pub fn list_number(s: &str) -> bool {
    s.bytes().all(|c| c.is_ascii_digit()) && !s.starts_with('0') && s.parse::<i32>().is_ok()
}

/// checkLevelText checks data-level-text v of a list at level (0..8):
/// XML characters only, and the rule model.LevelTextFault states for a
/// new level text, the one list.set's levels[].label is checked by
/// (rulings B23, B26): placeholders %1 up to the list's own level; %0, a
/// deeper placeholder and a % before no digit are refused.
pub(crate) fn check_level_text(v: &str, level: i64) -> gostd::Result<()> {
    let fail = |msg: &str| Err(attr_err("data-level-text", format!("{} {msg}", quote(v))));
    if !ooxml_xmlscan::valid_chars(v) {
        return fail("holds a character a document cannot store");
    }
    match docx_model::level_text_fault(v, level) {
        Some(msg) => fail(&msg),
        None => Ok(()),
    }
}

/// listFormat is the number format of list element n, whose tag and type
/// give format, with data-format v: a format of w:ST_NumberFormat, on an
/// <ol> other than bullet, agreeing with a type other than "1".
pub(crate) fn list_format(n: &htmlx::Node, format: &str, v: &str) -> gostd::Result<String> {
    let fail = |msg: &str| Err(attr_err("data-format", format!("{} {msg}", quote(v))));
    if n.tag == "ul" {
        if v != "bullet" {
            return fail("is a number format, for an <ol>: a <ul> is bulleted");
        }
        return Ok(format.to_string());
    }
    if v == "bullet" {
        return fail("is not a number format: a bulleted list is a <ul>");
    }
    if !ooxml_schema::enum_("w:ST_NumberFormat").contains(&v) {
        return fail("is not a number format of WordprocessingML (w:ST_NumberFormat)");
    }
    match n.attr("type") {
        Some(t) if t != "1" && v != format => fail(&format!(
            "disagrees with type={} ({format}): give one of them",
            quote(t)
        )),
        _ => Ok(v.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Levels count from 1 to 9; nothing else is one.
    #[test]
    fn levels() {
        for (level, good) in [
            ("0", false),
            ("1", true),
            ("9", true),
            ("10", false),
            ("-1", false),
            ("", false),
        ] {
            let html = format!(r#"<ol data-level="{level}"><li>x</li></ol>"#);
            let got = crate::parse_document(&html, None);
            assert_eq!(got.is_ok(), good, "{level}");
            if let Err(e) = got {
                assert!(e.to_string().contains("from 1 to 9"), "{e}");
            }
        }
    }

    #[test]
    fn list_numbers() {
        for (s, want) in [
            ("1", true),
            ("2147483647", true),
            ("2147483648", false),
            ("0", false),
            ("01", false),
            ("+1", false),
            ("", false),
            ("1a", false),
        ] {
            assert_eq!(list_number(s), want, "{s}");
        }
    }
}
