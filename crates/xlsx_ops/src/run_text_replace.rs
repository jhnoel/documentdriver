use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TextReplace is text.replace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TextReplace {
    #[tag(json = "at", doc = "A range (Budget!A1:D10) or a sheet (sheet:Budget).")]
    pub at: TextScope,
    #[tag(json = "select", doc = "Exact text to find: case-sensitive, no normalisation.")]
    pub select: String,
    #[tag(json = "with", doc = "The replacement text.")]
    pub with: String,
    #[tag(json = "occurrence", doc = "1-based: which match, counting every match of every cell in row-major order.", default_ = "null")]
    pub occurrence: Option<u32>,
    #[tag(json = "all,omitzero", doc = "Replace every match. Not with `occurrence`.", default_ = "false")]
    pub all: bool,
}

impl Spec for TextReplace {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTextReplace is text.replace's entry in the operation table.
// PORT: the Go variable opTextReplace (run_text_replace.go:26); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_text_replace() -> OpDef {
    todo!()
}

impl TextReplace {
    /// Run (chunk G4) reads the cells of the scope (Sheet.Each) whose value
    /// is text: shared strings (through the workspace's SST, decoded and
    /// _xHHHH_-unescaped), inline strings and t="str" formula results are
    /// not searched (a formula cell is never a match). Matches are counted
    /// per occurrence of select in a cell's text, cells in row-major order.
    ///
    ///   - Without occurrence or all: one match is replaced; none is
    ///     not_found (path select); more is ambiguous with Matches (path
    ///     select).
    ///   - occurrence n with fewer matches: not_found (path occurrence).
    ///   - A rich-text cell (a shared string with runs <r>, or an inline
    ///     string with runs) that would change is operation_failed (path
    ///     at): its runs cannot be kept.
    ///   - A changed cell is written as an inline string (Sheet.RenderCell
    ///     with its s kept); the shared strings are never changed (decision
    ///     11).
    ///   - A cell in a table's header row that would change is
    ///     operation_failed (decision 13).
    ///   - Changed: each changed cell, as a one-cell range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// inlineRuns detects direct run children of the inline string without
/// building a tree. It scans a cell inside a wrapper element (depth 1), so
/// the cell is at depth 2 and its inline string at depth 3.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct InlineRuns {
    pub(crate) prefix: String,
    pub(crate) depth: i64,
    pub(crate) is_depth: i64,
    pub(crate) rich: bool,
}

impl ooxml_tree::Visitor for InlineRuns {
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

impl InlineRuns {
    /// Start tracks nesting and marks rich inline strings with direct run children.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End unwinds nesting and clears the inline-string depth when its element closes.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf does nothing, as inlineRuns only tracks element nesting.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
