use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// MergeCells is cell.merge (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct MergeCells {
    #[tag(
        json = "at",
        doc = "The block's top left cell, table:1/row:2/cell:1 as read shows it, or $name/row:2/cell:1."
    )]
    pub at: String,
    #[tag(json = "row_span", doc = "The rows of the block, at included.")]
    pub row_span: Whole,
    #[tag(json = "column_span", doc = "The columns of the block, at included.")]
    pub column_span: Whole,
}

impl Spec for MergeCells {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCellMerge is cell.merge's entry in the operation table.
pub(crate) fn op_cell_merge() -> OpDef {
    OpDef {
        name: "cell.merge".into(),
        new: Some(Rc::new(|| Box::new(MergeCells::default()))),
        rules: merge_cells_rules(),
        track: Track::DirectOnly,
        direct: Direct::OnlyDirect,
        track_guards: REFUSED_IN_TRACK.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl MergeCells {
    /// Run merges a row_span x column_span block of a plain grid, whose top
    /// left cell is at, into one logical cell (table_structure.rs edit,
    /// merge_cells): the other cells' content moves into the top left cell in
    /// row-major order, each row of the block keeps its first cell, spanning
    /// the block's columns (w:gridSpan), and a block of several rows is a
    /// vertical merge (w:vMerge restart, then continue). Spans count grid
    /// columns and rows; in a plain grid a cell's position is its grid
    /// column. Direct only.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.refuse_tracked("cell.merge")?;
        let t = env.resolve_table(&self.at)?;
        let Some(primary) = t.cell else {
            return Err(reject(
                "not_found",
                "at",
                format!("{} does not name a cell", self.at),
            ));
        };
        let table = t.table.expect("a resolved address names a table");
        env.guard_table(table, &self.at)?;
        let (g, width) = regular_table(table, &self.at)?;
        let r0 = t.row.map_or(-1, |row| g.row_index(row));
        let c0 = if r0 >= 0 {
            g.rows[r0 as usize].index(primary)
        } else {
            -1
        };
        if c0 < 0 {
            return Err(reject(
                "not_found",
                "at",
                format!("{} is not a cell of its table", self.at),
            ));
        }
        let (r1, c1) = (
            r0.wrapping_add(self.row_span.int()),
            c0.wrapping_add(self.column_span.int()),
        );
        if r1 > g.rows.len() as i64 {
            return Err(reject(
                "operation_failed",
                "row_span",
                format!(
                    "{}: a block of {} rows runs past the table's {}",
                    self.at,
                    self.row_span.0,
                    g.rows.len()
                ),
            ));
        }
        if c1 > width {
            return Err(reject(
                "operation_failed",
                "column_span",
                format!(
                    "{}: a block of {} columns runs past the table's {width}",
                    self.at, self.column_span.0
                ),
            ));
        }
        let (h, _) = env.table_region(table, &self.at)?;
        let block = &g.rows[r0 as usize..r1 as usize];
        let (first, end) = (c0 as usize, c1 as usize);
        // Content moves in row-major order; nested tables move whole.
        for r in block {
            for c in &r.cells[first..end] {
                if c.tc == primary {
                    continue;
                }
                for n in c.tc.elements() {
                    if docx_model::is_w(n, "tcPr") {
                        continue;
                    }
                    h.append(primary, n)?;
                }
            }
        }
        // A cell ends with a paragraph, merge continuations included.
        if !docx_model::is_w(last_element(primary), "p") {
            append_paragraph(env, &h, primary)?;
        }
        let tall = block.len() > 1;
        for (i, r) in block.iter().enumerate() {
            let keep = r.cells[first].tc;
            for c in &r.cells[first + 1..end] {
                h.remove_node(c.tc)?;
            }
            if keep != primary {
                append_paragraph(env, &h, keep)?;
            }
            let restart = i == 0;
            set_merge(&h, keep, c1 - c0, tall.then_some(&restart))?;
        }
        env.refresh_tables()
    }
}

/// lastElement returns n's last element child, or nil.
pub(crate) fn last_element(n: Node) -> Option<Node> {
    n.elements().last().copied()
}
