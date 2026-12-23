//! The style properties of a table, a row and a cell in document HTML:
//! the writer refuses any other and `docx help html` prints these.

use crate::Scope::{Cell, Row, Table};
use crate::*;

/// TableProperty is one row of TABLE_PROPERTIES.
#[derive(Copy, Clone, Debug)]
pub struct TableProperty {
    pub names: &'static [&'static str],
    /// The elements that take it.
    pub on: &'static [Scope],
    pub values: &'static str,
}

/// property is one row of TABLE_PROPERTIES.
const fn property(
    names: &'static [&'static str],
    on: &'static [Scope],
    values: &'static str,
) -> TableProperty {
    TableProperty { names, on, values }
}

/// TABLE_PROPERTIES are the style properties of <table>, <tr> and <td>.
#[rustfmt::skip]
pub static TABLE_PROPERTIES: &[TableProperty] = &[
    property(&["width"], &[Table, Cell], "in pt or px, a percentage, or auto"),
    property(&["table-layout"], &[Table], "fixed or auto"),
    property(&["margin-left", "margin-right"], &[Table, Row], "the alignment: auto auto (center), auto 0 (right) or 0 auto (left)"),
    property(&["height"], &[Row], "in pt or px"),
    property(&["break-inside"], &[Row], "avoid"),
    property(&["border-collapse"], &[Table, Row], "collapse, or separate with border-spacing"),
    property(&["border-spacing"], &[Table, Row], "in pt or px, with border-collapse:separate"),
    property(&["background-color"], &[Table, Cell], "#RRGGBB or #RGB"),
    property(&["padding"], &[Table, Cell], "one to four lengths in pt or px"),
    property(&["padding-top", "padding-right", "padding-bottom", "padding-left"], &[Table, Cell], "in pt or px"),
    property(&["border", "border-top", "border-right", "border-bottom", "border-left"], &[Table, Cell], "a width in pt or px, a style (none, solid, double, dotted, dashed) and a colour (or currentColor), in any order; the width 0.25pt to 12pt in quarter points or whole eighths"),
    property(&["vertical-align"], &[Cell], "top, middle or bottom"),
    property(&["text-align"], &[Cell], "left, center, right or justify: its paragraphs'"),
];

/// takes_property reports whether an element of scope sc takes the style
/// property name.
pub(crate) fn takes_property(name: &str, sc: Scope) -> bool {
    let row = TABLE_PROPERTIES.iter().find(|p| p.names.contains(&name));
    row.is_some_and(|p| p.on.contains(&sc))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every property of the table is one the writer knows on every
    /// element it lists, and refuses as not stored on every other.
    #[test]
    fn the_writer_takes_the_table() {
        for p in TABLE_PROPERTIES {
            for name in p.names {
                for (sc, tag) in [(Table, "table"), (Row, "tr"), (Cell, "td")] {
                    let errs = check_table_css(tag, &format!("{name}:?"));
                    let stored = !errs.iter().any(|e| e.to_string().contains("is not stored"));
                    assert_eq!(stored, p.on.contains(&sc), "{name} on <{tag}>: {errs:?}");
                }
            }
        }
    }
}
