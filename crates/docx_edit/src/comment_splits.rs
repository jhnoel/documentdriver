use crate::*;
use ooxml_tree::Node;

// Comment splits (rulings R2: a plan that makes something and deletes
// it again writes nothing). comment.add splits runs, and wrappers such
// as a hyperlink, at the edges of its anchor; deleting the comment
// removes its markers but not the splits, which read does not show and
// the input did not have. comment.add records, for a paragraph of the
// input it split, the paragraph as the split left it; comment.delete,
// finding the paragraph back in that state once the markers are gone,
// restores the input's bytes of what the split changed
// (core.Handle.Restore).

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
    pub fn note_comment_split(&self, id: &str, s: CommentSplit) {
        self.splits.borrow_mut().insert(id.into(), s);
    }

    /// TakeCommentSplit returns and forgets the split comment id's adding
    /// recorded, and false when it recorded none.
    pub fn take_comment_split(&self, id: &str) -> Option<CommentSplit> {
        self.splits.borrow_mut().remove(id)
    }
}
