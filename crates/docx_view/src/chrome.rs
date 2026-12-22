use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// slotKinds is the canonical order of a scope's header or footer slots.
pub(crate) static SLOT_KINDS: &'static [&'static str] = &["default", "first", "even"];

/// ChromeSlot is one header or footer a section uses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChromeSlot {
    /// "hdr" or "ftr"
    pub scope: String,
    /// default, first or even
    pub kind: String,
    pub part: String,
    /// Explicit is set when the section's w:sectPr names the slot itself
    /// rather than inheriting it from an earlier section.
    pub explicit: bool,
}

/// ChromeSection is one section's title-page flag and header and footer
/// slots, in canonical order (headers default, first, even, then footers).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChromeSection {
    /// 1-based
    pub n: i64,
    pub title_page: bool,
    pub slots: Vec<ChromeSlot>,
}

/// ChromeMap walks the body's sections and resolves their header and footer
/// relationships (docxdriver's html/chrome.rs chrome_map). Each of the six
/// slot chains carries forward to later sections until a section names its
/// own; a reference that does not resolve to a part clears its chain.
pub fn chrome_map(pkg: &docx_model::Package, x: &docx_model::XML) -> Vec<ChromeSection> {
    todo!()
}

/// onOff reports whether an on/off element is present and not turned off.
pub(crate) fn on_off(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// ChromePartNames is every header and footer part the sections use, each
/// once, in section and slot order.
pub fn chrome_part_names(pkg: &docx_model::Package, x: &docx_model::XML) -> Vec<String> {
    todo!()
}

/// SectPrNodes returns every w:sectPr of the body's sections in order: those
/// body blocks carry, then a final body-level one.
pub fn sect_pr_nodes(x: &docx_model::XML) -> Vec<Node> {
    todo!()
}
