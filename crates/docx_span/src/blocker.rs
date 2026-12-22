use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// blockerLabels are the structures a span op may not cross, by local name
/// in any namespace, with docxdriver's labels (typed.rs BLOCKERS): an edit
/// across one cannot keep it whole. The objects among them (drawings, note
/// references) count one character, so a selection that covers one is
/// visible in the selected text.
pub(crate) static BLOCKER_LABELS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("commentRangeEnd", "comment"),
    ("commentRangeStart", "comment"),
    ("commentReference", "comment"),
    ("drawing", "drawing"),
    ("endnoteReference", "note"),
    ("fldChar", "field"),
    ("fldSimple", "field"),
    ("footnoteReference", "note"),
    ("object", "drawing"),
    ("pict", "drawing"),
    ("sdt", "structured document tag"),
]));

/// BlockerLabel returns the blocker label of element n alone, and whether
/// it is a blocker: one of docxdriver's blocking structures.
pub fn blocker_label(n: impl Into<Option<Node>>) -> Option<String> {
    todo!()
}

/// Blocker returns the first of docxdriver's blocking structures in nodes
/// or anywhere below them, in document order (as docxdriver scans), and
/// its label.
pub fn blocker(nodes: &[Node]) -> Option<(String, Node)> {
    todo!()
}

/// Unknown returns the paragraph content in nodes or below them that the
/// taxonomy does not name (model.KindUnknown), outside objects and
/// properties, in document order. Isolation never rewrites it; an
/// operation that would drop or rewrite the span's content (a direct
/// replacement) must keep each whole or refuse, while one that only marks
/// the span (a comment, a bookmark, a tracked deletion) leaves it as it is.
pub fn unknown(nodes: &[Node]) -> Vec<Node> {
    todo!()
}

impl Isolated {
    /// Blocker returns the first of docxdriver's blocking structures in the
    /// isolated span, and its label.
    pub fn blocker(&self) -> Option<(String, Node)> {
        todo!()
    }

    /// Unknown returns the unknown content in the isolated span (Unknown).
    pub fn unknown(&self) -> Vec<Node> {
        todo!()
    }

    /// Crossed returns the first blocking structure the isolated span crosses
    /// the edge of (docxdriver's scan between the selection's paragraph-level
    /// anchors meets it): one that encloses some of the units but not all of
    /// them, and its label. A span wholly inside one (text in a content
    /// control) does not cross it.
    pub fn crossed(&self) -> Option<(String, Node)> {
        todo!()
    }
}
