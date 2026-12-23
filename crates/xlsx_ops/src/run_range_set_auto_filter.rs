use crate::*;
use std::rc::Rc;
use xlsx_sheet::SheetBox;

/// RangeSetAutoFilter is range.set_auto_filter. Its fields are those of
/// read's auto_filter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeSetAutoFilter {
    #[tag(
        json = "at",
        doc = "The filter's range, its header row first: Budget!A1:D20 (as read shows it in auto_filter)."
    )]
    pub at: RangeAddress,
    #[tag(
        json = "columns",
        plan = "optional",
        doc = "The filter's criteria as read shows them: [{\"column\":\"B\",\"values\":[\"East\"]}]. Criteria are read-only: given, they must be what read shows for the sheet's filter at the same range; left out, the stored criteria are kept."
    )]
    pub columns: Option<Vec<FilterColumn>>,
}

/// FilterColumn is one filtered column of an auto_filter, as read shows
/// it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct FilterColumn {
    #[tag(json = "column", doc = "The column's letter on the sheet: B.")]
    pub column: String,
    #[tag(
        json = "values",
        plan = "optional",
        doc = "The values shown, as stored."
    )]
    pub values: Option<Vec<String>>,
    #[tag(json = "blank", doc = "Blank cells are shown too.")]
    pub blank: Option<bool>,
    #[tag(
        json = "custom",
        plan = "optional",
        doc = "One or two conditions: [{\"operator\":\"greater_than\",\"value\":\"100\"}]."
    )]
    pub custom: Option<Vec<CustomFilter>>,
    #[tag(json = "and", doc = "Both conditions must hold (else either).")]
    pub and: Option<bool>,
}

/// CustomFilter is one custom condition of a filtered column.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CustomFilter {
    #[tag(
        json = "operator",
        doc = "equal, less_than, less_than_or_equal, not_equal, greater_than_or_equal or greater_than.",
        enum_ = "equal,less_than,less_than_or_equal,not_equal,greater_than_or_equal,greater_than"
    )]
    pub operator: FilterOperator,
    #[tag(
        json = "value",
        doc = "The value compared, as stored (* and ? are wildcards)."
    )]
    pub value: String,
}

/// opRangeSetAutoFilter is range.set_auto_filter's entry in the
/// operation table.
pub(crate) fn op_range_set_auto_filter() -> OpDef {
    OpDef {
        rules: set_auto_filter_rules(),
        refuses: vec![
        no("columns that are not what read shows for the filter at the same range, or given for a new or moved filter").at("columns"),
        no("moving a filter that has criteria (they hide rows the tool cannot tell from rows hidden by hand)").detail("auto_filter Budget!A1:C10"),
        no("a range that overlaps a table (a table has a filter of its own)").detail("the table"),
        no("a filter that cannot be read").unreadable(),
    ],
        ..new_op::<RangeSetAutoFilter>(
            "range.set_auto_filter",
            "Turns on a sheet's filter (the header-row buttons) over a range, or moves it there; a sheet has one. Criteria are not written: a new or moved filter shows every row, and a moved one loses its button settings and sort state. The hidden name _xlnm._FilterDatabase of the sheet is written with it.",
        )
    }
}

impl Spec for RangeSetAutoFilter {
    /// Run sets the sheet's autoFilter to at. A filter already at at is a
    /// no-op when columns is left out or shows as the stored criteria
    /// (sheet.ShowAutoFilter), and operation_failed at columns otherwise:
    /// nothing is written, the defined name included. Otherwise columns
    /// must be empty (operation_failed at columns), the current filter must
    /// have no criteria (AutoFilter.Criteria: operation_failed at at,
    /// detail the filter) and at must not meet a table (operation_failed,
    /// detail the table); the autoFilter is written at at (MovedAutoFilter:
    /// a moved one keeps its own attributes and drops its button settings
    /// and sort state), and the sheet's _xlnm._FilterDatabase name is set to
    /// it (edit.SetFilterDatabase). A filter that cannot be read is
    /// unreadable_target at at. Changed: at, and the name when it changed.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let at = SheetBox {
            r1: a.r1,
            c1: a.c1,
            r2: a.r2,
            c2: a.c2,
        };
        let found = sheet_auto_filter(&s)?;
        let present = found.is_some();
        let (xml, cur) = found.unwrap_or_default();
        if present && cur.ref_ok && cur.box_ == at {
            let Some(columns) = &self.columns else {
                return Ok(());
            };
            if same_filter_columns(
                &xlsx_sheet::show_auto_filter(&cur).0,
                &plan_filter_columns(columns),
            ) {
                return Ok(());
            }
            let msg = format!(
                "filter criteria are read-only: columns must be what read shows for the filter at {}, or left out",
                xlsx_model::area(&s.name(), at.r1, at.c1, at.r2, at.c2)
            );
            return Err(refuse(cli::CODE_OPERATION_FAILED, "columns", msg).into());
        }
        if self.columns.as_ref().is_some_and(|c| !c.is_empty()) {
            let msg = "filter criteria are read-only: a new or moved filter is written without them; leave columns out";
            return Err(refuse(cli::CODE_OPERATION_FAILED, "columns", msg).into());
        }
        if present && cur.criteria() {
            return Err(filter_criteria_refusal(&s.name(), &cur, "moved").into());
        }
        for t in env
            .ws
            .tables(&s.name())
            .map_err(|err| from_edit(err, "at"))?
        {
            let (r1, c1, r2, c2) = t.ref_.bounds();
            if at.meets(SheetBox { r1, c1, r2, c2 }) {
                let msg = "the range overlaps a table, which has a filter of its own";
                return Err(Rejection {
                    detail: t.name,
                    ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
                }
                .into());
            }
        }
        let out = moved_auto_filter(&xml, present, &cur, &s.prefix(), at)
            .map_err(|err| from_edit(err, "at"))?;
        s.set_element("autoFilter", &out)?;
        let changed = env
            .ws
            .set_filter_database(&s.name(), &filter_database_text(&s.name(), at))
            .map_err(|err| from_edit(err, "at"))?;
        env.changed_facts(
            &a.sheet,
            [a.r1, a.c1, a.r2, a.c2],
            xlsx_model::Shows::AUTO_FILTER,
        );
        if changed {
            env.changed_name(&xlsx_model::name_id(&s.name(), xlsx_edit::FILTER_DATABASE));
        }
        Ok(())
    }
}
