use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// keptLinks maps the address of each piece atoms send back to the link
/// the html gives it (unset for none).
pub(crate) fn kept_links(atoms: &[docx_html::Atom]) -> std::collections::BTreeMap<String, docx_html::Opt<String>> {
    todo!()
}

/// relinkKept puts kept piece k of paragraph p (through h) in the link
/// the html gives it (want, unset for none) when the hyperlink it lies in
/// says otherwise: out of that hyperlink (unlinkKept), then, for a link,
/// into the hyperlink to want right before it or right after it
/// (linkKept), or into a new one. The piece's own nodes stay as they are;
/// only the hyperlink around them changes. before and after are the new
/// content the html has on either side of the piece; hrefs maps the
/// part's relationship ids to their targets, and opt writes a new
/// hyperlink as build.Inline does. A piece whose nodes do not sit
/// directly in the hyperlink or the paragraph cannot be moved and is
/// refused.
pub(crate) fn relink_kept(h: &Rc<ooxml_edit::Handle>, rev: &docx_revise::Reviser, p: impl Into<Option<Node>>, k: &Kept, want: &docx_html::Opt<String>, before: &[docx_html::Atom], after: &[docx_html::Atom], hrefs: &std::collections::BTreeMap<String, String>, opt: &docx_build::Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// movesLink reports whether the html puts any of the pieces sent (by
/// address) of paragraph p in a link other than the one read shows it in
/// (want: the link the html gives each; hrefs: the part's link targets),
/// out of a link or into one.
pub(crate) fn moves_link(p: Node, sent: &[String], pieces: &std::collections::BTreeMap<String, Kept>, want: &std::collections::BTreeMap<String, docx_html::Opt<String>>, hrefs: &std::collections::BTreeMap<String, String>) -> bool {
    todo!()
}

/// linkDiffers reports whether a piece in hyperlink hl (nil: in none)
/// is not in the link want (unset: none) the html gives it; hrefs maps
/// the part's relationship ids to their targets.
pub(crate) fn link_differs(hl: impl Into<Option<Node>>, want: &docx_html::Opt<String>, hrefs: &std::collections::BTreeMap<String, String>) -> bool {
    todo!()
}

/// enclosingLink is the innermost hyperlink of paragraph p that holds n;
/// nil for none.
pub(crate) fn enclosing_link(p: Node, n: Node) -> Option<Node> {
    todo!()
}

/// unlinkKept takes nodes, children of hyperlink hl in order, out of it:
/// hl is split around them (each half keeps hl's attributes and the
/// content on its side, deleted content included, so rejecting leaves
/// the text in its place) and the hyperlink left holding only them is
/// replaced by them. The half after them is recorded with rev, so it goes
/// if settling the deletions leaves it empty, as hl does.
pub(crate) fn unlink_kept(h: &Rc<ooxml_edit::Handle>, rev: &docx_revise::Reviser, hl: impl Into<Option<Node>>, nodes: &[Node]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// linkKept puts nodes, children of paragraph p in order, into a
/// hyperlink to href: at the end of the hyperlink to href right before
/// them when the new content between (before) all links to href, or at
/// the start of the one right after them when no new content comes
/// between (after is empty), each past deletions and markers, which go
/// into it too, so the order stays; otherwise into a new hyperlink put
/// where they are.
pub(crate) fn link_kept(h: &Rc<ooxml_edit::Handle>, p: impl Into<Option<Node>>, nodes: &[Node], href: &str, before: &[docx_html::Atom], after: &[docx_html::Atom], hrefs: &std::collections::BTreeMap<String, String>, opt: &docx_build::Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// linkBeside returns the hyperlink to href, a child of p, that n is or
/// that comes after deletions and markers stepping from n with step; nil
/// for none.
pub(crate) fn link_beside(p: Node, n: impl Into<Option<Node>>, href: &str, hrefs: &std::collections::BTreeMap<String, String>, step: &mut dyn FnMut(Node) -> Node) -> Option<Node> {
    todo!()
}

/// moveRange moves the sibling elements from first to last inclusive
/// into hl, in order: at its start (front) or at its end.
pub(crate) fn move_range(h: &ooxml_edit::Handle, hl: impl Into<Option<Node>>, first: Node, last: Node, front: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}
