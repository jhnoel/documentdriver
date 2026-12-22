use crate::*;
use std::rc::Rc;

/// SplitCell is cell.split (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SplitCell {
    #[tag(
        json = "at",
        doc = "The cell, table:1/row:2/cell:1 as read shows it, or $name/row:2/cell:1."
    )]
    pub at: String,
}

impl Spec for SplitCell {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCellSplit is cell.split's entry in the operation table.
pub(crate) fn op_cell_split() -> OpDef {
    OpDef {
        name: "cell.split".into(),
        new: Some(Rc::new(|| Box::new(SplitCell::default()))),
        rules: split_cell_rules(),
        track: Track::DirectOnly,
        direct: Direct::OnlyDirect,
        track_guards: REFUSED_IN_TRACK.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl SplitCell {
    /// Run splits a merged logical cell back into grid cells
    /// (table_structure.rs edit, split_cell): the cell and, for a vertical
    /// merge, each continuation below it lose their merge properties, and each
    /// gets an empty cell like it for every further grid column it spanned.
    /// Content stays in the cells that held it. A vertical continuation is
    /// refused (split its first cell), and so is a cell that is not merged.
    /// Direct only.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.refuse_tracked("cell.split")?;
        let (t, cells) = env.logical_cell(&self.at)?;
        let table = t.table.expect("a resolved address names a table");
        env.guard_table(table, &self.at)?;
        let g = read_grid(table);
        let row = &g.rows[g.row_index(t.row.expect("a logical cell has a row")) as usize];
        let span = row.cells[row.index(t.cell.expect("a logical cell has a cell")) as usize].span;
        if span == 1 && cells.len() == 1 {
            return Err(reject(
                "operation_failed",
                "at",
                format!("{} is not merged", self.at),
            ));
        }
        let (h, main) = env.table_region(table, &self.at)?;
        let core = env.work().core();
        for c in cells {
            set_merge(&h, c, 1, None)?;
            let mut cursor = c;
            for _ in 1..span {
                let n = blank_cell(env, c)?;
                core.insert(&main, ooxml_edit::just_after(cursor), n, &[])?;
                cursor = n;
            }
        }
        env.refresh_tables()
    }
}
