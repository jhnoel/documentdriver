use crate::*;
use xlsx_formula::RangeKind;

/// row.format, column.format, cell.merge and cell.split rules (designer-owned).
pub(crate) fn row_format_rules() -> Vec<Rule> {
    vec![
        rule(
            "give height, hidden or both",
            "",
            |o: &RowFormat| o.height.is_none() && o.hidden.is_none(),
            r#"{"op":"row.format","at":"Budget!5:5"}"#,
        ),
        rule(
            "height must be from 0 to 409 points",
            "height",
            |o: &RowFormat| o.height.is_some_and(|h| !(0.0..=409.0).contains(&h)),
            r#"{"op":"row.format","at":"Budget!5:5","height":500}"#,
        ),
    ]
}

pub(crate) fn column_format_rules() -> Vec<Rule> {
    vec![
        rule(
            "give width, hidden or both",
            "",
            |o: &ColumnFormat| o.width.is_none() && o.hidden.is_none(),
            r#"{"op":"column.format","at":"Budget!C:C"}"#,
        ),
        rule(
            "width must be from 0 to 255 characters",
            "width",
            |o: &ColumnFormat| o.width.is_some_and(|w| !(0.0..=255.0).contains(&w)),
            r#"{"op":"column.format","at":"Budget!C:C","width":300}"#,
        ),
    ]
}

pub(crate) fn merge_rules() -> Vec<Rule> {
    vec![rule(
        "at must be an area of two or more cells",
        "at",
        |o: &CellMerge| !is_area(&o.at),
        r#"{"op":"cell.merge","at":"Budget!A1"}"#,
    )]
}

pub(crate) fn split_rules() -> Vec<Rule> {
    vec![rule(
        "at must be an area of two or more cells",
        "at",
        |o: &CellSplit| !is_area(&o.at),
        r#"{"op":"cell.split","at":"Budget!A:A"}"#,
    )]
}

/// isArea reports whether a is a cell range spanning two or more cells.
pub(crate) fn is_area(a: &RangeAddress) -> bool {
    a.kind == RangeKind::Cells && (a.r1 != a.r2 || a.c1 != a.c2)
}
