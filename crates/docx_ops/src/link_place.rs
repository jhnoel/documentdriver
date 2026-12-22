use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// placeFunc places new content seg in container before node before (nil:
/// at its end), as replaceContent's place does.
pub(crate) type PlaceFunc = Rc<dyn Fn(Node, Option<Node>, &[docx_html::Atom]) -> std::result::Result<(), gostd::Error>>;

/// placeBesideLinks places seg, new content going into paragraph p just
/// before tail (nil: at p's end), so that text the html links where a
/// hyperlink beside that place links goes into that hyperlink rather than
/// into a second one beside it (hrefs maps the part's relationship ids
/// to their targets):
///
///   - a hyperlink right after (kept content, direct mode) takes the atoms
///     linking to its target at seg's end, at its start;
///   - a hyperlink right before that holds live content (kept content, or
///     a kept piece), with nothing but deletions and markers between,
///     takes those at seg's start, at its end;
///   - otherwise, where the content right before tail is all deleted
///     (track mode: the old content stays as the author's deletion), each
///     hyperlink there holding nothing live takes, in document order, the
///     first run of atoms linking to its target that follows what the
///     hyperlinks before it took, at its end, and the atoms before that
///     run go just before it: with nothing live between, every atom
///     reads in its place, and rejecting gives the old links back.
///
/// The rest goes before tail.
pub(crate) fn place_beside_links(place: &mut dyn FnMut(Node, Option<Node>, &[docx_html::Atom]) -> std::result::Result<(), gostd::Error>, p: Node, tail: impl Into<Option<Node>>, seg: &[docx_html::Atom], hrefs: &std::collections::BTreeMap<String, String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// deadLinks returns, in document order, the hyperlinks holding nothing
/// live among last and the elements before it that hold no live content
/// (deletions, markers, such hyperlinks), up to the first that does.
pub(crate) fn dead_links(last: Node) -> Vec<Node> {
    todo!()
}

/// linksTo reports whether new atom a is text the html links to href
/// (outside a field), as splitLinked takes it into a hyperlink.
pub(crate) fn links_to(a: &docx_html::Atom, href: &str) -> bool {
    todo!()
}

/// holdsLive reports whether hyperlink hl holds content that is not
/// deleted: any child element but a deletion or a marker.
pub(crate) fn holds_live(hl: Node) -> bool {
    todo!()
}

/// liveLinkBefore returns the hyperlink holding live content (holdsLive)
/// that is last, or that comes right before last past deletions and
/// markers only (the old content after the link, deleted: new content
/// that follows the link's kept content still continues it), or that
/// ends a smart tag or custom XML there; nil for none.
pub(crate) fn live_link_before(last: Node) -> Option<Node> {
    todo!()
}
