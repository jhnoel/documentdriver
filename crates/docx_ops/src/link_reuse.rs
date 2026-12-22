use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// reusingLinks returns the hyperlink allocator of a paragraph being
    /// replaced, called before its content goes, with p's hyperlink ids
    /// looked up in the relationships of part: a link to a target one of
    /// p's own hyperlinks names takes that hyperlink's relationship, in
    /// document order (Word gives each link its own relationship, so read's
    /// markup sent back keeps every r:id and writes nothing), with the
    /// relationships prefix declared on part when declare is set (never for
    /// a private copy); once those are used up it is next's (the allocator
    /// of the paragraph's part). owns reports whether a target is one of p's
    /// own links not yet used (build.Options.OwnLink).
    pub(crate) fn reusing_links(self: &Rc<Self>, part: &str, p: Node, next: Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>, declare: bool) -> std::result::Result<(Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>, Rc<dyn Fn(&str) -> bool>), gostd::Error> {
        todo!()
    }
}
