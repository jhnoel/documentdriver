use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// AddMerge returns mergeCells (Sheet.Element's bytes, "" for none) with
/// <mergeCell ref="area"/> appended and count updated (made when ""). An
/// area overlapping an existing merge is a Rejection (operation_failed,
/// detail the merge it overlaps).
pub fn add_merge(merge_cells: &str, prefix: &str, area: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// RemoveMerge returns mergeCells without the mergeCell whose ref is area
/// (compared normalised), count updated; "" when it empties (R7). A
/// missing merge is a Rejection (not_found).
pub fn remove_merge(merge_cells: &str, area: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// mergeArea parses s as an A1 cell or area (formula.ParseArea); s that
/// is not one is the merge kernel's "invalid merge range" error.
pub(crate) fn merge_area(s: &str) -> std::result::Result<xlsx_formula::Range, gostd::Error> {
    todo!()
}

/// setMergeCount returns s with its mergeCells count attribute set to n
/// (xmlscan.EditTag on the root tag: an existing count keeps its quote
/// and spacing, a missing one is inserted right after the last
/// attribute, or after the tag name).
pub(crate) fn set_merge_count(s: &str, n: i64) -> std::result::Result<String, gostd::Error> {
    todo!()
}
