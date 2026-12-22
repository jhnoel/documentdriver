//! The array and data-table anchors a plan has left.
use crate::sheet::CellKey;
use crate::*;

impl Sheet {
    /// anchors returns the array and data-table anchors of the base
    /// (Index.anchors) without those whose cell the overlay has emptied or
    /// given other content.
    pub fn anchors(&self) -> Vec<xlsx_sheet::Anchor> {
        let mut all = self.base_index().anchors();
        let cells = self.cells.borrow();
        if !cells.is_empty() {
            all.retain(|a| {
                let k = CellKey {
                    row: a.row as i32,
                    col: a.col as i32,
                };
                cells.get(&k).is_none_or(|p| p.anchor)
            });
        }
        all
    }
}
