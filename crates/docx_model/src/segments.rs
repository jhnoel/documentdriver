use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RevWrap is the tracked-change wrapper a segment sits in.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum RevWrap {
    #[default]
    WrapNone = 0,
    WrapIns = 1,
    WrapDel = 2,
}

/// Segment is one element of a paragraph's text (ShownAs: a text,
/// character or object element) with its character span in the
/// paragraph's all-view text, where deleted text still occupies
/// positions, or a stray element (ShownStray), which occupies none: it
/// stands between characters, and a selection must not span it. Offsets
/// count Unicode scalar values.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Segment {
    pub text: String,
    /// the w:t, w:delText, w:br, w:cr, object or stray element
    pub leaf: Node,
    /// the enclosing w:r, or nil (see BuildSegments)
    pub run: Option<Node>,
    /// the enclosing w:ins/w:del wrapper, or nil
    pub wrapper: Node,
    pub wrap: RevWrap,
    pub start: i64,
    pub end: i64,
    /// Stray: Leaf is content read does not show (ShownStray); Text is
    /// empty and Start equals End.
    pub stray: bool,
}

/// BuildSegments returns the paragraph's segments in document order, its
/// elements counted as ParagraphText counts them (ShownAs). Nested story
/// paragraphs and paragraph properties occupy no offsets; of a
/// paragraph-level mc:AlternateContent only the effective branch does.
///
/// docxdriver 0.5.2 panics ("text element inside a run") on a w:t or
/// w:delText that is not inside a w:r of the paragraph; here such a leaf
/// is a stray segment.
pub fn build_segments(p: Node) -> Vec<Segment> {
    todo!()
}

/// collectSegments appends the segments of n's children to out, advancing
/// off by rune counts; inRun says whether n is a run.
pub(crate) fn collect_segments(n: Node, wrapper: impl Into<Option<Node>>, wrap: RevWrap, in_run: bool, off: &mut i64, out: &mut Vec<Segment>) {
    todo!()
}

/// enclosingRun returns the nearest w:r ancestor of n below its paragraph.
pub(crate) fn enclosing_run(n: Node) -> Option<Node> {
    todo!()
}

/// AllText concatenates the segments' text.
pub fn all_text(segs: &[Segment]) -> String {
    todo!()
}

/// CharSlice returns the characters [start, end) of s, counting Unicode
/// scalar values; out-of-range bounds are clipped.
pub fn char_slice(s: &str, start: i64, end: i64) -> String {
    todo!()
}
