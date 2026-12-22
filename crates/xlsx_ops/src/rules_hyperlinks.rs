use crate::*;
use xlsx_formula::RangeKind;

/// range.set_hyperlink's and range.delete_hyperlink's rules.
///
/// A url's scheme is judged when the op runs (SafeLinkURL, rulings F3
/// and R5): a url the link at at already stores is kept whatever it is
/// (rulings R4), so only the target tells a kept url from a new one.
/// The plan checks only that a url is a text the sheet can hold.
pub(crate) fn set_hyperlink_rules() -> Vec<Rule> {
    let bad_text = |s: &Option<String>| s.as_ref().is_some_and(|s| !link_text(s));
    vec![
        rule(
            "at must be a cell or an area, not whole rows or columns",
            "at",
            |o: &RangeSetHyperlink| o.at.kind != RangeKind::Cells,
            r#"{"op":"range.set_hyperlink","at":"Budget!A:A","url":"https://example.com/"}"#,
        ),
        rule(
            "give url, location or both",
            "",
            |o: &RangeSetHyperlink| o.url.is_none() && o.location.is_none(),
            r#"{"op":"range.set_hyperlink","at":"Budget!A1","display":"Docs"}"#,
        ),
        rule(
            "url must be a non-empty text without control characters",
            "url",
            move |o: &RangeSetHyperlink| bad_text(&o.url),
            r#"{"op":"range.set_hyperlink","at":"Budget!A1","url":""}"#,
        ),
        rule(
            "location must be a non-empty text without control characters",
            "location",
            move |o: &RangeSetHyperlink| bad_text(&o.location),
            r#"{"op":"range.set_hyperlink","at":"Budget!A1","location":""}"#,
        ),
        rule(
            "display must be a non-empty text without control characters; leave it out for none",
            "display",
            move |o: &RangeSetHyperlink| bad_text(&o.display),
            r#"{"op":"range.set_hyperlink","at":"Budget!A1","url":"https://example.com/","display":""}"#,
        ),
        rule(
            "tooltip must be a non-empty text without control characters; leave it out for none",
            "tooltip",
            move |o: &RangeSetHyperlink| bad_text(&o.tooltip),
            r#"{"op":"range.set_hyperlink","at":"Budget!A1","url":"https://example.com/","tooltip":""}"#,
        ),
    ]
}

/// deleteHyperlinkRules are range.delete_hyperlink's rules.
pub(crate) fn delete_hyperlink_rules() -> Vec<Rule> {
    vec![rule(
        "at must be a cell or an area, not whole rows or columns",
        "at",
        |o: &RangeDeleteHyperlink| o.at.kind != RangeKind::Cells,
        r#"{"op":"range.delete_hyperlink","at":"Budget!1:1"}"#,
    )]
}

/// SafeLinkURL reports whether s may be written as a new cell link
/// target: a scheme linkurl.Allowed takes (http, https, mailto or tel;
/// a target with no scheme is refused), in the form Excel follows: an
/// absolute http or https URL with a host, or a mailto or tel URL with
/// something after the colon, with no space, control character or
/// character XML 1.0 cannot hold. The scheme is matched ignoring case.
pub fn safe_link_url(s: &str) -> bool {
    if !link_text(s) || s.contains([' ', '\u{a0}']) || !linkurl::allowed(s) {
        return false;
    }
    let Ok(u) = gostd::url::parse(s) else {
        return false;
    };
    if matches!(ascii::lower(&u.scheme).as_ref(), "http" | "https") {
        return !u.host.is_empty() && u.opaque.is_empty();
    }
    !u.opaque.is_empty() || !u.path.is_empty()
}

/// linkText reports whether s is a non-empty attribute text with no
/// control character (C0, DEL, C1) and only characters XML 1.0 holds.
pub(crate) fn link_text(s: &str) -> bool {
    !s.is_empty() && ooxml_xmlscan::valid_chars(s) && !s.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The schemes a cell link may target, and what is refused.
    #[test]
    fn safe_link_url_schemes() {
        for s in [
            "https://example.com/",
            "http://example.com/a?b=1&c=2#frag",
            "HTTPS://EXAMPLE.COM",
            "tel:+1-555-0100",
            "mailto:ada@example.com",
            "mailto:ada@example.com?subject=Hi",
            "https://example.com/%E2%82%AC",
            "https://example.com/€",
        ] {
            assert!(safe_link_url(s), "{s:?}");
        }
        for s in [
            "tel:",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "vbscript:msgbox",
            "file:///etc/passwd",
            "file:///C:/Temp/Book1.xlsx",
            "data:text/html,<b>x</b>",
            "Book2.xlsx",
            "//example.com/x",
            "https:/x",
            "http:example.com",
            "mailto:",
            "ftp://example.com/",
            "",
            "https://example.com/a b",
            "https://example.com/a\u{a0}b",
            "https://example.com/\tb",
            "https://example.com/\u{1}",
            "https://example.com/\u{85}",
            " https://example.com/",
            "https://exa mple.com/",
        ] {
            assert!(!safe_link_url(s), "{s:?}");
        }
    }
}
