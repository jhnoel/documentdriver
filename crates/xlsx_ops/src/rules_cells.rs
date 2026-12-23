use crate::*;
use xlsx_formula::{MAX_COLS, MAX_ROWS, RangeKind};

/// range.set's rules (designer-owned).
pub(crate) fn range_set_rules() -> Vec<Rule> {
    // The size of the values, None for none.
    let size = |o: &RangeSet| {
        o.values
            .0
            .first()
            .map(|row| (o.values.0.len() as i64, row.len() as i64))
    };
    vec![
        rule(
            "at must be a cell or an area, not whole rows or columns",
            "at",
            |o: &RangeSet| o.at.kind != RangeKind::Cells,
            r#"{"op":"range.set","at":"Budget!1:2","values":[[1]]}"#,
        ),
        rule(
            "values must fill at exactly: as many rows and columns as the range",
            "values",
            move |o: &RangeSet| {
                !o.at.single
                    && size(o).is_some_and(|n| n != (o.at.r2 - o.at.r1 + 1, o.at.c2 - o.at.c1 + 1))
            },
            r#"{"op":"range.set","at":"Budget!A1:B2","values":[[1,2]]}"#,
        ),
        rule(
            "values run past the last row or column of the sheet",
            "values",
            move |o: &RangeSet| {
                size(o).is_some_and(|(rows, cols)| {
                    o.at.r1 + rows - 1 > MAX_ROWS || o.at.c1 + cols - 1 > MAX_COLS
                })
            },
            r#"{"op":"range.set","at":"Budget!XFD1","values":[[1,2]]}"#,
        ),
    ]
}
