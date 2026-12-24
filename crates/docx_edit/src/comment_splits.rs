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
        self.splits
            .borrow_mut()
            .entry(id.into())
            .or_default()
            .push(s);
    }

    /// take_comment_splits returns and forgets the splits comment id's adding
    /// recorded: at most one in each paragraph its range begins or ends in.
    pub fn take_comment_splits(&self, id: &str) -> Vec<CommentSplit> {
        self.splits.borrow_mut().remove(id).unwrap_or_default()
    }
}
