use crate::*;
use std::rc::Rc;

/// RangeClear is range.clear.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeClear {
    #[tag(
        json = "at",
        doc = "The range: Budget!A1:D10, whole rows Budget!5:7 or columns Budget!C:E."
    )]
    pub at: RangeAddress,
}

impl Spec for RangeClear {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        RangeClear::run(self, env)
    }
}

/// opRangeClear is range.clear's entry in the operation table.
pub(crate) fn op_range_clear() -> OpDef {
    OpDef {
        refuses: vec![
            no("a range that cuts an array formula, a dynamic-array spill or a data table")
                .detail("an array formula at Budget!B2:B5"),
            no("a range with cells of a table's header row").detail("the header of table Sales"),
            SHARED_FORMULA,
        ],
        ..new_op::<RangeClear>(
            "range.clear",
            "Empties the content of every cell in a range (values and formulas), keeping each cell's format.",
        )
    }
}

impl RangeClear {
    /// Run clears each existing cell of the range (Sheet.Each, then
    /// Sheet.ClearCell) (chunk G3). Refusals: a range that holds part of a
    /// multi-cell array or spill without all of it is operation_failed (path
    /// at); a range in a table's header row is allowed (the header text is
    /// the table's column name: refused, decision 13, path at). Changed: the
    /// range, clipped to the sheet's used range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = |e| from_edit(e, "at");
        let refused = |msg, detail| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        for anchor in s.anchors().iter() {
            let (r1, c1, r2, c2) = anchor.ref_.bounds();
            let meets = a.r1 <= r2 && a.r2 >= r1 && a.c1 <= c2 && a.c2 >= c1;
            if meets && (a.r1 > r1 || a.r2 < r2 || a.c1 > c1 || a.c2 < c2) {
                let detail = format!(
                    "an array formula at {}",
                    xlsx_model::area(&s.name(), r1, c1, r2, c2)
                );
                return refused("the range cuts an array formula or data table", detail);
            }
        }
        for table in env.ws.tables(&s.name()).map_err(at)?.iter() {
            let (r1, c1, _, c2) = table.ref_.bounds();
            if table.header_rows > 0
                && a.r1 < r1 + table.header_rows
                && a.r2 >= r1
                && a.c1 <= c2
                && a.c2 >= c1
            {
                return refused(
                    "the range includes a table header",
                    format!("the header of table {}", table.name),
                );
            }
        }
        // Collect coordinates before mutation: each walks the overlay as well.
        let mut cells = Vec::new();
        s.each(a.r1, a.c1, a.r2, a.c2, &mut |c| {
            cells.push((c.row, c.col));
            Ok(())
        })
        .map_err(at)?;
        for &(row, col) in &cells {
            env.unshare(&s, row, col)
                .map_err(|e| at(env.qualify(e, &s.name(), "at")))?;
            s.clear_cell(row, col).map_err(at)?;
        }
        // The base index does not include cells written by earlier operations.
        let mut used = s.index().and_then(|ix| ix.used_range());
        for (row, col) in cells {
            let (r1, c1, r2, c2) = used.unwrap_or((row, col, row, col));
            used = Some((r1.min(row), c1.min(col), r2.max(row), c2.max(col)));
        }
        if let Some((r1, c1, r2, c2)) = used {
            let (r1, c1, r2, c2) = (r1.max(a.r1), c1.max(a.c1), r2.min(a.r2), c2.min(a.c2));
            if r1 <= r2 && c1 <= c2 {
                env.changed_range(&s.name(), r1, c1, r2, c2);
            }
        }
        Ok(())
    }
}
