use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// writableTypes are sheet.WritableRuleTypes in snake_case.
// PORT: the Go variable writableTypes (rules_condformats.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn writable_types() -> Vec<String> {
    todo!()
}

/// cellOperators are the ST_ConditionalFormattingOperator values a
/// cell_is rule takes (snake_case): all but the text rules' own.
// PORT: the Go variable cellOperators (rules_condformats.go:29); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn cell_operators() -> Vec<String> {
    todo!()
}

/// textOperators returns the operators the text rules store
/// (sheet.TextRuleOperator's values).
pub(crate) fn text_operators() -> Vec<String> {
    todo!()
}

/// The messages of the rules checked in part without the document and
/// in part by Run (unkeptBounds, unkeptPriorities).
pub(crate) const MSG_COND_FORMULA_COUNT: &str = "a cell_is rule takes one formula (two for between and not_between), an expression rule one; other types take none";

pub(crate) const MSG_COND_FORMULA: &str = "each formula must be = and a valid formula";

pub(crate) const MSG_COND_PRIORITY: &str = "a priority must be 1 to 2147483647 and given to one rule only";

/// maxCondFormulas is the most formula children CT_CfRule holds, from
/// the generated schema's content model (3).
// PORT: the Go variable maxCondFormulas (rules_condformats.go:59); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn max_cond_formulas() -> i64 {
    todo!()
}

/// textTypes are the rule types that take text.
pub(crate) static TEXT_TYPES: &'static [&'static str] = &["contains_text", "not_contains_text", "begins_with", "ends_with"];

/// anyRule reports whether bad holds for one of o's rules.
pub(crate) fn any_rule(o: &RangeSetConditionalFormat, bad: &mut dyn FnMut(&CondRule) -> bool) -> bool {
    todo!()
}

/// formulaCount is the number of formulas a rule of type typ with
/// operator op takes.
pub(crate) fn formula_count(typ: &str, op: Option<&String>) -> i64 {
    todo!()
}

/// setCondFormatRules are range.set_conditional_format's rules.
// PORT: the Go variable setCondFormatRules (rules_condformats.go:98); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_cond_format_rules() -> Vec<Rule> {
    todo!()
}

impl CondDxf {
    /// valid reports whether d is a differential format the tool writes:
    /// one field set or more, colours RRGGBB, border a line style other than
    /// none, border_color only with border.
    pub(crate) fn valid(&self) -> bool {
        todo!()
    }
}

/// deleteCondFormatRules are range.delete_conditional_format's rules.
// PORT: the Go variable deleteCondFormatRules (rules_condformats.go:208); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_cond_format_rules() -> Vec<Rule> {
    todo!()
}
