use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// range.set_hyperlink's and range.delete_hyperlink's rules.
///
/// A url's scheme is judged when the op runs (SafeLinkURL, rulings F3
/// and R5): a url the link at at already stores is kept whatever it is
/// (rulings R4), so only the target tells a kept url from a new one.
/// The plan checks only that a url is a text the sheet can hold.
// PORT: the Go variable setHyperlinkRules (rules_hyperlinks.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_hyperlink_rules() -> Vec<Rule> {
    todo!()
}

/// deleteHyperlinkRules are range.delete_hyperlink's rules.
// PORT: the Go variable deleteHyperlinkRules (rules_hyperlinks.go:41); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_hyperlink_rules() -> Vec<Rule> {
    todo!()
}

/// SafeLinkURL reports whether s may be written as a new cell link
/// target: a scheme linkurl.Allowed takes (http, https, mailto or tel;
/// a target with no scheme is refused), in the form Excel follows: an
/// absolute http or https URL with a host, or a mailto or tel URL with
/// something after the colon, with no space, control character or
/// character XML 1.0 cannot hold. The scheme is matched ignoring case.
pub fn safe_link_url(s: &str) -> bool {
    todo!()
}

/// linkText reports whether s is a non-empty attribute text with no
/// control character (C0, DEL, C1) and only characters XML 1.0 holds.
pub(crate) fn link_text(s: &str) -> bool {
    todo!()
}
