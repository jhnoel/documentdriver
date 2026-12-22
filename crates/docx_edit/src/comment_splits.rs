use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentSplit is a paragraph comment.add split runs in, and its bytes
/// just after the split, before the comment's markers went in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommentSplit {
    /// Para is the paragraph, an unchanged element of the input part
    /// before the split.
    pub para: Node,
    /// Split is Para's serialisation after the split.
    pub split: String,
}

impl Workspace {
    /// NoteCommentSplit records that adding comment id split runs in
    /// paragraph s.Para, leaving it as s.Split.
    pub fn note_comment_split(&self, id: &str, s: &CommentSplit) {
        todo!()
    }

    /// TakeCommentSplit returns and forgets the split comment id's adding
    /// recorded, and false when it recorded none.
    pub fn take_comment_split(&self, id: &str) -> Option<CommentSplit> {
        todo!()
    }
}
