use crate::*;
use xlsx_sheet::{ERROR_STYLE_ENUM, OPERATOR_ENUM, TYPE_ENUM, shown_enums};

/// range.set_validation's and range.delete_validation's rules. The
/// enumerations are the generated SpreadsheetML schema's
/// (ST_DataValidationType, ST_DataValidationOperator,
/// ST_DataValidationErrorStyle), in snake_case (sheet.ShownEnums).
pub(crate) fn set_validation_rules() -> Vec<Rule> {
    let (types, operators, styles) = (
        shown_enums(TYPE_ENUM),
        shown_enums(OPERATOR_ENUM),
        shown_enums(ERROR_STYLE_ENUM),
    );
    let bad_text = |s: &Option<String>| s.as_ref().is_some_and(|s| !validation_text(s));
    vec![
        rule(
            "at's areas must not overlap",
            "at",
            |o: &RangeSetValidation| overlapping(&o.at.areas),
            r#"{"op":"range.set_validation","at":"Budget!A1:A10 A5","type":"whole","operator":"greater_than","formula1":"=0"}"#,
        ),
        rule(
            &format!("type must be one of {}", types.join(", ")),
            "type",
            move |o: &RangeSetValidation| !types.contains(&o.type_),
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"textLength","formula1":"=5"}"#,
        ),
        rule(
            &format!("operator must be one of {}", operators.join(", ")),
            "operator",
            move |o: &RangeSetValidation| {
                o.operator
                    .as_ref()
                    .is_some_and(|op| !operators.contains(op))
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"whole","operator":"greaterThan","formula1":"=0"}"#,
        ),
        rule(
            &format!("error.style must be one of {}", styles.join(", ")),
            "error",
            move |o: &RangeSetValidation| {
                o.error
                    .as_ref()
                    .and_then(|e| e.style.as_ref())
                    .is_some_and(|s| !styles.contains(s))
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"list","items":["Yes","No"],"error":{"style":"fatal"}}"#,
        ),
        rule(
            "type none takes no formula1, formula2 or items",
            "formula1",
            |o: &RangeSetValidation| {
                o.type_ == "none"
                    && (o.formula1.is_some() || o.formula2.is_some() || o.items.is_some())
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"none","formula1":"=1"}"#,
        ),
        rule(
            "items go with type list, instead of formula1",
            "items",
            |o: &RangeSetValidation| {
                o.items.is_some() && (o.type_ != "list" || o.formula1.is_some())
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"whole","items":["1","2"]}"#,
        ),
        rule(
            "items must be 1 or more non-empty texts without a comma, a double quote or a control character, at most 253 characters with the commas",
            "items",
            |o: &RangeSetValidation| {
                o.items
                    .as_ref()
                    .is_some_and(|items| xlsx_sheet::list_formula(items).is_none())
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"list","items":["a,b"]}"#,
        ),
        rule(
            "give formula1 (or, for a list, items) for every type but none",
            "formula1",
            |o: &RangeSetValidation| o.type_ != "none" && o.formula1.is_none() && o.items.is_none(),
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"decimal","operator":"less_than"}"#,
        ),
        rule(
            "formula1 must be a formula: = and a valid formula",
            "formula1",
            |o: &RangeSetValidation| o.formula1.as_ref().is_some_and(|f| !valid_refers_to(f)),
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"list","formula1":"Yes,No"}"#,
        ),
        rule(
            "formula2 must be a formula: = and a valid formula",
            "formula2",
            |o: &RangeSetValidation| o.formula2.as_ref().is_some_and(|f| !valid_refers_to(f)),
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"whole","formula1":"=1","formula2":"10"}"#,
        ),
        rule(
            "between and not_between (the default operator) take formula2, the upper bound, for whole, decimal, date, time and text_length",
            "formula2",
            |o: &RangeSetValidation| {
                o.formula2.is_none() && needs_formula2(&o.type_, o.operator.as_deref())
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"whole","formula1":"=1"}"#,
        ),
        rule(
            "prompt.title and prompt.text must be non-empty texts without control characters other than tab and line breaks; leave them out for none",
            "prompt",
            move |o: &RangeSetValidation| {
                o.prompt
                    .as_ref()
                    .is_some_and(|p| bad_text(&p.title) || bad_text(&p.text))
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"none","prompt":{"title":""}}"#,
        ),
        rule(
            "error.title and error.text must be non-empty texts without control characters other than tab and line breaks; leave them out for none",
            "error",
            move |o: &RangeSetValidation| {
                o.error
                    .as_ref()
                    .is_some_and(|e| bad_text(&e.title) || bad_text(&e.text))
            },
            r#"{"op":"range.set_validation","at":"Budget!A1","type":"none","error":{"text":"\u0007"}}"#,
        ),
    ]
}

/// deleteValidationRules are range.delete_validation's rules.
pub(crate) fn delete_validation_rules() -> Vec<Rule> {
    vec![rule(
        "at's areas must not overlap",
        "at",
        |o: &RangeDeleteValidation| overlapping(&o.at.areas),
        r#"{"op":"range.delete_validation","at":"Budget!A1:B2 B2"}"#,
    )]
}

/// needsFormula2 reports whether a validation of type typ with operator
/// op (nil: between, the schema default) compares against two bounds.
pub(crate) fn needs_formula2(typ: &str, op: Option<&str>) -> bool {
    matches!(typ, "whole" | "decimal" | "date" | "time" | "text_length")
        && matches!(op, None | Some("between" | "not_between"))
}

/// overlapping reports whether two of areas share a cell.
pub(crate) fn overlapping(areas: &[xlsx_sheet::SheetBox]) -> bool {
    areas
        .iter()
        .enumerate()
        .any(|(i, a)| areas[i + 1..].iter().any(|b| a.meets(*b)))
}

/// validationText reports whether s is a non-empty attribute text with
/// only characters XML 1.0 holds and no control character but tab, line
/// feed and carriage return (an input message may have several lines).
pub(crate) fn validation_text(s: &str) -> bool {
    !s.is_empty()
        && ooxml_xmlscan::valid_chars(s)
        && !s
            .chars()
            .any(|r| r.is_control() && !matches!(r, '\t' | '\n' | '\r'))
}
