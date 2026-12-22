use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrRange is returned for a character range outside a paragraph's text.
    pub fn err_range = "span: range outside the paragraph's text"
}

/// Para is one paragraph of a working tree, read for selection: its
/// segments (model.BuildSegments) and, per segment, whether each
/// tracked-change view shows it. It is a snapshot: after a mutation, read
/// the paragraph again.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Para {
    pub node: Node,
    /// Segs are the paragraph's text leaves in document order, with their
    /// all-view offsets.
    pub segs: Vec<docx_model::Segment>,
    /// per segment, per view
    pub(crate) shown: Vec<[bool; 3]>,
}

/// Read reads paragraph p (a w:p of a working tree or of the read model).
pub fn read(p: Node) -> Para {
    todo!()
}

impl Para {
    /// Len returns the length of the paragraph's all-view text in characters.
    pub fn len(&self) -> i64 {
        todo!()
    }

    /// Shows reports whether view v shows segment i.
    pub fn shows(&self, v: docx_model::View, i: i64) -> bool {
        todo!()
    }

    /// Text returns the paragraph's text in view v: model.ParagraphText's.
    pub fn text(&self, v: docx_model::View) -> String {
        todo!()
    }

    /// toAll maps each character of view v's text to its all-view offset.
    pub(crate) fn to_all(&self, v: docx_model::View) -> Vec<i64> {
        todo!()
    }
}

/// Span is a character range [Start, End) of a paragraph in its all-view
/// offsets, where deleted text still occupies positions (the offsets of
/// read's revision and comment locators).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub para: Option<Node>,
    pub start: i64,
    pub end: i64,
}

impl Span {
    /// Empty reports whether the span covers no character (an insertion
    /// point).
    pub fn empty(self) -> bool {
        todo!()
    }
}

impl Para {
    /// Select maps characters [start, end) of view v's text to a span. A
    /// non-empty range runs from the all-view position of its first character
    /// to just after its last, so content view v hides between them is inside;
    /// an empty range is the point before character start of the view (after
    /// its last character at the end).
    pub fn select(&self, v: docx_model::View, start: i64, end: i64) -> std::result::Result<Span, gostd::Error> {
        todo!()
    }

    /// SelectAll returns the span of view v's whole text (a whole-paragraph
    /// anchor).
    pub fn select_all(&self, v: docx_model::View) -> Span {
        todo!()
    }
}

/// Match is one occurrence of a needle in a view's text: its character
/// range in that view and its span.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Match {
    /// in the view's text
    pub start: i64,
    pub end: i64,
    pub span: Span,
}

impl Para {
    /// Find returns the non-overlapping occurrences of needle in view v's
    /// text, left to right (as find and docxdriver's select count them). An
    /// empty needle matches nothing.
    pub fn find(&self, v: docx_model::View, needle: &str) -> Vec<Match> {
        todo!()
    }

    /// Offsets maps each character of view v's text to its all-view offset.
    pub fn offsets(&self, v: docx_model::View) -> Vec<i64> {
        todo!()
    }

    /// Point returns the all-view insertion point just after the first n
    /// characters of view v's text: right after the n-th character (before
    /// any content the view hides after it), or before the first character
    /// when n is 0 (after any hidden content before it). With no character
    /// in the view it is the end of the paragraph.
    pub fn point(&self, v: docx_model::View, n: i64) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}
