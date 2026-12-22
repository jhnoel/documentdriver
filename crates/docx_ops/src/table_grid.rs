use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// vmerge is a cell's vertical-merge state.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Vmerge {
    #[default]
    VmNone = 0,
    VmRestart = 1,
    VmContinue = 2,
}

/// gridCell is one cell placed on the grid.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GridCell {
    pub(crate) tc: Node,
    /// col is the 0-based grid column the cell starts at; span the number
    /// of grid columns it takes (at least 1).
    pub(crate) col: i64,
    pub(crate) span: i64,
    pub(crate) merge: Vmerge,
    /// hmerge reports a legacy w:hMerge.
    pub(crate) hmerge: bool,
}

/// gridRow is one row placed on the grid.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GridRow {
    pub(crate) tr: Node,
    /// before and after are w:gridBefore and w:gridAfter.
    pub(crate) before: i64,
    pub(crate) after: i64,
    pub(crate) cells: Vec<GridCell>,
}

impl GridRow {
    /// starting returns the index of the cell that starts at grid column col,
    /// or -1.
    pub(crate) fn starting(&self, col: i64) -> i64 {
        todo!()
    }

    /// index returns the position of tc among the row's cells, or -1.
    pub(crate) fn index(&self, tc: Node) -> i64 {
        todo!()
    }
}

/// tableGrid is a table laid on its grid.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TableGrid {
    pub(crate) tbl: Node,
    /// grid is the w:tblGrid (nil when the table has none) and cols its
    /// w:gridCol children.
    pub(crate) grid: Option<Node>,
    pub(crate) cols: Vec<Node>,
    pub(crate) rows: Vec<GridRow>,
}

/// gridValue is a non-negative integer property w:local/@w:val of
/// container c, or def when it is absent or unreadable.
pub(crate) fn grid_value(c: impl Into<Option<Node>>, local: &str, def: i64) -> i64 {
    todo!()
}

/// cellOf places one cell starting at grid column col.
pub(crate) fn cell_of(tc: Node, col: i64) -> GridCell {
    todo!()
}

/// layRow places row tr on the grid.
pub(crate) fn lay_row(tr: Node) -> GridRow {
    todo!()
}

/// readGrid lays table t on its grid.
pub(crate) fn read_grid(t: Node) -> TableGrid {
    todo!()
}

impl TableGrid {
    /// rowIndex returns the position of tr among the table's rows, or -1.
    pub(crate) fn row_index(&self, tr: Node) -> i64 {
        todo!()
    }

    /// verticalRun returns the cells of the vertical merge that starts at the
    /// restart cell ci of row ri: the restart and each continuation below it
    /// at the same grid column. A cell that is not a restart is its own run.
    /// ok is false when a continuation spans other columns than the restart.
    pub(crate) fn vertical_run(&self, ri: i64, ci: i64) -> Option<(Vec<Node>, i64)> {
        todo!()
    }

    /// regular reports whether the table is a plain rectangle: at least one
    /// cell per row, the same number in every row, no merged cell, no skipped
    /// grid columns (docxdriver's table_structure.rs regular). The row, column
    /// and merge edits take only such a table.
    pub(crate) fn regular(&self) -> Option<i64> {
        todo!()
    }
}

/// hasSpanElement reports whether a cell's w:gridSpan says anything but 1
/// (an unreadable value counts: the cell's extent is unknown).
pub(crate) fn has_span_element(tc: Node) -> bool {
    todo!()
}
