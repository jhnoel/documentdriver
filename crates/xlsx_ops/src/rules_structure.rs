use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The structural ops' rules and help lists (designer-owned).
// PORT: the Go variable rowInsertRules (rules_structure.go:7); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn row_insert_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable columnInsertRules (rules_structure.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn column_insert_rules() -> Vec<Rule> {
    todo!()
}

/// structuralAdjusts is the closed list of references a row or column
/// insert or delete rewrites (docs/design.md, xlsx: Formulas, the
/// "rewritten" tier); help prints it. Anything not listed here or in
/// structuralRefuses is never touched.
pub(crate) static STRUCTURAL_ADJUSTS: &'static [&'static str] = &[
    "cell formulas on every sheet (shared formulas kept, split or unshared by position)",
    "defined names",
    "the sheet's dimension, merged cells, column widths (cols), row and column breaks",
    "hyperlink ranges",
    "conditional formatting and data validation ranges and formulas",
    "the formulas of every other sheet's extension list (x14 conditional formatting, data validation, sparklines)",
    "the sheet's filter (its range, the filtered columns, its sort state) and the sheet's sort state",
    "selections of the sheet's views (a view's topLeftCell, the sheet view's and a pane's, frozen or split, is a scroll position and stays)",
    "table ranges (row shifts), with their autoFilter and sortState",
];

/// structuralRefuses is the closed list of constructs a shift refuses
/// when it would cut or move them (decision 12), each with the
/// operation_failed detail it gives, except the one marked
/// unreadable_target (a defect of the input, ruling C2).
pub(crate) static STRUCTURAL_REFUSES: &'static [&'static str] = &[
    "a multi-cell array formula or a dynamic-array spill the shift cuts",
    "a data table the shift cuts",
    "a pivot table or pivot cache source on the sheet",
    "a table crossed by a column shift; deleting a table's header row or its last data row",
    "x14 extension references (sparklines, x14 conditional formatting and data validation) on the edited sheet at or after the shift",
    "a reference to the sheet from another workbook (external link)",
    "drawing anchors and chart ranges at or after the shift (charts, images, shapes)",
    "comments and threaded comments at or after the shift",
    "a shift of a cell holding a value or a formula, or of a reference, past row 1,048,576 or column XFD (formatting alone pushed past the edge, a column run, a row's attributes or a cell with only a style, is dropped; a range that ends at the edge keeps its end there)",
    "a formula the shift must rewrite that does not lex cleanly, or whose rewritten text would lex into other tokens (unreadable_target, detail naming the cell and the formula)",
];
