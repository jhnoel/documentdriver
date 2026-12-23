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
    #[tag(json = "count", default_ = "1", doc = "1 to 100.")]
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
        doc = "A name for what is new; later operations write $name/row:1 for the row and $name/row:1/cell:1 for a cell or its paragraph."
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
        new: Some(Rc::new(|| {
            Box::new(InsertRows {
                count: Whole(1),
                ..Default::default()
            })
        })),
        rules: insert_rows_rules(),
        ..Default::default()
    }
}

impl InsertRows {
    /// like is the number of cells of a row like row of g, refused where the
    /// format has no such row at the place: row leaves out cells or is not as
    /// wide as the grid, or cells merged down cross the place.
    fn like(&self, g: &TableGrid, row: ooxml_tree::Node) -> gostd::Result<i64> {
        let refuse = |why: String| Err(reject("operation_failed", "at", why));
        let i = g.row_index(row) as usize;
        let Some(like) = g.rows.get(i) else {
            return refuse(format!("{} is no row of its table", self.at));
        };
        if like.cells.is_empty() || like.before != 0 || like.after != 0 {
            return refuse(format!(
                "{} leaves out cells at its start or end, so it is no pattern for a new row: name a row that has them all",
                self.at
            ));
        }
        let wide: i64 = like.cells.iter().map(|c| c.span).sum();
        if !g.cols.is_empty() {
            grid_fits(&self.at, g, wide)?;
        }
        let below = i + usize::from(self.position.0 == "after");
        let crossing = |r: &GridRow| r.cells.iter().any(|c| c.merge == Vmerge::Continue);
        if below > 0 && g.rows.get(below).is_some_and(crossing) {
            return refuse(format!(
                "cells merged down cross the place {} {}: insert above or below the merged rows, or split the merged cell first (cell.split)",
                self.position.0, self.at
            ));
        }
        Ok(like.cells.len() as i64)
    }

    /// Run inserts count rows before or after a row (table_structure.rs
    /// edit, insert_rows): each new row has the row's properties and an
    /// empty cell like each of its cells, as many columns wide. Tracked, each is a
    /// tracked row insertion (w:trPr/w:ins), and so is the content that cells
    /// gives the one new row. With `as`, "$as/row:N" and "$as/row:N/cell:M"
    /// name the new rows and cells.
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
        let g = read_grid(table);
        let width = self.like(&g, row)?;
        let count = self.count.int();
        if (g.rows.len() as i64).wrapping_add(count) > STRUCTURAL_LIMIT {
            return Err(reject(
                "operation_failed",
                "count",
                format!("the table would have more than {STRUCTURAL_LIMIT} rows"),
            ));
        }
        let contents = line_html(self.cells.as_deref(), "row", width)?;
        let (h, main) = env.table_region(table, &self.at)?;
        let core = env.work().core();
        let mut bound = std::collections::BTreeMap::new();
        let mut paras = Vec::new();
        let mut cursor = row;
        for i in 1..=count {
            let (r, cells) = blank_row(env, row)?;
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
        env.cell_ids(&h, &main, &paras)?;
        let groups = env.fill_line(&h, &paras, &contents)?;
        if env.mode.0 == MODE_TRACK {
            for g in &groups {
                env.reviser().insert(&h, g)?;
            }
        }
        env.refresh_tables()?;
        env.bind_inserted(self.alias.as_ref(), &bound)
    }
}
