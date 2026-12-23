use crate::*;
use std::rc::Rc;

/// RangeSet is range.set.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct RangeSet {
    #[tag(
        json = "at",
        doc = "The range (Budget!A1:C3) or its top-left cell (Budget!A1)."
    )]
    pub at: RangeAddress,
    #[tag(
        json = "values",
        doc = "Rows of values, top row first, all the same length, one row and one value or more; null leaves a cell empty, \"\" writes an empty string."
    )]
    pub values: Grid,
}

impl Spec for RangeSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        RangeSet::run(self, env)
    }
}

/// opRangeSet is range.set's entry in the operation table.
pub(crate) fn op_range_set() -> OpDef {
    let op = new_op::<RangeSet>(
        "range.set",
        "Sets a rectangle of cells to rows of values, top row first. at is the range, which values must fill exactly, or its top-left cell, from which values extend. null leaves a cell empty, and \"\" writes an empty string.",
    );
    OpDef {
        rules: range_set_rules(),
        refuses: vec![
            no("a range that cuts an array formula, a dynamic-array spill or a data table")
                .detail("an array formula at Budget!B2:B5"),
            IN_ARRAY,
            IN_HEADER,
            SHARED_FORMULA,
            NO_STYLES,
        ],
        ..op
    }
}

impl RangeSet {
    /// Run writes every value as cell.set does (chunk G2), cell by cell in
    /// row-major order through one overlay; a null value empties the cell's
    /// content as range.clear does. Refusals are cell.set's, for the first
    /// cell that has one (path at). A cell whose value is what read shows
    /// is left alone (Env.unchanged), and values that are all what read
    /// shows are a no-op before any refusal (an array formula's anchor sent
    /// back as itself does not cut it). Changed: the range, when a cell was
    /// written.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let s = env.sheet(&self.at.sheet, "at")?;
        let (r1, c1) = (self.at.r1, self.at.c1);
        let grid = &self.values.0;
        let Some(width) = grid.first().map(Vec::len).filter(|w| *w > 0) else {
            return Err(refuse(
                cli::CODE_INVALID_OPERATION,
                "values",
                "values must contain a nonempty rectangle",
            )
            .into());
        };
        let (r2, c2) = (r1 + grid.len() as i64 - 1, c1 + width as i64 - 1);
        if env.all_unchanged(&s, r1, c1, &self.values)? {
            return Ok(());
        }
        for a in s.anchors().iter() {
            let (ar1, ac1, ar2, ac2) = a.ref_.bounds();
            let meets = r1 <= ar2 && r2 >= ar1 && c1 <= ac2 && c2 >= ac1;
            if meets && !(r1 <= ar1 && c1 <= ac1 && r2 >= ar2 && c2 >= ac2) {
                let r = refuse(
                    cli::CODE_OPERATION_FAILED,
                    "at",
                    "the range cuts an array formula or data table",
                );
                let detail = format!(
                    "an array formula at {}",
                    xlsx_model::area(&s.name(), ar1, ac1, ar2, ac2)
                );
                return Err(Rejection { detail, ..r }.into());
            }
        }
        let mut wrote = false;
        for (row, values) in (r1..).zip(grid) {
            for (col, v) in (c1..).zip(values) {
                wrote |= env.write_value(&s, row, col, v, "at")?;
            }
        }
        if wrote {
            env.changed_range(&s.name(), r1, c1, r2, c2);
        }
        Ok(())
    }
}

impl Env {
    /// allUnchanged reports whether every value of grid, placed from (r1, c1)
    /// of s, is what read shows for its cell (Env.unchanged). It stops at the
    /// first cell that differs, so a write that changes its first cell pays
    /// for one check.
    pub(crate) fn all_unchanged(
        &self,
        s: &xlsx_edit::Sheet,
        r1: i64,
        c1: i64,
        grid: &Grid,
    ) -> std::result::Result<bool, gostd::Error> {
        for (row, values) in (r1..).zip(&grid.0) {
            for (col, v) in (c1..).zip(values) {
                let c = s.cell(row, col).map_err(|e| from_edit(e, "at"))?;
                if !self.unchanged(s, &c, v) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}
