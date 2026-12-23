use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// InsertColumns is column.insert (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertColumns {
    #[tag(
        json = "at",
        doc = "The column, table:1/column:2 (counting from 1), or $name/column:2."
    )]
    pub at: String,
    #[tag(json = "position", doc = "Before or after at.")]
    pub position: InsertPosition,
    #[tag(json = "count", default_ = "1", doc = "1 to 100.")]
    pub count: Whole,
    #[tag(
        json = "cells",
        default_ = "null",
        chars = "xml",
        doc = "The new column's content, inline HTML for each cell from the top; with count 1."
    )]
    pub cells: Option<Vec<String>>,
    #[tag(
        json = "as",
        default_ = "null",
        doc = "A name for what is new; later operations write $name/row:1/cell:1 for its first cell and $name_r1c1, $name_r2c1, ... for its cells' paragraphs."
    )]
    pub alias: Option<String>,
}

impl Spec for InsertColumns {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opColumnInsert is column.insert's entry in the operation table.
pub(crate) fn op_column_insert() -> OpDef {
    OpDef {
        name: "column.insert".into(),
        new: Some(Rc::new(|| {
            Box::new(InsertColumns {
                count: Whole(1),
                ..Default::default()
            })
        })),
        rules: insert_columns_rules(),
        track: Track::DirectOnly,
        direct: Direct::OnlyDirect,
        track_guards: REFUSED_IN_TRACK.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl Env {
    /// refuseTracked is the refusal of an operation Word records no revision
    /// for, in track mode.
    pub(crate) fn refuse_tracked(&self, op: &str) -> std::result::Result<(), gostd::Error> {
        if self.mode.0 != MODE_TRACK {
            return Ok(());
        }
        Err(reject(
            "refused_in_mode",
            "",
            format!(
                "{op} cannot be tracked: Word tracks inserted and deleted rows, not column or cell-merge changes; use a change_mode direct plan"
            ),
        ))
    }
}

/// gridColumn resolves a column address against a plain grid of width
/// columns: the 0-based column, and the grid's w:gridCol elements, which
/// must match the rows.
pub(crate) fn grid_column(
    t: &TableTarget,
    g: &TableGrid,
    width: i64,
) -> std::result::Result<i64, gostd::Error> {
    if t.column == 0 || t.row.is_some() {
        return Err(reject(
            "not_found",
            "at",
            format!("{} does not name a column", t.at),
        ));
    }
    if t.column > width {
        return Err(reject(
            "not_found",
            "at",
            format!("{} is out of range: the table has {width} columns", t.at),
        ));
    }
    if g.grid.is_none() {
        return Err(reject(
            "operation_failed",
            "at",
            format!("{}: the table has no grid (w:tblGrid)", t.at),
        ));
    }
    grid_fits(&t.at, g, width)?;
    Ok(t.column - 1)
}

/// gridFits refuses an edit at at of a table whose rows have another width
/// than its grid: a new row or column like its neighbour would not span
/// the grid.
pub(crate) fn grid_fits(at: &str, g: &TableGrid, width: i64) -> gostd::Result<()> {
    if g.cols.len() as i64 == width {
        return Ok(());
    }
    Err(reject(
        "operation_failed",
        "at",
        format!(
            "{at}: the table grid has {} columns and its rows {width}",
            g.cols.len()
        ),
    ))
}

impl InsertColumns {
    /// Run inserts count columns before or after a grid column of a plain
    /// grid (table_structure.rs edit, insert_columns): each row gets empty
    /// cells like its cell in that column, and the grid copies of its
    /// w:gridCol. cells fills the one new column. Direct only. With `as`,
    /// "$as/row:N/cell:M" names the new cells (M counting the new cells of row
    /// N) and "$as_rNcM" the cell's paragraph.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.refuse_tracked("column.insert")?;
        let t = env.resolve_table(&self.at)?;
        let table = t.table.expect("a resolved address names a table");
        env.guard_table(table, &self.at)?;
        let (g, width) = regular_table(table, &self.at)?;
        let col = grid_column(&t, &g, width)? as usize;
        let count = self.count.int();
        if width.wrapping_add(count) > STRUCTURAL_LIMIT {
            return Err(reject(
                "operation_failed",
                "count",
                format!("the table would have more than {STRUCTURAL_LIMIT} columns"),
            ));
        }
        let rows = g.rows.len() as i64;
        let contents = line_html(self.cells.as_deref(), "column", rows)?;
        if let Some(alias) = &self.alias {
            env.cell_aliases_free("column", alias, rows, count)?;
        }
        let (h, main) = env.table_region(table, &self.at)?;
        let core = env.work().core();
        let place = |anchor: Node,
                     build: &dyn Fn() -> std::result::Result<Node, gostd::Error>|
         -> std::result::Result<Vec<Node>, gostd::Error> {
            let mut made = Vec::new();
            let mut cursor = anchor;
            for _ in 0..count {
                let n = build()?;
                let pos = if self.position.0 == "after" {
                    ooxml_edit::just_after(cursor)
                } else {
                    ooxml_edit::before(anchor)
                };
                core.insert(&main, pos, n, &[])?;
                cursor = n;
                made.push(n);
            }
            Ok(made)
        };
        let mut paras = Vec::new();
        let mut bound = std::collections::BTreeMap::new();
        for (ri, r) in g.rows.iter().enumerate() {
            let anchor = r.cells[col].tc;
            for (ci, c) in place(anchor, &|| blank_cell(env, anchor))?
                .into_iter()
                .enumerate()
            {
                bound.insert(format!("row:{}/cell:{}", ri + 1, ci + 1), c);
                paras.extend(docx_model::child_w(c, "p"));
            }
        }
        let ids = match self.alias {
            Some(_) => env.cell_ids(&h, &main, &paras)?,
            None => Vec::new(),
        };
        env.fill_line(&h, &paras, &contents)?;
        let gc = g.cols[col];
        place(gc, &|| core.copy(gc))?;
        env.refresh_tables()?;
        env.bind_inserted(self.alias.as_ref(), &bound)?;
        match &self.alias {
            Some(alias) => env.name_cells(alias, &ids, count),
            None => Ok(()),
        }
    }
}
