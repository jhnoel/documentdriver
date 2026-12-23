use crate::*;
use std::rc::Rc;

/// RangeDeleteAutoFilter is range.delete_auto_filter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeDeleteAutoFilter {
    #[tag(
        json = "at",
        doc = "The sheet whose filter goes, sheet:Budget, or a range that holds the filter's: Budget!A1:D20."
    )]
    pub at: TextScope,
}

/// opRangeDeleteAutoFilter is range.delete_auto_filter's entry in the
/// operation table.
pub(crate) fn op_range_delete_auto_filter() -> OpDef {
    OpDef {
        rules: delete_auto_filter_rules(),
        refuses: vec![
        no("a range that cuts the filter (holds some of its cells but not all)").detail("auto_filter Budget!A1:C10"),
        no("a filter that has criteria (they hide rows the tool cannot tell from rows hidden by hand)").detail("auto_filter Budget!A1:C10"),
        no("a filter that cannot be read").unreadable(),
    ],
        ..new_op::<RangeDeleteAutoFilter>(
            "range.delete_auto_filter",
            "Turns off a sheet's filter. Cell values, formats and hidden rows are not changed; a sheet or range without a filter is left as it is, and so is the hidden name _xlnm._FilterDatabase.",
        )
    }
}

impl Spec for RangeDeleteAutoFilter {
    /// Run removes the sheet's autoFilter when its range lies inside at (a
    /// sheet address holds any, its range parsing or not); a filter that
    /// meets at but is not inside it is operation_failed at at (detail the
    /// filter's range), and one outside at, or none, is a no-op. A filter
    /// with criteria is operation_failed (filterCriteriaRefusal). The
    /// _xlnm._FilterDatabase name is kept, as Excel keeps it. Changed: the
    /// filter's range (the sheet's when it does not parse).
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at.range_address;
        let s = env.sheet(&a.sheet, "at")?;
        let Some((_, cur)) = sheet_auto_filter(&s)? else {
            return Ok(());
        };
        let at = xlsx_sheet::SheetBox {
            r1: a.r1,
            c1: a.c1,
            r2: a.r2,
            c2: a.c2,
        };
        if !self.at.whole {
            if !cur.ref_ok || !cur.box_.meets(at) {
                return Ok(());
            }
            if !cur.box_.inside(at) {
                let msg = "the range cuts the sheet's filter: give a range that holds all of it, or the sheet";
                return Err(Rejection {
                    detail: filter_at(&s.name(), &cur),
                    ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
                }
                .into());
            }
        }
        if cur.criteria() {
            return Err(filter_criteria_refusal(&s.name(), &cur, "removed").into());
        }
        s.set_element("autoFilter", "")?;
        if cur.ref_ok {
            let b = cur.box_;
            env.changed_facts(
                &a.sheet,
                [b.r1, b.c1, b.r2, b.c2],
                xlsx_model::Shows::AUTO_FILTER,
            );
        } else {
            env.changed_sheet(&s.name(), 0);
        }
        Ok(())
    }
}
