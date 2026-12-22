use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Body is a text body: its paragraphs in order, and whether the stored
/// text ended in \n (Terminated), which a P2 write reproduces as Visio
/// writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Body {
    pub paras: Vec<Para>,
    pub terminated: bool,
}

/// Para is one paragraph and the Paragraph row (pp IX) in force at its
/// start, -1 when no pp marker precedes it (row 0 applies, as Visio
/// does).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Para {
    pub pp: i64,
    pub runs: Vec<Run>,
}

/// Run is a stretch of text under one Character row (cp IX, -1 when no
/// marker precedes it), a line break (Br), or a field: Field >= 0 is the
/// Field row IX of a field read from the file, Text its cached text. A
/// field placeholder read from HTML (ParseHTML) is not resolved yet: Ref
/// is its data-ref as written ("page0/s5/field:2", the shape's second
/// field in text order, as Render numbers them) and Field is -1; the
/// operation that writes the text checks Ref's shape and sets Field to
/// the IX of that shape's n-th fld (docs/vsdx-design.md, K5 ruling).
/// A run is a field when Field >= 0 or Ref is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Run {
    pub cp: i64,
    pub text: String,
    pub br: bool,
    pub field: i64,
    pub ref_: String,
}

/// MaxText bounds the characters one Text element may yield; a longer
/// one is cut with a note (the contract's output bound, as xlsx's
/// 32,767).
pub const MAX_TEXT: i64 = 1048576;

/// Parse reads a Text element into a body. Unknown child elements are
/// skipped and counted in skipped (a note). Chunk T1.
pub fn parse(el: impl Into<Option<Node>>) -> (Body, i64) {
    todo!()
}

/// Plain returns the body's text as find matches it and read's text
/// shows it: each paragraph followed by "\n" except the last, a break as
/// "\n", a tab as "\t", a field as its cached text. It does not restore
/// a trailing "\n" the stored text had (the model has no paragraph for
/// it). Chunk T1.
pub fn plain(b: &Body) -> String {
    todo!()
}
