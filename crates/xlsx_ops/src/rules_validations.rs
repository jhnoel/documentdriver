use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// range.set_validation's and range.delete_validation's rules. The
/// enumerations are the generated SpreadsheetML schema's
/// (ST_DataValidationType, ST_DataValidationOperator,
/// ST_DataValidationErrorStyle), in snake_case (sheet.ShownEnums).
// PORT: the Go variable setValidationRules (rules_validations.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_validation_rules() -> Vec<Rule> {
    todo!()
}

/// deleteValidationRules are range.delete_validation's rules.
// PORT: the Go variable deleteValidationRules (rules_validations.go:71); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_validation_rules() -> Vec<Rule> {
    todo!()
}

/// needsFormula2 reports whether a validation of type typ with operator
/// op (nil: between, the schema default) compares against two bounds.
pub(crate) fn needs_formula2(typ: &str, op: Option<&String>) -> bool {
    todo!()
}

/// overlapping reports whether two of areas share a cell.
pub(crate) fn overlapping(areas: &[xlsx_sheet::SheetBox]) -> bool {
    todo!()
}

/// validationText reports whether s is a non-empty attribute text with
/// only characters XML 1.0 holds and no control character but tab, line
/// feed and carriage return (an input message may have several lines).
pub(crate) fn validation_text(s: &str) -> bool {
    todo!()
}
