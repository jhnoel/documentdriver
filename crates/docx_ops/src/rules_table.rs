use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// tableAddressAs is docxdriver's tables::address check, over the given
/// components: each a prefix and a number from 1 ("table:", "row:",
/// "cell:", "column:"); the first may be an alias ("$name"). It returns
/// the message for a malformed address.
pub(crate) fn table_address_as(at: &str, kinds: &[String]) -> Option<String> {
    todo!()
}

/// asciiWord reports whether s is ASCII letters, digits and underscores.
pub(crate) fn ascii_word(s: &str) -> bool {
    todo!()
}

/// tableAddressRule states the table address rule for the given kinds,
/// as help lists it: "at is a table:N/row:N address (N from 1), or
/// $name/row:N with an alias an earlier as defined".
pub(crate) fn table_address_rule(kinds: &[String]) -> String {
    todo!()
}

/// addressRule returns the table address rule for the given depth.
pub(crate) fn address_rule<T: Clone + 'static>(depth: i64, at: &mut dyn FnMut(&mut T) -> String, example: &str) -> Rule {
    todo!()
}

/// addressRuleAs returns the table address rule for the given kinds.
pub(crate) fn address_rule_as<T: Clone + 'static>(kinds: &[String], at: &mut dyn FnMut(&mut T) -> String, example: &str) -> Rule {
    todo!()
}

/// dimensionMsg is the range of a table, row or cell length. Its rules are
/// Stored: read shows a longer length a table holds.
pub(crate) const DIMENSION_MSG: &str = "table, row and cell lengths must be between 0 and 1584 points";

/// tableColor is the table validators' color check.
pub(crate) fn table_color(c: &str) -> bool {
    todo!()
}

/// borderStyles are the border styles format_table and format_cell write.
pub(crate) static BORDER_STYLES: &'static [&'static str] = &[
    "nil",
    "none",
    "single",
    "double",
    "dotted",
    "dashed",
    "dotDash",
    "dotDotDash",
    "triple",
    "wave",
    "doubleWave",
];

#[derive(Clone, Default)]
pub(crate) struct Side {
    pub(crate) name: String,
    pub(crate) border: Option<Rc<dyn Fn(&TableBorders) -> TableBorder>>,
    pub(crate) pad: Option<Rc<dyn Fn(&CellPadding) -> Points>>,
}

/// borderSides are the borders in the order docxdriver checks them.
// PORT: the Go variable borderSides (rules_table.go:100); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn border_sides() -> Vec<Side> {
    todo!()
}

/// paddingSides are the padding sides in the order docxdriver checks them.
// PORT: the Go variable paddingSides (rules_table.go:110); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn padding_sides() -> Vec<Side> {
    todo!()
}

/// paddingRules are padding_valid's checks, one rule per side.
pub(crate) fn padding_rules<T: Clone + 'static>(pad: &mut dyn FnMut(&mut T) -> CellPadding, op: &str, at: &str) -> Vec<Rule> {
    todo!()
}

/// widthRules are width_valid's checks.
pub(crate) fn width_rules<T: Clone + 'static>(width: &mut dyn FnMut(&mut T) -> TableWidth, op: &str, at: &str) -> Vec<Rule> {
    todo!()
}

/// borderRules are borders_valid's checks: per side, style, color and
/// width.
pub(crate) fn border_rules<T: Clone + 'static>(borders: &mut dyn FnMut(&mut T) -> TableBorders, op: &str, at: &str) -> Vec<Rule> {
    todo!()
}

/// clearRule is clear_valid: the first clear entry not in names.
pub(crate) fn clear_rule<T: Clone + 'static>(clear_of: &mut dyn FnMut(&mut T) -> Vec<String>, names: &[String], example: &str) -> Rule {
    todo!()
}

// PORT: the Go variable formatTableRules (rules_table.go:190); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn format_table_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable formatCellRules (rules_table.go:245); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn format_cell_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable formatRowRules (rules_table.go:271); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn format_row_rules() -> Vec<Rule> {
    todo!()
}

pub(crate) static COLUMN_ADDRESS: &'static [&'static str] = &["table:", "column:"];

pub(crate) const COUNT_MSG: &str = "count must be 1..100";

/// badCount reports whether count n lies outside 1 to 100.
pub(crate) fn bad_count(n: Whole) -> bool {
    todo!()
}

/// aliasMsg is the rule of an op's `as`: the alias grammar.
pub(crate) const ALIAS_MSG: &str = "as must match [A-Za-z_][A-Za-z0-9_]*";

// PORT: the Go variable deleteTableRules (rules_table.go:304); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_table_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable insertRowsRules (rules_table.go:309); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn insert_rows_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable deleteRowsRules (rules_table.go:320); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_rows_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable insertColumnsRules (rules_table.go:328); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn insert_columns_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable deleteColumnsRules (rules_table.go:339); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_columns_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable mergeCellsRules (rules_table.go:347); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn merge_cells_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable splitCellRules (rules_table.go:363); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn split_cell_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable insertTableRules (rules_table.go:368); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn insert_table_rules() -> Vec<Rule> {
    todo!()
}
