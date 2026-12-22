use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Stories a paragraph address may resolve into besides the main
/// document's body. An operation names the ones it takes; a paragraph of
/// another story is refused by name (operation_failed), never not_found.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Stories(pub u8);

/// storyChrome is a header or footer.
pub(crate) const STORY_CHROME: Stories = Stories(1);

/// storyNote is a footnote or endnote.
pub(crate) const STORY_NOTE: Stories = Stories(2);

/// storyComment is a comment.
pub(crate) const STORY_COMMENT: Stories = Stories(4);

/// anyStory is every story text and bookmark operations take.
pub(crate) const ANY_STORY: Stories = Stories(7);

/// storyOf names the kind of story paragraph p is in, from the root of
/// its part (a header, footer, footnote, endnote or comment), and
/// reports false for one of none of them.
pub(crate) fn story_of(p: Node) -> Option<(Stories, String)> {
    todo!()
}

impl Env {
    /// textParagraph resolves a paragraph address for a text or bookmark
    /// operation: a body paragraph, or a paragraph of any other story
    /// (storyParagraph with anyStory).
    pub(crate) fn text_paragraph(&self, at: &ParagraphAddress) -> std::result::Result<(String, Node, String), gostd::Error> {
        todo!()
    }

    /// storyParagraph resolves a paragraph address: a body paragraph
    /// (env.paragraph), or else a paragraph of another story (headers,
    /// footers, footnotes, endnotes, comments) by its stored w14:paraId, as
    /// read shows it; "~n" picks the n-th of several sharing the id, and an
    /// alias resolves to the id it names (a paragraph an earlier operation
    /// inserted into a header has one). A paragraph of a story outside
    /// allow is refused with operation_failed naming the story and op; an
    /// address found nowhere keeps the body lookup's not_found.
    pub(crate) fn story_paragraph(&self, at: &ParagraphAddress, allow: Stories, op: &str) -> std::result::Result<(String, Node, String), gostd::Error> {
        todo!()
    }
}

/// storyList names the stories in allow, as the tail of a refusal
/// (", headers and footers").
pub(crate) fn story_list(allow: Stories) -> String {
    todo!()
}
