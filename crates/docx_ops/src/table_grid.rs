use crate::*;
use docx_model as model;
use ooxml_tree::Node;

/// vmerge is a cell's vertical-merge state.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Vmerge {
    #[default]
    None = 0,
    Restart = 1,
    Continue = 2,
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
        for (i, c) in self.cells.iter().enumerate() {
            if c.col == col {
                return i as i64;
            }
            if c.col > col {
                break;
            }
        }
        -1
    }

    /// index returns the position of tc among the row's cells, or -1.
    pub(crate) fn index(&self, tc: Node) -> i64 {
        self.cells
            .iter()
            .position(|c| c.tc == tc)
            .map_or(-1, |i| i as i64)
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
    let Some(n) = c.into().and_then(|c| model::child_w(c, local)) else {
        return def;
    };
    match model::parse_u32(&model::attr_or(n, "val")) {
        Some(v) if v <= 1 << 16 => v.into(),
        _ => def,
    }
}

/// cellOf places one cell starting at grid column col.
pub(crate) fn cell_of(tc: Node, col: i64) -> GridCell {
    let mut c = GridCell {
        tc,
        col,
        span: 1,
        merge: Vmerge::None,
        hmerge: false,
    };
    let Some(tcpr) = model::child_w(tc, "tcPr") else {
        return c;
    };
    c.span = grid_value(tcpr, "gridSpan", 1).max(1);
    if let Some(vm) = model::child_w(tcpr, "vMerge") {
        c.merge = if model::attr_or(vm, "val") == "restart" {
            Vmerge::Restart
        } else {
            Vmerge::Continue
        };
    }
    c.hmerge = model::child_w(tcpr, "hMerge").is_some();
    c
}

/// layRow places row tr on the grid.
pub(crate) fn lay_row(tr: Node) -> GridRow {
    lay_cells(tr, row_cells(tr))
}

/// layCells places row tr on the grid with the given cells.
pub(crate) fn lay_cells(tr: Node, cells: Vec<Node>) -> GridRow {
    let trpr = model::child_w(tr, "trPr");
    let mut r = GridRow {
        tr,
        before: grid_value(trpr, "gridBefore", 0),
        after: grid_value(trpr, "gridAfter", 0),
        cells: Vec::new(),
    };
    let mut col = r.before;
    for tc in cells {
        let c = cell_of(tc, col);
        r.cells.push(c);
        col += c.span;
    }
    r
}

/// readGrid lays table t on its grid.
pub(crate) fn read_grid(t: Node) -> TableGrid {
    let grid = model::child_w(t, "tblGrid");
    TableGrid {
        tbl: t,
        grid,
        cols: grid.map(|g| children_w(g, "gridCol")).unwrap_or_default(),
        rows: table_rows(t).into_iter().map(lay_row).collect(),
    }
}

impl TableGrid {
    /// rowIndex returns the position of tr among the table's rows, or -1.
    pub(crate) fn row_index(&self, tr: Node) -> i64 {
        self.rows
            .iter()
            .position(|r| r.tr == tr)
            .map_or(-1, |i| i as i64)
    }

    /// verticalRun returns the cells of the vertical merge that starts at the
    /// restart cell ci of row ri: the restart and each continuation below it
    /// at the same grid column. A cell that is not a restart is its own run.
    /// ok is false when a continuation spans other columns than the restart.
    pub(crate) fn vertical_run(&self, ri: i64, ci: i64) -> Option<(Vec<Node>, i64)> {
        let top = self.rows[ri as usize].cells[ci as usize];
        let mut cells = vec![top.tc];
        if top.merge != Vmerge::Restart {
            return Some((cells, 1));
        }
        for row in &self.rows[ri as usize + 1..] {
            let i = row.starting(top.col);
            if i < 0 || row.cells[i as usize].merge != Vmerge::Continue {
                break;
            }
            let c = row.cells[i as usize];
            if c.span != top.span {
                return None;
            }
            cells.push(c.tc);
        }
        let rows = cells.len() as i64;
        Some((cells, rows))
    }

    /// regular reports whether the table is a plain rectangle: at least one
    /// cell per row, the same number in every row, no merged cell, no skipped
    /// grid columns (docxdriver's table_structure.rs regular). The row, column
    /// and merge edits take only such a table.
    pub(crate) fn regular(&self) -> Option<i64> {
        let width = self.rows.first()?.cells.len();
        if width == 0 {
            return None;
        }
        for r in &self.rows {
            if r.cells.len() != width || r.before != 0 || r.after != 0 {
                return None;
            }
            if model::child_w(r.tr, "trPr").is_some_and(|trpr| {
                model::child_w(trpr, "gridBefore").is_some()
                    || model::child_w(trpr, "gridAfter").is_some()
            }) {
                return None;
            }
            if r.cells.iter().any(|c| {
                c.span != 1 || c.merge != Vmerge::None || c.hmerge || has_span_element(c.tc)
            }) {
                return None;
            }
        }
        Some(width as i64)
    }
}

/// hasSpanElement reports whether a cell's w:gridSpan says anything but 1
/// (an unreadable value counts: the cell's extent is unknown).
pub(crate) fn has_span_element(tc: Node) -> bool {
    model::child_w(tc, "tcPr")
        .and_then(|tcpr| model::child_w(tcpr, "gridSpan"))
        .is_some_and(|gs| model::attr_or(gs, "val") != "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// grid lays the table with these rows on its grid.
    fn grid(rows: &str) -> TableGrid {
        let xml = format!(r#"<w:tbl xmlns:w="{}">{rows}</w:tbl>"#, model::NSW);
        read_grid(ooxml_tree::parse(xml.as_bytes()).unwrap().root().unwrap())
    }

    #[test]
    fn regular_tables() {
        assert_eq!(
            grid("<w:tr><w:tc/><w:tc/></w:tr><w:tr><w:tc/><w:tc/></w:tr>").regular(),
            Some(2)
        );
        for rows in [
            "",
            "<w:tr/>",
            "<w:tr><w:tc/></w:tr><w:tr><w:tc/><w:tc/></w:tr>",
            r#"<w:tr><w:trPr><w:gridBefore w:val="0"/></w:trPr><w:tc/></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:gridSpan w:val="x"/></w:tcPr></w:tc></w:tr>"#,
            "<w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr></w:tc></w:tr>",
        ] {
            assert_eq!(grid(rows).regular(), None, "{rows}");
        }
    }

    #[test]
    fn vertical_runs() {
        let restart = r#"<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr></w:tc>"#;
        let on = "<w:tc><w:tcPr><w:vMerge/></w:tcPr></w:tc>";
        let wide = r#"<w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vMerge/></w:tcPr></w:tc>"#;
        let g = grid(&format!(
            "<w:tr><w:tc/>{restart}</w:tr><w:tr><w:tc/>{on}</w:tr><w:tr><w:tc/><w:tc/></w:tr>"
        ));
        assert_eq!(g.vertical_run(0, 1).unwrap().1, 2);
        assert_eq!(g.vertical_run(0, 0).unwrap().1, 1);
        assert_eq!(
            grid(&format!("<w:tr>{restart}</w:tr><w:tr>{wide}</w:tr>")).vertical_run(0, 0),
            None
        );
    }
}
