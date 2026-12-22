use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// OpStatus is the status of one operation on one object kind.
pub type OpStatus = String;

/// Operation statuses.
pub const IMPLEMENTED: &str = "implemented";

/// the plan fails with a reason the design gives
pub const REFUSED_BY_DESIGN: &str = "refused-by-design";

/// the plan fails with ops.ErrNotImplemented
pub const NOT_YET: &str = "not-yet";

/// the design excludes it
pub const OP_NON_GOAL: &str = "non-goal";

/// Kinds are the matrix's columns: the design's object kinds, slide
/// for the slide operations, and document for the operations on the
/// package (document.set_properties).
pub static KINDS: &'static [&'static str] = &["shape", "connector", "group", "picture", "other", "slide", "document"];

/// OpRow is one row of the operation matrix: an operation of the design's
/// table, or one field of object.set, with its status per kind ("" where
/// the operation does not apply to the kind).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpRow {
    pub op: String,
    pub field: String,
    pub cells: std::collections::BTreeMap<String, OpStatus>,
    pub notes: std::collections::BTreeMap<String, String>,
}

/// otherReadOnly notes the cells refused because graphic frames and
/// content parts are read-only (design: Objects).
pub(crate) static OTHER_READ_ONLY: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("other", "graphic frames and ink are read-only (id, kind, bounds, raw XML); refused when the operation resolves its target"),
]));

/// tableShapeNote begins the notes of the row and column operations.
pub(crate) const TABLE_SHAPE_NOTE: &str = "tables only (graphic frames holding an a:tbl), run on the merged table fixture (pptxtest.MergedTableSlide)";

/// Operations is the operation matrix, checked by running each cell's plan
/// on the probe deck (TestOperationsMatchBehaviour): implemented cells
/// must succeed, not-yet cells fail with ops.ErrNotImplemented, refused
/// and non-goal cells fail with another error.
// PORT: the Go variable Operations (ops.go:40); use a LazyLock or thread_local if building it per call costs.
pub fn operations() -> Vec<OpRow> {
    todo!()
}
