use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Settler {
    /// emptiedLinks removes the hyperlinks that held a settled content wrapper
    /// and now hold nothing but range markers (Options.DropEmptiedLinks): the
    /// markers move just before the hyperlink, which goes. A hyperlink that
    /// was empty before settling, or that holds anything else, stays.
    pub(crate) fn emptied_links(&self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// dropEmptiedLinks removes each hyperlink of links (which held content
/// that was deleted, settled or removed) that is still in its document and
/// holds nothing but range markers: the markers move just before it, in
/// order, and it goes, through h. A link listed twice is handled once.
pub(crate) fn drop_emptied_links(h: &ooxml_edit::Handle, links: &[Node]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Reviser {
    /// noteLinks records the hyperlinks n lies in, inside its paragraph, as
    /// links whose content the reviser deleted or removed (Finish drops those
    /// it leaves empty: rulings B8).
    pub(crate) fn note_links(&self, h: &Rc<ooxml_edit::Handle>, n: Node) {
        todo!()
    }

    /// dropLinks removes the hyperlinks noteLinks recorded that the operation
    /// left without content (only range markers, which stay in their place):
    /// in track mode those whose content was the author's own pending
    /// insertion, removed outright; in direct mode also those whose content
    /// Finish's acceptance removed. A link that still holds a tracked
    /// deletion is not empty, and one that was empty before was never
    /// recorded.
    pub(crate) fn drop_links(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// NoteLink records hyperlink hl, made by the operation through h (one
    /// half of a split hyperlink) beside content the reviser deleted, as a
    /// link noteLinks would record: Finish drops it if it leaves it empty.
    pub fn note_link(&self, h: &Rc<ooxml_edit::Handle>, hl: Node) {
        todo!()
    }
}
