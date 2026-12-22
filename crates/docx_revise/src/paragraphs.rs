use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrStructuredTag is a deleted paragraph holding a content control
    /// (w:sdt) in its live content: what to delete in it is not determined.
    pub fn err_structured_tag = "the paragraph contains a structured document tag (w:sdt) — paragraph.delete requires unambiguous paragraph content; remove the tag first"
}

impl Reviser {
    /// SetJoin sets the hook called before a paragraph join the reviser makes
    /// moves content (deleting the author's own inserted mark, and accepting a
    /// deleted mark in direct mode): the workspace's JoinParagraphs, which
    /// records the join and moves the identity. Without it joins are not
    /// recorded.
    pub fn set_join(&self, join: Rc<dyn Fn(&ooxml_edit::Handle, Node, Node) -> std::result::Result<(), gostd::Error>>) {
        todo!()
    }
}

/// EndsSection reports whether paragraph p carries a section break
/// (w:pPr/w:sectPr).
pub fn ends_section(p: Node) -> bool {
    todo!()
}

/// deletable is paragraph content a w:del wraps: runs and equations.
/// A deletion is a run-level wrapper (CT_RunTrackChange), so hyperlinks,
/// fields, smart tags, custom XML, bidi wrappers and insertions are
/// descended into instead; equations at paragraph level are run-level
/// content too (EG_MathContent), deleted with the paragraph.
pub(crate) fn deletable(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// descended are the wrappers whose content is deleted inside them.
pub(crate) static DESCENDED: &'static [&'static str] = &["hyperlink", "fldSimple", "smartTag", "customXml", "dir", "bdo", "ins", "moveTo"];

/// isDescended reports whether n is a wrapper to descend into.
pub(crate) fn is_descended(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// ContentBlocker returns ErrStructuredTag when the live content of
/// paragraph p holds a content control. It is checked before anything
/// changes.
pub fn content_blocker(p: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Reviser {
    /// DeleteContent records the deletion of paragraph p's live content,
    /// paragraph-locally (wrap_live_content_in_del): runs and equations go
    /// into w:del wrappers (Delete), inside hyperlinks, fields and other
    /// wrappers that cannot be deleted whole; content inside another author's
    /// insertion gets a nested w:del (Word's edit within an edit), and the
    /// author's own pending insertion is removed outright. Existing deletions
    /// are left as they are, and so are range markers, properties and content
    /// the engine does not know. The paragraph mark is not touched.
    pub fn delete_content(&self, h: &Rc<ooxml_edit::Handle>, p: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// deleteIn records the deletion of container c's deletable content.
    pub(crate) fn delete_in(&self, h: &Rc<ooxml_edit::Handle>, c: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// hasParagraphSibling reports whether some element sibling of p is
/// another paragraph: the walk beside p, before it and after it,
/// following the tree's sibling links (no slice of the parent's
/// children is built).
pub(crate) fn has_paragraph_sibling(p: Node) -> bool {
    todo!()
}

impl Reviser {
    /// OwnParagraph reports whether paragraph p is wholly the author's pending
    /// insertion, with nothing else to keep (is_own_inserted_paragraph): its
    /// mark is the author's w:ins, it ends no section, another paragraph is
    /// beside it, and its content is the author's insertions of plain runs
    /// (properties, text, tabs and breaks) and note references (a note the
    /// author wrote with it, which goes with its reference after the plan:
    /// docxedit.Workspace.DropUnreferencedNotes). Deleting it removes it
    /// outright, as Word does.
    pub fn own_paragraph(&self, p: Node) -> bool {
        todo!()
    }
}

/// PreviousJoinable returns the paragraph whose mark a deletion of tail
/// takes when tail's own mark cannot join forward (previous_joinable): the
/// nearest earlier paragraph, past milestones and the deletion's targets
/// whose marks are deleted. It is nil when that is not a paragraph (a
/// table, the start of the story), ends a section (joining it would remove
/// the break) or has a revised mark.
pub fn previous_joinable(tail: Node, targets: &std::collections::HashMap<Node, bool>) -> Option<Node> {
    todo!()
}

/// pprBase are the children of a paragraph's w:pPr a property snapshot
/// holds: all but the mark's run properties, the section break and a
/// change record.
pub(crate) fn ppr_base(p: Node) -> Vec<Node> {
    todo!()
}

/// concat returns the concatenated bytes of nodes.
pub(crate) fn concat(nodes: &[Node]) -> Vec<u8> {
    todo!()
}

impl Reviser {
    /// AdoptProperties gives paragraph target a copy of source's paragraph
    /// properties (adopt_paragraph_properties), recording target's own in a
    /// w:pPrChange when they differ; target's mark run properties and section
    /// break stay. It reports false, changing nothing, when the properties
    /// differ and target already has a pending property change.
    pub fn adopt_properties(&self, h: &Rc<ooxml_edit::Handle>, target: impl Into<Option<Node>>, source: Node) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// Deletion is what DeleteParagraphs did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Deletion {
    /// Marked counts the paragraphs whose content was marked deleted,
    /// Removed the author's own pending paragraphs removed outright.
    pub marked: i64,
    pub removed: i64,
    /// Breaks counts the paragraph marks deleted (the targets' own, and
    /// previous paragraphs' taken for a target that cannot join forward).
    pub breaks: i64,
    /// KeptEmpty counts the targets left as an empty paragraph: their mark
    /// cannot join forward and no previous paragraph can join them.
    pub kept_empty: i64,
    /// Adopted are the targets that took a previous paragraph's mark, in
    /// order.
    pub adopted: Vec<Adoption>,
}

/// Adoption is a deleted paragraph that took the mark and adopted the
/// properties of the previous paragraph, Source.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Adoption {
    pub target: Node,
    pub source: Node,
}

impl Reviser {
    /// DeleteParagraphs deletes paragraphs ps (distinct, in document order,
    /// in the story h covers) as one change (delete_paragraphs): the author's
    /// own pending paragraphs go outright; every other one has its live
    /// content deleted (DeleteContent) and its mark deleted when the next
    /// block is a paragraph it can join and it ends no section. A target whose
    /// mark cannot join forward takes the previous joinable paragraph's mark
    /// instead and adopts that paragraph's properties (AdoptProperties), so
    /// accepting joins the previous paragraph into it: the survivor keeps its
    /// section break and no empty paragraph is left. Content controls are
    /// refused before anything changes.
    pub fn delete_paragraphs(&self, h: &Rc<ooxml_edit::Handle>, ps: &[Node]) -> std::result::Result<Deletion, gostd::Error> {
        todo!()
    }
}
