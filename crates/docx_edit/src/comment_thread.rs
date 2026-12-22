use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Comment is one w:comment record of the comments part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Comment {
    /// ID is its w:id; ParaID the w14:paraId of its last paragraph ("" when
    /// it has none), which its commentsExtended and commentsIds records
    /// name (Word's rule; docxdriver reads the first paragraph's, the same
    /// for the one-paragraph comments it writes).
    pub id: String,
    pub para_id: String,
}

impl Workspace {
    /// Comment returns the comment whose w:id is id, the first such record.
    pub fn comment(&self, id: &str) -> std::result::Result<Option<Comment>, gostd::Error> {
        todo!()
    }

    /// CommentThread returns the comments of the thread rooted at root: root
    /// and every reply whose commentsExtended paraIdParent chains to it
    /// (comments.rs delete_comment_typed), in comments-part order, each once.
    /// A comment without a paragraph id is a thread of its own (docxdriver
    /// threads every comment without one together, W14).
    pub fn comment_thread(&self, root: &Comment) -> std::result::Result<Vec<Comment>, gostd::Error> {
        todo!()
    }

    /// RemoveComments removes the records of comments from each comment part
    /// that exists: every w:comment with one of their ids, the commentEx and
    /// commentId of their paragraph ids, and the commentExtensible of those
    /// commentIds' durable ids. It declares what it changes.
    pub fn remove_comments(&self, comments: &[Comment]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// CommentDone reports a comment's resolution as its commentsExtended
    /// record gives it (w15:done="1"), and whether it has one.
    pub fn comment_done(&self, c: &Comment) -> std::result::Result<Option<bool>, gostd::Error> {
        todo!()
    }

    /// SetCommentDone writes a comment's resolution (comments.rs
    /// resolve_comment_typed): w15:done on its commentEx, under whichever name
    /// the attribute already has, or a new commentEx where it has none; and a
    /// commentsExtended part, related and registered, where the document has
    /// none (docxdriver registers the parts and writes none, W1). It declares
    /// what it changes.
    pub fn set_comment_done(&self, c: &Comment, done: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// addCommentPart adds the empty comment part of kind k (an index of
    /// commentKinds) beside the main document, related and registered, and
    /// returns its name. It refuses up front, adding nothing, when the content
    /// types stream cannot register it.
    pub(crate) fn add_comment_part(&self, k: i64) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// lastParagraph is the last w:p of comment record c, or nil.
pub(crate) fn last_paragraph(c: Node) -> Option<Node> {
    todo!()
}

/// lastParaID is the w14:paraId of comment record c's last paragraph, or
/// "".
pub(crate) fn last_para_id(c: Node) -> String {
    todo!()
}

impl Workspace {
    /// EnsureCommentParaID gives comment c's last paragraph a fresh w14:paraId
    /// (CommentParaID) when it has none, so that its commentsExtended and
    /// commentsIds records can name it, and returns the comment with it. A
    /// comment without a paragraph is returned as it is. It declares what it
    /// changes.
    pub fn ensure_comment_para_id(&self, c: &mut Comment) -> std::result::Result<Comment, gostd::Error> {
        todo!()
    }
}
