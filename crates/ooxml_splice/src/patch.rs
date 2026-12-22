use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Span is a byte range [Start, End) of a part's original string. A span
/// with Start == End is an insertion point.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

gostd::sentinel! {
    /// ErrOverlap is returned by Replace when a span overlaps a replacement
    /// already in the patch.
    pub fn err_overlap = "splice: span overlaps an earlier replacement"
}

/// Patch is a part's original string and the replacements made to it. The
/// zero value is not usable; call New.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Patch {
    pub(crate) orig: String,
    /// by Start; insertions at one point in call order
    pub(crate) edits: RefCell<Vec<Edit>>,
    /// delta is Len() - len(orig).
    pub(crate) delta: Cell<i64>,
    /// checked is set when Check has passed and nothing changed since.
    pub(crate) checked: Cell<bool>,
    /// wellFormed says the caller proved orig a well-formed document
    /// (NewWellFormed): Check may stop once every span is placed.
    pub(crate) well_formed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Edit {
    pub span: Span,
    pub(crate) repl: String,
}

/// New returns an empty patch over orig. The patch keeps orig, not a
/// copy.
pub fn new(orig: &str) -> Rc<Patch> {
    todo!()
}

/// NewWellFormed is New over an original the caller has already proved
/// to be a well-formed XML document: it tokenised exactly these bytes in
/// full (tree.Scan, tree.Check or a parse) without an error. Check then
/// trusts the original past the last span and stops its scan there, so
/// a patch near the start of a large part costs the bytes up to its last
/// span, not the part. Passing an original that was not proved breaks
/// Check's promise.
pub fn new_well_formed(orig: &str) -> Rc<Patch> {
    todo!()
}

impl Patch {
    /// Original returns the string the patch is over.
    pub fn original(&self) -> String {
        todo!()
    }

    /// Replace replaces the span [start, end) of the original with repl
    /// (start == end inserts repl at start; an empty repl deletes the span).
    /// A replacement equal to the bytes it replaces is dropped, so an
    /// identity write leaves the patch empty. Spans may be given in any
    /// order, but may not overlap one another (an insertion point may touch
    /// a span's ends; several insertions at one point keep their call
    /// order). Whether the span is a run of whole nodes and repl is
    /// well-formed content is proved by Check.
    pub fn replace(&self, start: i64, end: i64, repl: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Empty reports whether the patch changes nothing.
    pub fn empty(&self) -> bool {
        todo!()
    }

    /// Len returns the length in bytes of the patched result.
    pub fn len(&self) -> i64 {
        todo!()
    }

    /// Spans returns the spans of the original the patch replaces, in order.
    pub fn spans(&self) -> Vec<Span> {
        todo!()
    }

    /// WriteTo writes the patched result to w: the original between the
    /// spans, the replacements in their place. The original's bytes are
    /// written as they are when w takes strings (io.StringWriter), and
    /// otherwise through one small buffer, never as a copy of a whole span.
    pub fn write_to(&self, w: &mut dyn std::io::Write) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

/// chunkWriter writes strings to a writer that takes only bytes, through
/// one buffer of chunkSize, so a long string is not copied whole.
pub(crate) struct ChunkWriter {
    pub(crate) w: Box<dyn std::io::Write>,
    pub(crate) buf: Vec<u8>,
}

pub(crate) const CHUNK_SIZE: i64 = 32768;

impl ChunkWriter {
    /// WriteString writes s to the underlying writer through a buffer, returning bytes written.
    pub fn write_string(&mut self, s: &str) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

impl Patch {
    /// String returns the patched result. It copies the whole part; WriteTo
    /// streams it instead.
    pub fn string(&self) -> String {
        todo!()
    }
}
