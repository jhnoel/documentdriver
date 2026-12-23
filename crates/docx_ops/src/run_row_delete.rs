use crate::*;
use std::rc::Rc;

/// DeleteRows is row.delete (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DeleteRows {
    #[tag(
        json = "at",
        doc = "The row, table:1/row:2 (counting from 1), or $name/row:2."
    )]
    pub at: String,
    #[tag(json = "count", default_ = "1", doc = "1 to 100, at included.")]
    pub count: Whole,
}

impl Spec for DeleteRows {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opRowDelete is row.delete's entry in the operation table.
pub(crate) fn op_row_delete() -> OpDef {
    OpDef {
        name: "row.delete".into(),
        new: Some(Rc::new(|| {
            Box::new(DeleteRows {
                count: Whole(1),
                ..Default::default()
            })
        })),
        rules: delete_rows_rules(),
        ..Default::default()
    }
}

impl DeleteRows {
    /// Run deletes count rows of a plain grid from the row at
    /// (table_structure.rs edit, delete_rows); a table keeps at least one
    /// row. Tracked, each is a tracked row deletion with its content deleted,
    /// and a row the author inserted goes outright; direct, the rows are
    /// removed.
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
        let (g, _) = regular_table(table, &self.at)?;
        let first = g.row_index(row);
        if first < 0 {
            return Err(reject(
                "not_found",
                "at",
                format!("{} is not a row of its table", self.at),
            ));
        }
        let len = g.rows.len() as i64;
        let end = first + self.count.int();
        if end > len {
            return Err(reject(
                "operation_failed",
                "count",
                format!(
                    "{}: {} rows from it run past the table's {len}",
                    self.at, self.count.0
                ),
            ));
        }
        if first == 0 && end == len {
            return Err(reject(
                "operation_failed",
                "count",
                "cannot delete every row of the table: delete the table instead",
            ));
        }
        let (h, _) = env.table_region(table, &self.at)?;
        for r in &g.rows[first as usize..end as usize] {
            if env.mode.0 == MODE_DIRECT {
                h.remove_node(r.tr)?;
            } else {
                env.delete_row_tracked(&h, r.tr)?;
            }
        }
        env.refresh_tables()
    }
}
