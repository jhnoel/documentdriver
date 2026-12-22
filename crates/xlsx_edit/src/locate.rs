use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// errLex is returned when the bytes at a position are not a node: the
    /// source is not the well-formed part the caller indexed.
    pub(crate) fn err_lex = "edit: worksheet bytes are not where the index says"
}

/// child is one top-level element of the worksheet root.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Child {
    pub(crate) local: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// layout is where things are in one worksheet text.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Layout {
    /// prefix is the root's prefix with its colon ("x:"), "" for the
    /// default namespace; new elements are written with it. ns is the
    /// root's namespace (Transitional or Strict).
    pub(crate) prefix: String,
    pub(crate) ns: String,
    /// decls are the root's namespace declarations as written
    /// (` xmlns="…" xmlns:r="…"`), for checking a fragment in its scope.
    pub(crate) decls: String,
    /// contentStart and contentEnd bound the root's content: from the end
    /// of its start tag to the start of its end tag.
    pub(crate) content_start: i64,
    pub(crate) content_end: i64,
    /// children are the root's element children in document order.
    pub(crate) children: Vec<Child>,
    /// sd is sheetData's index in children; sdEmpty says it is an
    /// empty-element tag; sdInner and sdInnerEnd bound its content when
    /// it is not.
    pub(crate) sd: i64,
    pub(crate) sd_empty: Cell<bool>,
    pub(crate) sd_inner: Cell<i64>,
    pub(crate) sd_inner_end: Cell<i64>,
}

/// locateLayout finds the layout of src, whose index is ix: the root, its
/// top-level children, and sheetData (whose rows are skipped by jumping
/// from the last indexed row's start to its end). It reads the head, the
/// last row and the tail only.
pub(crate) fn locate_layout(src: &str, ix: &xlsx_sheet::Index) -> std::result::Result<Rc<Layout>, gostd::Error> {
    todo!()
}

/// xmlnsFor returns the namespace declaration name for a tag prefix ("xmlns:x", or "xmlns" when empty).
pub(crate) fn xmlns_for(prefix: &str) -> String {
    todo!()
}

/// sheetDataEnd returns the end of the sheetData element whose start tag
/// is n, filling l's sheetData fields. Its rows are not lexed: the scan
/// resumes at the end of the last indexed row (or at the start of the
/// content when there is none) and must meet only text, comments and
/// sheetData's end tag; a row the index does not hold (one Scan skipped)
/// is errLex.
pub(crate) fn sheet_data_end(src: &str, n: ooxml_xmlscan::Token, ix: &xlsx_sheet::Index, l: &Layout) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

impl Layout {
    /// element returns the top-level children named local, in order.
    pub(crate) fn element(&self, local: &str) -> Vec<Child> {
        todo!()
    }

    /// insertPoint returns where a new top-level element named local goes:
    /// the start of the first existing child the worksheet's schema order
    /// puts after it, else the end of the root's content. Children the order
    /// does not know (foreign elements) do not move the point.
    pub(crate) fn insert_point(&self, local: &str) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

/// rowSpan is one located row.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowSpan {
    pub(crate) num: i64,
    /// the start tag is src[start:tagEnd]
    pub(crate) start: i64,
    pub(crate) tag_end: i64,
    pub(crate) end: i64,
    /// an empty-element tag
    pub(crate) empty: bool,
    /// content bounds (innerStart == inner when empty)
    pub(crate) inner_start: i64,
    pub(crate) inner: i64,
}

/// cellSpan is one located cell of a row.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CellSpan {
    pub(crate) col: i64,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// findRow returns the position in ix of row num and whether it is there;
/// when it is not, the position is where it would be inserted.
pub(crate) fn find_row(ix: &xlsx_sheet::Index, num: i64) -> (i64, bool) {
    todo!()
}

/// locateRow returns the span of the i-th indexed row of src.
pub(crate) fn locate_row(src: &str, ix: &xlsx_sheet::Index, i: i64) -> std::result::Result<RowSpan, gostd::Error> {
    todo!()
}

/// rowChildren returns the element children of row r: its cells, with
/// their columns, and the start of the first child that is not a cell
/// (extLst), or r.inner when there is none. A cell's column is its r
/// attribute, or the one after the previous cell's when r is absent, as
/// sheet.Scan counts.
pub(crate) fn row_children(src: &str, r: RowSpan) -> std::result::Result<(Vec<CellSpan>, i64), gostd::Error> {
    todo!()
}
