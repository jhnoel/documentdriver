use crate::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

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
#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveSet {
    /// the anchors of Index.anchors, in its order
    pub(crate) anchors: Vec<Anchor>,
    /// indexes into anchors, sorted by Ref first column
    pub(crate) by_col: Vec<i32>,
    /// the same indexes, a min-heap by Ref last row
    pub(crate) ends: BinaryHeap<Reverse<EndItem>>,
}

impl ActiveSet {
    /// join adds anchor i (already appended to anchors).
    pub(crate) fn join(&mut self, i: i64) {
        let a = self.anchors[i as usize];
        let c = a.ref_.from.col;
        let k = self.after(c);
        self.by_col.insert(k, i as i32);
        self.ends.push(Reverse(EndItem {
            row: a.ref_.to.row,
            id: i as i32,
        }));
    }

    /// after returns the position in by_col past the anchors whose refs start
    /// at or before col.
    fn after(&self, col: i64) -> usize {
        self.by_col
            .partition_point(|&id| self.anchors[id as usize].ref_.from.col <= col)
    }

    /// advance drops the anchors whose refs end above row.
    pub(crate) fn advance(&mut self, row: i64) {
        while let Some(&Reverse(it)) = self.ends.peek() {
            if it.row >= row {
                break;
            }
            self.ends.pop();
            if let Some(j) = self.by_col.iter().position(|&id| id == it.id) {
                self.by_col.remove(j);
            }
        }
    }

    /// lookup returns the 1-based index of the anchor whose ref holds
    /// (row, col) when that cell is not the anchor itself, or 0. The caller
    /// has advanced to row. Only the active anchor with the greatest first
    /// column at or before col is checked: on a valid sheet it is the only
    /// candidate.
    pub(crate) fn lookup(&self, row: i64, col: i64) -> i64 {
        let k = self.after(col);
        if k == 0 {
            return 0;
        }
        let id = self.by_col[k - 1];
        let a = &self.anchors[id as usize];
        if !a.ref_.contains(row, col) || a.row == row && a.col == col {
            return 0;
        }
        i64::from(id) + 1
    }
}

/// EndItem is an anchor in the heap, ordered by the last row of its ref, then id.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct EndItem {
    pub(crate) row: i64,
    pub(crate) id: i32,
}
