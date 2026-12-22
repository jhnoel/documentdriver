use crate::*;

/// filterOperators are ST_FilterOperator's values in snake_case.
pub(crate) fn filter_operators() -> Vec<String> {
    xlsx_sheet::shown_enums(xlsx_sheet::FILTER_OPERATOR_ENUM)
}

/// anyFilterColumn reports whether bad holds for one of o's columns.
pub(crate) fn any_filter_column(
    o: &RangeSetAutoFilter,
    bad: &mut dyn FnMut(&FilterColumn) -> bool,
) -> bool {
    o.columns.iter().flatten().any(bad)
}

/// columnIn reports whether letter is a column of o's range.
pub(crate) fn column_in(o: &RangeSetAutoFilter, letter: &str) -> bool {
    xlsx_formula::column_index(letter).is_some_and(|n| n >= o.at.c1 && n <= o.at.c2)
}

/// setAutoFilterRules are range.set_auto_filter's rules.
pub(crate) fn set_auto_filter_rules() -> Vec<Rule> {
    let operators = filter_operators();
    vec![
        rule(
            "at must be a cell or an area, not whole rows or columns",
            "at",
            |o: &RangeSetAutoFilter| o.at.kind != xlsx_formula::RangeKind::Cells,
            r#"{"op":"range.set_auto_filter","at":"Budget!A:C"}"#,
        ),
        rule(
            "each column must be a column letter inside at",
            "columns",
            |o: &RangeSetAutoFilter| any_filter_column(o, &mut |c| !column_in(o, &c.column)),
            r#"{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"D","values":["East"]}]}"#,
        ),
        rule(
            "a column must not be given twice",
            "columns",
            |o: &RangeSetAutoFilter| {
                let mut seen = std::collections::HashSet::new();
                o.columns.iter().flatten().any(|c| !seen.insert(&c.column))
            },
            r#"{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B","values":["East"]},{"column":"B","values":["West"]}]}"#,
        ),
        rule(
            "a column has values (with blank) or custom (with and), not both, and at least one of them",
            "columns",
            |o: &RangeSetAutoFilter| {
                any_filter_column(o, &mut |c| {
                    let values = c.values.is_some() || c.blank.is_some();
                    let custom = c.custom.is_some() || c.and.is_some();
                    values == custom
                })
            },
            r#"{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B"}]}"#,
        ),
        rule(
            "custom has one or two conditions",
            "columns",
            |o: &RangeSetAutoFilter| {
                any_filter_column(o, &mut |c| {
                    c.custom
                        .as_ref()
                        .is_some_and(|l| l.is_empty() || l.len() > 2)
                })
            },
            r#"{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B","custom":[]}]}"#,
        ),
        rule(
            &format!(
                "a condition's operator must be one of {}",
                operators.join(", ")
            ),
            "columns",
            move |o: &RangeSetAutoFilter| {
                any_filter_column(o, &mut |c| {
                    c.custom
                        .iter()
                        .flatten()
                        .any(|cf| !operators.contains(&cf.operator))
                })
            },
            r#"{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B","custom":[{"operator":"lessThan","value":"5"}]}]}"#,
        ),
    ]
}

/// deleteAutoFilterRules are range.delete_auto_filter's rules (none: any
/// range or sheet is accepted).
pub(crate) fn delete_auto_filter_rules() -> Vec<Rule> {
    Vec::new()
}
