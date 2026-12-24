use crate::*;
use std::rc::Rc;
use xlsx_sheet::FormulaType;

/// CellMerge is cell.merge.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CellMerge {
    #[tag(json = "at", doc = "The range to merge: Budget!A1:C1.")]
    pub at: RangeAddress,
}

impl Spec for CellMerge {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        CellMerge::run(self, env)
    }
}

/// opCellMerge is cell.merge's entry in the operation table.
pub(crate) fn op_cell_merge() -> OpDef {
    let op = new_op::<CellMerge>(
        "cell.merge",
        "Merges a range into one cell. Excel shows the top-left cell's content; the other cells' content is kept in the file but hidden. A range the sheet already merges writes nothing.",
    );
    OpDef {
        rules: merge_rules(),
        refuses: vec![
            no("a range that overlaps another merged range").detail("the merged range"),
            no("a range that overlaps an array formula or a dynamic-array spill")
                .detail("its range"),
            no("a range that overlaps a table").detail("the table's name"),
        ],
        ..op
    }
}

impl CellMerge {
    /// Run (chunk G9) adds a mergeCell to mergeCells (created where the
    /// schema puts it; count updated). A range the sheet already merges is a
    /// no-op (read's own value). A range that overlaps an existing
    /// merge, or crosses a table, an array formula or a spill, is
    /// operation_failed (path at). Changed: the range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = |e| from_edit(e, "at");
        let s = env.sheet(&self.at.sheet, "at")?;
        let a = &self.at;
        let xml = s.element("mergeCells").map_err(at)?;
        if xml
            .as_ref()
            .is_some_and(|xml| has_merge(xml, a.r1, a.c1, a.r2, a.c2))
        {
            // read's own merge: identity is a no-op.
            return Ok(());
        }
        let intersects = |(r1, c1, r2, c2)| a.r1 <= r2 && r1 <= a.r2 && a.c1 <= c2 && c1 <= a.c2;
        let refused = |msg, detail| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        for anchor in s.anchors().iter() {
            let (r1, c1, r2, c2) = anchor.ref_.bounds();
            if anchor.type_ == FormulaType::Array && intersects((r1, c1, r2, c2)) {
                return refused(
                    "the range overlaps an array formula or spill",
                    xlsx_model::area(&s.name(), r1, c1, r2, c2),
                );
            }
        }
        for table in env.ws.tables(&s.name()).map_err(at)?.iter() {
            if intersects(table.ref_.bounds()) {
                return refused("the range overlaps a table", table.name.clone());
            }
        }
        let area = format!(
            "{}:{}",
            xlsx_model::cell_key(a.r1, a.c1),
            xlsx_model::cell_key(a.r2, a.c2)
        );
        let xml = add_merge(&xml.unwrap_or_default(), &s.prefix(), &area).map_err(at)?;
        s.set_element("mergeCells", &xml).map_err(at)?;
        env.changed_facts(
            &s.name(),
            [a.r1, a.c1, a.r2, a.c2],
            xlsx_model::Shows::MERGES,
        );
        Ok(())
    }
}

/// hasMerge reports whether mergeCells (the sheet's element) holds a
/// merge of exactly r1:c1..r2:c2. A mergeCells that cannot be read holds
/// none here; AddMerge reports it.
pub(crate) fn has_merge(merge_cells: &str, r1: i64, c1: i64, r2: i64, c2: i64) -> bool {
    xlsx_sheet::merges(merge_cells).is_ok_and(|list| {
        list.cells
            .iter()
            .any(|c| c.area.bounds() == (r1, c1, r2, c2))
    })
}
