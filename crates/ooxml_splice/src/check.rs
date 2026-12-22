use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrSpan is returned by Check when a span is not a run of whole sibling
    /// nodes inside the document element.
    pub fn err_span = "splice: span is not a run of whole sibling nodes"
}

gostd::sentinel! {
    /// ErrReplacement is returned by Check when a replacement is not
    /// well-formed content where it lands.
    pub fn err_replacement = "splice: replacement is not well-formed content"
}

impl Patch {
    /// Check proves that the patched result is a well-formed XML document
    /// without building it: it scans the original once (which must be well
    /// formed) and checks that every span starts and ends at node boundaries
    /// of the same element, at or below the document element, so that it
    /// covers whole sibling nodes (an insertion point is such a boundary), and
    /// that every replacement is well-formed content in the namespace scope of
    /// that element. Then the result is the original with runs of whole
    /// sibling nodes swapped for well-formed content, which is well formed.
    /// Memory is in the original's depth and the number of replacements, not
    /// its size. A passing result is remembered until the patch changes.
    /// Over an original from NewWellFormed the scan stops once the last span
    /// is placed: what follows was already proved well formed.
    pub fn check(self: &Rc<Self>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// checkJunctions checks the one fault that whole pieces cannot have
    /// alone but their concatenation can: "]]>" in character data across a
    /// junction, where text of one piece meets text of the next ("]]" before
    /// a deleted node and ">" after it). Pieces end at node boundaries, so a
    /// "]]>" across a junction is never markup (a CDATA section, comment or
    /// tag is whole within its piece), and nothing else in character data
    /// spans pieces: each piece is valid UTF-8 with whole references.
    pub(crate) fn check_junctions(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

gostd::sentinel! {
    /// errPlaced ends Check's scan of a proved original once every span is
    /// placed.
    pub(crate) fn err_placed = "splice: every span placed"
}

/// checker is the Visitor Check scans with. Each element inside the
/// document gets an id; a boundary is a position between two nodes of
/// one element's content (its start, its end, or between children), and
/// a span is valid when both its ends are boundaries of the same element.
#[derive(Clone)]
pub(crate) struct Checker {
    pub(crate) p: Rc<Patch>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) next_id: i64,
    /// i is the next edit whose start has not been reached, j the next
    /// whose end has not; parent holds, for each edit whose start was
    /// reached, the element it starts in.
    pub(crate) i: i64,
    pub(crate) j: i64,
    pub(crate) parent: Vec<i64>,
    pub(crate) err: Option<gostd::Error>,
}

impl ooxml_tree::Visitor for Checker {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// frame is an open element: its id and the namespace declarations on
/// its start tag.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Frame {
    pub(crate) id: i64,
    pub(crate) decls: Vec<NsDecl>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NsDecl {
    pub(crate) attr: String,
    pub(crate) value: String,
}

impl Checker {
    /// Start records the element start tag as a boundary and opens its frame for span checking.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End records the element end tag as a boundary and closes its frame.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf records a leaf node's start and end as boundaries of the innermost element.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// boundary records that x is a boundary of the innermost open element:
    /// edits starting at x start there (and their replacement is checked in
    /// its scope), edits ending at x must have started in the same element.
    /// Boundaries arrive in increasing order, so an edit end or start passed
    /// over is not at a boundary.
    pub(crate) fn boundary(&mut self, x: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// spanErr returns an ErrSpan error stating edit k's start or end is misplaced.
    pub(crate) fn span_err(&self, k: i64, which: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// fail records err for Check to return and returns it to stop the scan.
    pub(crate) fn fail(&mut self, err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// checkRepl checks that repl is well-formed content in the namespace
    /// scope of the open elements: it scans repl inside a wrapper element
    /// declaring every namespace in scope.
    pub(crate) fn check_repl(&self, repl: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NopVisitor {
}

impl ooxml_tree::Visitor for NopVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl NopVisitor {
    /// Start returns nil, as nopVisitor ignores scanned elements.
    pub fn start(self, _arg0: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End returns nil, as nopVisitor ignores scanned elements.
    pub fn end(self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf returns nil, as nopVisitor ignores scanned nodes.
    pub fn leaf(self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
