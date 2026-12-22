use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// maxOriginSets bounds the origin maps one walk keeps for sharing, so
/// the search in shareOrigins stays constant per object.
pub(crate) const MAX_ORIGIN_SETS: i64 = 32;

impl Walker {
    /// shareOrigins makes a finished object's Origins the walk's one copy of
    /// that map when an earlier object of the page has the same origins: a
    /// page's shapes have few distinct sets, and a map per object was an
    /// eighth of BuildPage's live heap. Origins is not written after this.
    pub(crate) fn share_origins(&mut self, o: &Object) {
        todo!()
    }
}
