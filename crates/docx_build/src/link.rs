use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Linker returns the hyperlink allocator of part: the part's existing
/// external hyperlinks by target, then each one added, so a link costs
/// the same however many came before.
pub fn linker(ws: &docx_edit::Workspace, part: &str) -> Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>> {
    todo!()
}

/// LinkSplitter returns the LinkAnchor of part (Options.LinkAnchor): read
/// shows a link Word stores as a relationship plus a w:anchor as the
/// target, "#" and the anchor, so an href is split back at its last "#"
/// into the relationship target and the anchor. An href that is already
/// the target of one of the part's external hyperlink relationships, or
/// has nothing after its "#", is the target whole; an href that starts
/// with "#" is an internal link (target "").
pub fn link_splitter(ws: &docx_edit::Workspace, part: &str) -> Rc<dyn Fn(&str) -> (String, String)> {
    todo!()
}
