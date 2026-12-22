use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// isASCIISpace reports whether c is an ASCII space character.
pub(crate) fn is_ascii_space(c: u8) -> bool {
    todo!()
}

/// isASCIIAlpha reports whether c is an ASCII letter.
pub(crate) fn is_ascii_alpha(c: u8) -> bool {
    todo!()
}

/// attr is one attribute of a generated start tag: its byte range (from the
/// whitespace before it), name and raw value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Attr {
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) name: String,
    pub(crate) value: String,
}

/// startTag is a generated start tag: its name, byte range and attributes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StartTag {
    pub(crate) name: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) attrs: Vec<Attr>,
}

/// scanTags finds the start tags of generated HTML, respecting quoted
/// values (html/compact.rs tags). Text is never parsed as markup.
pub(crate) fn scan_tags(html: &str) -> Vec<StartTag> {
    todo!()
}

/// modelHTML drops the presentation-only attributes (data-ord and
/// contenteditable) from every start tag, keeping
/// text and attribute values as they are (html/compact.rs model_html).
pub(crate) fn model_html(html: &str) -> String {
    todo!()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Edit {
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) with: String,
}

/// rewrite returns html with each edit's replacement spliced into its byte range.
pub(crate) fn rewrite(html: &str, edits: &[Edit]) -> String {
    todo!()
}

/// AliasSources rewrites the src attributes of html that name an asset's
/// stable URL to its alias (aliases, model.Aliases: read's assets/iN
/// names; html/compact.rs asset_aliases).
pub fn alias_sources(html: &str, aliases: &std::collections::BTreeMap<String, String>) -> String {
    todo!()
}

pub(crate) static PARAGRAPH_TAGS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("h1", true),
    ("h2", true),
    ("h3", true),
    ("h4", true),
    ("h5", true),
    ("h6", true),
    ("p", true),
]));

/// AgentHTML is the markup agents read (html/compact.rs agent_html): a
/// paragraph's style lists only what differs from its named style, the
/// default style's id is dropped, a list number repeating its item's marker
/// is dropped, note links and bodies lose their page-scoped DOM ids, and
/// the presentation-only attributes go.
pub fn agent_html(html: &str, styles: &std::collections::BTreeMap<String, String>, default_style: &str, has_default: bool) -> String {
    todo!()
}

/// StyleIDs returns the decoded data-style ids html names.
pub fn style_ids(html: &str) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// decodeAttr resolves an attribute value's character references the way
/// an XML parser reads it in a double-quoted attribute, and reports false
/// when the value would not parse.
pub(crate) fn decode_attr(v: &str) -> Option<String> {
    todo!()
}

/// cssPairs splits "prop:value;" pairs, only on separators outside quotes.
pub(crate) fn css_pairs(css: &str) -> std::collections::BTreeMap<String, String> {
    todo!()
}

/// cssDelta is the declarations of effective that base does not already
/// give, with "unset" for a base declaration effective lacks.
pub(crate) fn css_delta(effective: &str, base: &str) -> String {
    todo!()
}
