use crate::*;
use std::rc::Rc;

/// InsertRows is row.insert (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertRows {
    #[tag(
        json = "at",
        doc = "The row, table:1/row:2 (counting from 1), or $name/row:2."
    )]
    pub at: String,
    #[tag(json = "position", doc = "Before or after at.")]
    pub position: InsertPosition,
    #[tag(json = "count", doc = "1 to 100.")]
    pub count: Whole,
    #[tag(
        json = "cells",
        default_ = "null",
        chars = "xml",
        doc = "The new row's content, inline HTML for each cell from the left; with count 1."
    )]
    pub cells: Option<Vec<String>>,
    #[tag(
        json = "as",
        default_ = "null",
        doc = "A name for what is new; later operations write $name/row:1 for the row and $name_r1c1, $name_r1c2, ... for its cells' paragraphs."
    )]
    pub alias: Option<String>,
}

impl Spec for InsertRows {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opRowInsert is row.insert's entry in the operation table.
pub(crate) fn op_row_insert() -> OpDef {
    OpDef {
        name: "row.insert".into(),
        new: Some(Rc::new(|| Box::new(InsertRows::default()))),
        rules: insert_rows_rules(),
        ..Default::default()
    }
}

impl InsertRows {
    /// Run inserts count rows before or after a row of a plain grid
    /// (table_structure.rs edit, insert_rows): each new row has the row's
    /// properties and an empty cell like each of its cells. Tracked, each is a
    /// tracked row insertion (w:trPr/w:ins), and so is the content that cells
    /// gives the one new row. With `as`, "$as/row:N" and "$as/row:N/cell:M"
    /// name the new rows and cells, and "$as_rNcM" the cell's paragraph.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let t = env.resolve_table(&self.at)?;
        let row = match t.row {
            Some(row) if t.cell.is_none() => row,
            _ => {
                return Err(reject(
                    "not_found",
                    "at",
                    format!("{} does not name a row", self.at),
                ));
            }
        };
        let table = t.table.expect("a resolved address names a table");
        env.guard_table(table, &self.at)?;
        let (g, width) = regular_table(table, &self.at)?;
        let count = self.count.int();
        if !g.cols.is_empty() {
            grid_fits(&self.at, &g, width)?;
        }
        if (g.rows.len() as i64).wrapping_add(count) > STRUCTURAL_LIMIT {
            return Err(reject(
                "operation_failed",
                "count",
                format!("the table would have more than {STRUCTURAL_LIMIT} rows"),
            ));
        }
        let cells = self.cells.as_deref().unwrap_or_default();
        if cells.len() as i64 > width {
            return Err(reject(
                "operation_failed",
                "cells",
                format!(
                    "cells has {} entries but the row has {width} cells: remove cells[{width}..]",
                    cells.len()
                ),
            ));
        }
        let mut contents = Vec::with_capacity(cells.len());
        for (i, s) in cells.iter().enumerate() {
            contents.push(cell_html(s, &format!("cells[{i}]"))?);
        }
        if let Some(alias) = &self.alias {
            env.cell_aliases_free("row", alias, count, width)?;
        }
        let (h, main) = env.table_region(table, &self.at)?;
        let core = env.work().core();
        let mut bound = std::collections::BTreeMap::new();
        let mut paras = Vec::new();
        let mut cursor = row;
        for i in 1..=count {
            let (r, cells) = blank_row(env, row, width)?;
            let pos = if self.position.0 == "after" {
                ooxml_edit::just_after(cursor)
            } else {
                ooxml_edit::before(row)
            };
            core.insert(&main, pos, r, &[])?;
            cursor = r;
            if env.mode.0 == MODE_TRACK {
                env.reviser().mark_row(&h, r, "ins")?;
            }
            bound.insert(format!("row:{i}"), r);
            for (ci, c) in cells.into_iter().enumerate() {
                bound.insert(format!("row:{i}/cell:{}", ci + 1), c);
                paras.extend(docx_model::child_w(c, "p"));
            }
        }
        let ids = match self.alias {
            Some(_) => env.cell_ids(&h, &main, &paras)?,
            None => Vec::new(),
        };
        let opt = env.cell_options();
        for (i, (c, &p)) in contents.iter().zip(&paras).enumerate() {
            let groups = fill_cell(&h, p, c, &opt, &format!("cells[{i}]"))?;
            if env.mode.0 == MODE_TRACK {
                for g in &groups {
                    env.reviser().insert(&h, g)?;
                }
            }
        }
        env.refresh_tables()?;
        env.bind_inserted(self.alias.as_ref(), &bound)?;
        match &self.alias {
            Some(alias) => env.name_cells(alias, &ids, width),
            None => Ok(()),
        }
    }
}
