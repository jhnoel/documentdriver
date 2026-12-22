use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// activeSet answers, during the row-major pass, which anchor's ref holds
/// a cell. An anchor joins when its cell is read and leaves once the pass
/// is below its ref's last row. Excel never lets two array formulas or
/// data tables overlap, so the refs active at one row are disjoint in
/// columns: the set is kept sorted by first column and a lookup is a
/// binary search. Cost: O(log k) per lookup and O(k) per join or leave,
/// with k the anchors active at once; memory O(k).
///
/// On a malformed sheet whose refs overlap, a cell is given to the active
/// anchor with the greatest first column at or before it if that ref holds
/// it, else to none; the answer is deterministic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ActiveSet {
    /// Index.anchors, shared
    pub(crate) anchors: Vec<Anchor>,
    /// indexes into anchors, sorted by Ref first column
    pub(crate) by_col: Vec<i32>,
    /// the same indexes, a min-heap by Ref last row
    pub(crate) ends: EndHeap,
}

impl ActiveSet {
    /// join adds anchor i (already appended to anchors).
    pub(crate) fn join(&mut self, i: i64) {
        todo!()
    }

    /// advance drops the anchors whose refs end above row.
    pub(crate) fn advance(&mut self, row: i64) {
        todo!()
    }

    /// lookup returns the 1-based index of the anchor whose ref holds
    /// (row, col) when that cell is not the anchor itself, or 0. The caller
    /// has advanced to row. Only the active anchor with the greatest first
    /// column at or before col is checked: on a valid sheet it is the only
    /// candidate.
    pub(crate) fn lookup(&self, row: i64, col: i64) -> i64 {
        todo!()
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct EndItem {
    pub(crate) row: i64,
    pub(crate) id: i32,
}

/// endHeap is a min-heap of anchors by the last row of their ref.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct EndHeap(pub Vec<EndItem>);

impl EndHeap {
    /// Len returns the number of items in the heap.
    pub fn len(&self) -> i64 {
        todo!()
    }

    /// Less reports whether the item at i is ordered before the item at j, by row then id.
    pub fn less(&self, i: i64, j: i64) -> bool {
        todo!()
    }

    /// Swap exchanges the items at i and j in the heap.
    pub fn swap(&mut self, i: i64, j: i64) {
        todo!()
    }

    /// Push appends x, an endItem, to the heap.
    pub fn push(&mut self, x: &dyn std::any::Any) {
        todo!()
    }

    /// Pop removes and returns the heap's last item, the smallest after heap's swap.
    pub fn pop(&mut self) -> Rc<dyn std::any::Any> {
        todo!()
    }
}
