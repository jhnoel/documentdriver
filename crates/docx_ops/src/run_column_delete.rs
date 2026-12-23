use crate::*;
use std::rc::Rc;

/// DeleteColumns is column.delete (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DeleteColumns {
    #[tag(
        json = "at",
        doc = "The column, table:1/column:2 (counting from 1), or $name/column:2."
    )]
    pub at: String,
    #[tag(json = "count", default_ = "1", doc = "1 to 100, at included.")]
    pub count: Whole,
}

impl Spec for DeleteColumns {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opColumnDelete is column.delete's entry in the operation table.
pub(crate) fn op_column_delete() -> OpDef {
    OpDef {
        name: "column.delete".into(),
        new: Some(Rc::new(|| {
            Box::new(DeleteColumns {
                count: Whole(1),
                ..Default::default()
            })
        })),
        rules: delete_columns_rules(),
        track: Track::DirectOnly,
        direct: Direct::OnlyDirect,
        track_guards: REFUSED_IN_TRACK.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl DeleteColumns {
    /// Run deletes count grid columns of a plain grid from the column at
    /// (table_structure.rs edit, delete_columns): each row's cells in them and
    /// their w:gridCol; a table keeps at least one column. Direct only.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.refuse_tracked("column.delete")?;
        let t = env.resolve_table(&self.at)?;
        let table = t.table.expect("a resolved address names a table");
        env.guard_table(table, &self.at)?;
        let (g, width) = regular_table(table, &self.at)?;
        let col = grid_column(&t, &g, width)?;
        let end = col + self.count.int();
        if end > width {
            return Err(reject(
                "operation_failed",
                "count",
                format!(
                    "{}: {} columns from it run past the table's {width}",
                    self.at, self.count.0
                ),
            ));
        }
        if col == 0 && end == width {
            return Err(reject(
                "operation_failed",
                "count",
                "cannot delete every column of the table: delete the table instead",
            ));
        }
        let (h, _) = env.table_region(table, &self.at)?;
        let span = col as usize..end as usize;
        for r in &g.rows {
            for c in &r.cells[span.clone()] {
                h.remove_node(c.tc)?;
            }
        }
        for &gc in &g.cols[span] {
            h.remove_node(gc)?;
        }
        env.refresh_tables()
    }
}
