use crate::*;
use xlsx_formula::{MAX_COLS, MAX_ROWS};

/// The structural ops' rules and help lists (designer-owned).
pub(crate) fn row_insert_rules() -> Vec<Rule> {
    vec![
        rule(
            "at must be one row (Budget!5:5)",
            "at",
            |o: &RowInsert| o.at.from != o.at.to,
            r#"{"op":"row.insert","at":"Budget!5:6","position":"before"}"#,
        ),
        rule(
            "count must be from 1 to 1048576",
            "count",
            |o: &RowInsert| o.count.is_some_and(|n| !(1..=MAX_ROWS).contains(&n)),
            r#"{"op":"row.insert","at":"Budget!5:5","position":"before","count":0}"#,
        ),
    ]
}

pub(crate) fn column_insert_rules() -> Vec<Rule> {
    vec![
        rule(
            "at must be one column (Budget!C:C)",
            "at",
            |o: &ColumnInsert| o.at.from != o.at.to,
            r#"{"op":"column.insert","at":"Budget!C:D","position":"after"}"#,
        ),
        rule(
            "count must be from 1 to 16384",
            "count",
            |o: &ColumnInsert| o.count.is_some_and(|n| !(1..=MAX_COLS).contains(&n)),
            r#"{"op":"column.insert","at":"Budget!C:C","position":"after","count":0}"#,
        ),
    ]
}

/// structuralAdjusts is the closed list of references a row or column
/// insert or delete rewrites (docs/design.md, xlsx: Formulas, the
/// "rewritten" tier); help prints it. Anything not listed here or in
/// structuralRefuses is never touched.
pub(crate) static STRUCTURAL_ADJUSTS: &[&str] = &[
    "cell formulas on every sheet (shared formulas kept, split or unshared by position)",
    "defined names",
    "the sheet's dimension, merged cells, column widths (cols), row and column breaks",
    "hyperlink ranges",
    "conditional formatting and data validation ranges and formulas",
    "the formulas of every other sheet's extension list (x14 conditional formatting, data validation, sparklines)",
    "the sheet's filter (its range, the filtered columns, its sort state) and the sheet's sort state",
    "selections of the sheet's views (a view's topLeftCell, the sheet view's and a pane's, frozen or split, is a scroll position and stays)",
    "table ranges (row shifts), with their autoFilter and sortState",
    "comments, with their boxes (moved as far as the comment's cell, their size kept) and their threads; those of a deleted cell go",
];

/// structuralRefuses is the closed list of constructs a shift refuses
/// when it would cut or move them (decision 12), each with the
/// operation_failed detail it gives, except the one marked
/// unreadable_target (a defect of the input, ruling C2).
pub(crate) static STRUCTURAL_REFUSES: &[Refusal] = &[
    no("an array formula or a dynamic-array spill the shift cuts").detail("such as the array formula at Budget!B2:B5"),
    no("a data table the shift cuts, or whose input cell a delete removes").detail("what was found"),
    no("a pivot table or pivot cache source on the sheet").detail("such as a pivot table on Budget"),
    no("a table crossed by a column shift; deleting a table's header row, its totals row or its last data row").detail("such as a table on Budget"),
    no("x14 extension references (sparklines, x14 conditional formatting and data validation) on the edited sheet at or after the shift").detail("such as an x14 extension reference on Budget"),
    no("protected ranges, and worksheet elements the tool does not know, at or after the shift").detail("what was found"),
    no("a reference to the sheet from another workbook (external link)").detail("what was found"),
    no("drawing anchors and chart ranges at or after the shift (charts, images, shapes)").detail("what was found"),
    no("a form control in the sheet's VML drawing at or after the shift, and a comment moved past the edge of the sheet").detail("such as a VML drawing on Budget"),
    no("comments to move that cannot be read or that two sheets share").unreadable(),
    no("a shift of a cell holding a value or a formula, or of a reference, past row 1,048,576 or column XFD (formatting alone pushed past the edge, a column run, a row's attributes or a cell with only a style, is dropped; a range that ends at the edge keeps its end there)").detail("such as a cell past column XFD"),
    no("a formula the shift must rewrite that does not lex cleanly, or whose rewritten text would lex into other tokens").unreadable().detail("the cell and the formula"),
];
