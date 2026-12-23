use crate::*;
use gostd::strings::equal_fold;
use xlsx_formula::RangeKind;

/// table.add's rules. A table's name follows the
/// defined-name rules (validDefinedName), as Excel's does.
pub(crate) fn table_add_rules() -> Vec<Rule> {
    vec![
        rule(
            "at must be a cell or an area, not whole rows or columns",
            "at",
            |o: &TableAdd| o.at.kind != RangeKind::Cells,
            r#"{"op":"table.add","at":"Budget!A:C","name":"Sales"}"#,
        ),
        rule(
            r"a name starts with a letter, _ or \, has letters, digits, _, . and \ after, is not a cell reference (A1, R1C1) and is at most 255 characters",
            "name",
            |o: &TableAdd| !valid_defined_name(&o.name),
            r#"{"op":"table.add","at":"Budget!A1:C10","name":"A1"}"#,
        ),
        rule(
            "a table with a header row has at least two rows: the header and a data row",
            "at",
            |o: &TableAdd| o.header.unwrap_or(true) && o.at.r1 == o.at.r2,
            r#"{"op":"table.add","at":"Budget!A1:C1","name":"Sales"}"#,
        ),
        rule(
            "style must be a non-empty text without control characters",
            "style",
            |o: &TableAdd| o.style.as_ref().is_some_and(|s| !link_text(s)),
            r#"{"op":"table.add","at":"Budget!A1:C10","name":"Sales","style":""}"#,
        ),
        rule(
            "id is table: and the name",
            "id",
            |o: &TableAdd| {
                (o.id.as_ref()).is_some_and(|id| !equal_fold(id, &xlsx_model::table_id(&o.name)))
            },
            r#"{"op":"table.add","at":"Budget!A1:C10","name":"Sales","id":"table:Costs"}"#,
        ),
    ]
}

/// tableDeleteRules are table.delete's rules (none: any table address
/// is accepted).
pub(crate) fn table_delete_rules() -> Vec<Rule> {
    Vec::new()
}
