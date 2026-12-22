use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// commentSpan is a comment range in one paragraph's all-view offsets.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CommentSpan {
    pub(crate) id: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// documentCommentAnchors maps each comment id to its ranges, paragraph by
/// paragraph, in the final-view selection space (commands/reading.rs
/// comment_anchors): the paragraph address, start and end, the selected
/// text and its occurrence, the all-view locator, and the marked text when
/// it differs from the selection. A range open at a paragraph's end
/// continues at the start of the next.
pub(crate) fn document_comment_anchors(st: &docx_model::Document) -> std::collections::BTreeMap<String, Vec<std::collections::BTreeMap<String, Rc<dyn std::any::Any>>>> {
    todo!()
}

/// occurrenceAt is the 1-based index of the non-overlapping match of sel in
/// s that starts at character start, or nil when none does.
pub(crate) fn occurrence_at(s: &str, sel: &str, start: i64) -> Option<Rc<dyn std::any::Any>> {
    todo!()
}

/// walkAnchors records comment ranges and counts all-view text offsets
/// below n. Between paragraphs it updates open ranges and dispatches whole
/// paragraphs to paragraph. Within one paragraph (off set) it counts each
/// element as the paragraph text does (model.ShownAs, model.BuildSegments),
/// inRun saying whether n is a run, and skips nested stories. Recursion is
/// bounded by the tokenizer's depth limit.
pub(crate) fn walk_anchors(n: Node, in_run: bool, off: Option<&mut i64>, active: &mut Vec<CommentSpan>, spans: Option<&mut Vec<CommentSpan>>, paragraph: Option<&mut dyn FnMut(Node)>) {
    todo!()
}
