use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Converted is what Convert did, by revision kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Converted {
    /// IDs are the w:id of every revision converted, in the order
    /// converted.
    pub ids: Vec<String>,
    pub inserted: i64,
    pub deleted: i64,
    pub marks: i64,
    pub rows: i64,
    pub formatting: i64,
}

impl Converted {
    /// Count is how many revisions were converted.
    pub fn count(&self) -> i64 {
        todo!()
    }
}

/// convEntry is one revision Convert may convert (revisions.rs
/// RevisionEntry).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ConvEntry {
    pub(crate) node: Node,
    pub(crate) para: Node,
    pub(crate) mark: bool,
    pub(crate) row: bool,
    /// a content wrapper; an insertion (w:ins, w:moveTo)
    pub(crate) content: bool,
    pub(crate) ins: bool,
}

/// ConvertOptions say what Convert converts.
#[derive(Clone, Default)]
pub struct ConvertOptions {
    /// Select picks the revisions (nil: all).
    pub select: Option<Rc<dyn Fn(Node) -> bool>>,
    /// Paragraphs, when set, limits Convert to the revisions of these
    /// paragraphs (and of the rows holding one); records outside
    /// paragraphs (table, row, cell and section properties) are then left.
    pub paragraphs: std::collections::HashMap<Node, bool>,
}

/// Convert settles the selected revisions under scope into amendment
/// formatting (revisions.rs convert_in, 37 CFR 1.121): inserted text
/// stays, underlined; deleted text comes back, struck through; text
/// deleted inside a converted insertion goes (it was never in the
/// source); paragraph marks and table rows stay, unmarked; property
/// changes are accepted. It writes no revision. Every change goes through
/// h, a region over scope.
pub fn convert(h: &Rc<ooxml_edit::Handle>, scope: impl Into<Option<Node>>, o: &ConvertOptions) -> std::result::Result<Converted, gostd::Error> {
    todo!()
}

/// wrapperText is the text of n's live and deleted text leaves.
pub(crate) fn wrapper_text(n: Node) -> Vec<char> {
    todo!()
}

/// replacementGaps are the places where a converted deletion and a
/// converted insertion meet with a word character on both sides
/// (revisions.rs replacement_gaps): the redline of a replaced word shares
/// one surrounding space between them, so converted they would run
/// together. Each is the last run of the first and the first run of the
/// second; a plain space goes between them.
pub(crate) fn replacement_gaps(entries: &[ConvEntry], removed: &std::collections::HashMap<Node, bool>) -> Vec<[Node; 2]> {
    todo!()
}

/// plainSpace puts one plain space run before right: left's run
/// properties without the underline or strike conversion gave it
/// (revisions.rs insert_plain_space).
pub(crate) fn plain_space(h: &ooxml_edit::Handle, left: Node, right: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// formatRuns underlines (property "u") or strikes ("strike") every run
/// in wrapper whose nearest revision wrapper it is, keeping an underline
/// or strike the run already has (revisions.rs format_runs).
pub(crate) fn format_runs(h: &ooxml_edit::Handle, wrapper: Node, property: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
