//! Which array formula or data table of more than one cell holds a cell.
use crate::*;
use xlsx_sheet::Anchor;

/// Bounds are first row, first column, last row and last column.
type Bounds = (i64, i64, i64, i64);

/// NONE holds no cell and adds nothing to a union.
const NONE: Bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);

/// Arrays finds the first anchor, in the order of the sheet's live anchors,
/// whose ref of more than one cell holds a cell. It is a binary tree over
/// the anchors in that order, each node with the bounds of what is below
/// it, so a cell outside every array costs a few steps and not a walk over
/// all of them. A sheet whose refs overlap gets the same answer as the
/// walk, only slower.
#[derive(Debug, Default)]
pub(crate) struct Arrays {
    /// the anchors of more than one cell
    anchors: Vec<Anchor>,
    /// the tree: node i has the children 2i and 2i+1, and leaf is where the
    /// anchors' own nodes start
    nodes: Vec<Bounds>,
    leaf: usize,
}

impl Arrays {
    /// new indexes the anchors of more than one cell of live.
    fn new<'a>(live: impl Iterator<Item = &'a Anchor>) -> Arrays {
        let anchors: Vec<Anchor> = live.filter(|a| fills_more(a)).copied().collect();
        let leaf = anchors.len().next_power_of_two();
        let mut nodes = vec![NONE; if anchors.is_empty() { 0 } else { 2 * leaf }];
        for (node, a) in nodes.iter_mut().skip(leaf).zip(&anchors) {
            *node = a.ref_.bounds();
        }
        let mut arrays = Arrays {
            anchors,
            nodes,
            leaf,
        };
        for i in (1..leaf).rev() {
            arrays.join(i);
        }
        arrays
    }

    /// join makes node i, when there is one, the union of its children.
    fn join(&mut self, i: usize) {
        if let Some(&[a, b]) = self.nodes.get(2 * i..2 * i + 2) {
            self.nodes[i] = (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
        }
    }

    /// at returns the first anchor whose ref holds (row, col).
    fn at(&self, row: i64, col: i64) -> Option<Anchor> {
        if self.nodes.is_empty() {
            return None;
        }
        // Node 1 is the root; a node's second child waits while the first
        // is looked at.
        let mut todo = vec![1];
        while let Some(i) = todo.pop() {
            let Some(&(r1, c1, r2, c2)) = self.nodes.get(i) else {
                continue;
            };
            if row < r1 || row > r2 || col < c1 || col > c2 {
                continue;
            }
            if i >= self.leaf {
                return self.anchors.get(i - self.leaf).copied();
            }
            todo.extend([2 * i + 1, 2 * i]);
        }
        None
    }

    /// remove takes gone out and reports whether it could: an anchor that is
    /// not where the order of the cells puts it is not found.
    fn remove(&mut self, gone: &Anchor) -> bool {
        let cell = (gone.row, gone.col);
        let at = self.anchors.binary_search_by_key(&cell, |a| (a.row, a.col));
        let Some(i) = at.ok().filter(|&i| self.anchors[i] == *gone) else {
            return false;
        };
        let mut i = i + self.leaf;
        self.nodes[i] = NONE;
        while i > 1 {
            i /= 2;
            self.join(i);
        }
        true
    }
}

/// fills_more reports whether a's ref has more than one cell.
fn fills_more(a: &Anchor) -> bool {
    let (r1, c1, r2, c2) = a.ref_.bounds();
    r1 != r2 || c1 != c2
}

impl Sheet {
    /// array_at returns the array formula or data table of more than one
    /// cell that holds (row, col), as the edits leave the sheet: the first
    /// of anchors() whose ref does.
    pub fn array_at(&self, row: i64, col: i64) -> Option<Anchor> {
        let mut arrays = self.arrays.borrow_mut();
        arrays
            .get_or_insert_with(|| Arrays::new(self.live.borrow().iter()))
            .at(row, col)
    }

    /// arrays_edited keeps array_at in step with an edit that made the
    /// anchor was the anchor now. One that adds an array of more than one
    /// cell has the next call index the sheet anew.
    pub(crate) fn arrays_edited(&self, was: Option<Anchor>, now: Option<Anchor>) {
        let mut arrays = self.arrays.borrow_mut();
        let Some(index) = arrays.as_mut() else {
            return;
        };
        let added = now.as_ref().is_some_and(fills_more);
        if added || was.is_some_and(|a| fills_more(&a) && !index.remove(&a)) {
            *arrays = None;
        }
    }
}
