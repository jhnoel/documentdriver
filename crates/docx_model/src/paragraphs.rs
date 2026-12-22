use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// View is which text of a paragraph to project, by tracked-changes
/// semantics.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum View {
    #[default]
    Current = 0,
    Baseline = 1,
    All = 2,
}

/// ViewNamed returns the view a command's internal view name selects:
/// "baseline", "all", and anything else (or nothing) is Current.
pub fn view_named(name: &str) -> View {
    todo!()
}

/// Paragraph is a story paragraph and its 1-based index in its story.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Paragraph {
    pub index: i64,
    pub node: Node,
}

/// BodyMilestones are the body-level elements that can sit between
/// paragraphs and are not blocks themselves.
pub static BODY_MILESTONES: &'static [&'static str] = &[
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "commentReference",
    "permStart",
    "permEnd",
    "proofErr",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
];

/// isMilestone reports whether n is a body milestone element listed in BodyMilestones.
pub(crate) fn is_milestone(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

impl XML {
    /// Paragraphs returns every story paragraph of the body, indexed 1-based.
    pub fn paragraphs(&self) -> Vec<Paragraph> {
        todo!()
    }
}

/// ParagraphsIn returns every story-level w:p under container (a body,
/// header or footer), in document order, indexed 1-based. Paragraphs of a
/// textbox or drawing inside a paragraph belong to another story and are
/// not included; of an mc:AlternateContent only the effective branch is.
pub fn paragraphs_in(container: Node) -> Vec<Paragraph> {
    todo!()
}

/// collectStoryParagraphs recurses only over a tree the tokenizer built, so
/// its depth is bounded by tree.MaxDepth.
pub(crate) fn collect_story_paragraphs(container: Node, out: &mut Vec<Node>) {
    todo!()
}

impl XML {
    /// AllParagraphs returns every w:p of the part in document order, nested
    /// ones included.
    pub fn all_paragraphs(&self) -> Vec<Node> {
        todo!()
    }
}

/// AlternateContentBranch returns the effective branch of an
/// mc:AlternateContent: its mc:Fallback. docxdriver advertises none of the
/// extension namespaces a Choice requires, so without a Fallback there is
/// no effective content (nil).
pub fn alternate_content_branch(n: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// ParagraphStyle returns the paragraph's w:pPr/w:pStyle/@w:val.
pub fn paragraph_style(p: Node) -> Option<String> {
    todo!()
}

/// IsRevIns reports whether n is an insertion wrapper (w:ins or w:moveTo).
pub fn is_rev_ins(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// IsRevDel reports whether n is a deletion wrapper (w:del or w:moveFrom).
pub fn is_rev_del(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// markRPr returns the paragraph mark's run properties, w:pPr/w:rPr, or nil.
pub(crate) fn mark_r_pr(p: Node) -> Option<Node> {
    todo!()
}

/// ParagraphMarkIns returns the paragraph mark's insertion marker
/// (w:pPr/w:rPr/w:ins or w:moveTo), or nil.
pub fn paragraph_mark_ins(p: Node) -> Option<Node> {
    todo!()
}

/// ParagraphMarkDel returns the paragraph mark's deletion marker
/// (w:pPr/w:rPr/w:del or w:moveFrom), or nil.
pub fn paragraph_mark_del(p: Node) -> Option<Node> {
    todo!()
}

/// ParagraphJoinTarget returns the paragraph a removed paragraph mark joins
/// p into: the next block past milestones, when it is a paragraph.
pub fn paragraph_join_target(p: Node) -> Option<Node> {
    todo!()
}

/// RejectedInsertionVanishes reports whether rejecting p's inserted mark
/// removes the paragraph outright: nothing joins it, everything in it (and
/// in the run of joined insertions after it) is inserted, and its story
/// stays well formed without it.
pub fn rejected_insertion_vanishes(p: Node) -> bool {
    todo!()
}

/// whollyInserted reports whether every element child of p is pPr or an insertion wrapper.
pub(crate) fn wholly_inserted(p: Node) -> bool {
    todo!()
}

/// storySurvivesWithout reports whether the story stays well formed without p.
pub(crate) fn story_survives_without(p: Node) -> bool {
    todo!()
}

/// RowRevision returns a table row's w:trPr/w:ins or w:del marker, or nil.
pub fn row_revision(row: Node) -> Option<Node> {
    todo!()
}

/// RowGoes reports whether settling removes row: a deleted row on accept,
/// an inserted row on reject.
pub fn row_goes(row: Node, accept: bool) -> bool {
    todo!()
}

/// ParagraphText returns the paragraph's text in view v: the text read
/// shows, which find searches and select matches (ruling B89). Every
/// element counts as ShownAs says: text and characters as themselves, an
/// object as one ObjectChar; content outside a run (and other content
/// standing where the schema does not allow it) does not count. Nested
/// story paragraphs and paragraph properties contribute nothing; of a
/// paragraph-level mc:AlternateContent only the effective branch does.
pub fn paragraph_text(p: Node, v: View) -> String {
    todo!()
}

/// collectText appends the text of n's children in view v to b: inRun
/// says whether n is a run, inIns and inDel whether n is inside an
/// insertion or a deletion. It recurses only over a tree the tokenizer
/// built.
pub(crate) fn collect_text(n: Node, v: View, in_run: bool, in_ins: bool, in_del: bool, b: &mut String) {
    todo!()
}

/// revisionIDTags are the element families carrying a revision w:id; the
/// last four, the move range markers, pair a start and an end under one id.
pub(crate) static REVISION_ID_TAGS: &'static [&'static str] = &[
    "ins",
    "del",
    "cellIns",
    "cellDel",
    "cellMerge",
    "moveFrom",
    "moveTo",
    "rPrChange",
    "pPrChange",
    "tblPrChange",
    "trPrChange",
    "tcPrChange",
    "sectPrChange",
    "tblGridChange",
    "numberingChange",
    "tblPrExChange",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
];

pub(crate) const REVISION_RANGE_MARKERS: i64 = 16;

/// isRevisionTag reports whether n is a WordprocessingML element named in tags.
pub(crate) fn is_revision_tag(n: impl Into<Option<Node>>, tags: &[String]) -> bool {
    todo!()
}

impl XML {
    /// RevisionElements returns the revision elements carrying a w:id, except
    /// the move range markers, in document order.
    pub fn revision_elements(&self) -> Vec<Node> {
        todo!()
    }

    /// MaxRevisionID returns the highest numeric revision id in the part (body,
    /// else the document element), and false when there is none.
    pub fn max_revision_id(&self) -> Option<u64> {
        todo!()
    }
}
