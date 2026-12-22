use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Join is one paragraph join a plan made: Absorbed's identity is gone and
/// Survivor's remains (addresses as read shows them at open, or ids bound
/// since).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Join {
    pub survivor: String,
    pub absorbed: String,
}

/// HasContent reports whether paragraph p has live content: an element
/// other than its properties, a pending deletion, a body-level range
/// marker, an emptied insertion or a hyperlink that holds no live
/// content itself. A hyperlink left with only deleted content or range
/// markers goes when its deletion is accepted (revision.accept's
/// DropEmptiedLinks, and direct mode after it), so it is not the content
/// an identity follows: direct mode, which joins before it drops the
/// link, decides as track then accept does (ruling B37, R9).
pub fn has_content(p: Node) -> bool {
    todo!()
}

/// IdentityMoves reports whether joining paragraph absorbed into survivor
/// (absorbed's mark removed, its content moved to the front of survivor)
/// moves absorbed's identity onto survivor: when absorbed has live content
/// and survivor has none, the joined paragraph is absorbed's text and
/// keeps its id. It is evaluated before the content moves. This is the
/// one rule: the settled final and original views and every operation
/// that joins paragraphs decide by it.
pub fn identity_moves(absorbed: Node, survivor: Node) -> bool {
    todo!()
}

impl Workspace {
    /// JoinParagraphs records that paragraph absorbed is being joined into
    /// survivor through region h, in any story part (the body, a header, a
    /// footer, a note or a text box in one): call it before moving the
    /// content. When the identity moves (IdentityMoves), survivor takes
    /// absorbed's w14:paraId and w14:textId, both its stored attributes and,
    /// in the main document part, its binding (an unstored id there is
    /// written at Finish); otherwise survivor keeps its own. A paragraph
    /// outside the main document part is named by its address as read shows
    /// it (storyAddress: its stored w14:paraId, with "~n" for the n-th
    /// sharing it across the other stories, and none where a body paragraph
    /// holds that address). Either way the address that is gone stays
    /// recorded: the registry refuses it from then on, naming the survivor
    /// (Registry.Joined), and Joins lists the join for the plan's result. A
    /// paragraph that has no address is not recorded, so the address another
    /// part's paragraph holds keeps resolving to it (ruling B45). It returns
    /// the surviving id (ruling B37: the rule is the same in every story).
    pub fn join_paragraphs(&self, h: &ooxml_edit::Handle, survivor: impl Into<Option<Node>>, absorbed: Node) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// storyAddress returns the address read shows for paragraph p of a story
    /// part other than the main document's (view.StoryParagraphs): its stored
    /// w14:paraId in upper case, "~n" for the n-th paragraph of the other
    /// stories sharing it, or "" when it has no stored id or a main-document
    /// paragraph holds that address (the body paragraph wins it, and keeps
    /// it once an earlier join took it away, as an address already recorded
    /// gone does). The numbering is that of the stories as they stood at the
    /// plan's first join outside the main document part, a survivor taking
    /// the address of the paragraph whose identity moved onto it; a paragraph
    /// made since, whose id is fresh, is its stored id.
    pub(crate) fn story_address(&self, p: Node) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// storyAddresses numbers the paragraphs of the other stories (headers,
    /// footers, notes, comments: StoryParts after the main document part)
    /// that have a stored w14:paraId as read does: the id in upper case, and
    /// "~n" for the n-th sharing it, counted across the parts in order, each
    /// in document order. It walks each part once.
    pub(crate) fn story_addresses(&self) -> std::result::Result<std::collections::HashMap<Node, String>, gostd::Error> {
        todo!()
    }
}

/// storedParaID returns paragraph p's stored w14:paraId in upper case, or
/// "".
pub(crate) fn stored_para_id(p: Node) -> String {
    todo!()
}

/// storedAttr returns the qualified name of p's attribute with local name
/// local (any prefix), or "".
pub(crate) fn stored_attr(p: Node, local: &str) -> String {
    todo!()
}

impl Workspace {
    /// Joins returns the paragraph joins made so far, in order.
    pub fn joins(&self) -> Vec<Join> {
        todo!()
    }
}
