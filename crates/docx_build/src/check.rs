use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// InlineAtoms checks that items, a parsed fragment of exactly one
/// paragraph, hold the safe inline set only and returns their atoms.
/// Refusals wrap ErrContent.
pub fn inline_atoms(items: &[docx_html::Item]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> {
    todo!()
}

/// ParagraphAtoms is InlineAtoms without docxdriver's one-link rule: the
/// content of a whole paragraph, as read shows it, may mix linked and
/// unlinked text and several links (the lowering builds each link's own
/// w:hyperlink). Refusals wrap ErrContent.
pub fn paragraph_atoms(items: &[docx_html::Item]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> {
    todo!()
}

/// inlineAtoms returns the inline atoms of items, requiring exactly one paragraph.
pub(crate) fn inline_atoms_(items: &[docx_html::Item], one_link: bool) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> {
    todo!()
}

/// linkState is docxdriver's note_link: one paragraph's inline content is
/// either wholly inside one hyperlink or has none. (The lowering itself
/// builds mixed content; the rule is the inline operations'.)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LinkState {
    pub(crate) off: bool,
    pub(crate) seen: bool,
    pub(crate) href: docx_html::Opt<String>,
}

impl LinkState {
    /// note records the first link, refusing differing or mixed links.
    pub(crate) fn note(&mut self, link: &docx_html::Opt<String>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
