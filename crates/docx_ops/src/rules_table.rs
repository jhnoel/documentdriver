use crate::*;
use gostd::strconv::quote;
use std::rc::Rc;

/// tableAddressAs is docxdriver's tables::address check, over the given
/// components: each a prefix and a number from 1 ("table:", "row:",
/// "cell:", "column:"); the first may be an alias ("$name"). It returns
/// the message for a malformed address.
pub(crate) fn table_address_as(at: &str, kinds: &[&str]) -> Option<String> {
    let parts: Vec<&str> = at.split('/').collect();
    if parts.len() != kinds.len() {
        let form: Vec<String> = kinds.iter().map(|k| format!("{k}N")).collect();
        return Some(format!(
            "expected {} address, got {}",
            form.join("/"),
            quote(at)
        ));
    }
    for (i, (p, kind)) in parts.iter().zip(kinds).enumerate() {
        if i == 0 && p.strip_prefix('$').is_some_and(cli::valid_alias) {
            continue;
        }
        if !p
            .strip_prefix(kind)
            .and_then(address_number)
            .is_some_and(|n| n > 0)
        {
            return Some(format!("invalid table address component {}", quote(p)));
        }
    }
    None
}

/// tableAddressRule states the table address rule for the given kinds,
/// as help lists it: "at is a table:N/row:N address (N from 1), or
/// $name/row:N with an alias an earlier as defined".
pub(crate) fn table_address_rule(kinds: &[&str]) -> String {
    let mut form = String::new();
    let mut alias = "$name".to_string();
    for (i, k) in kinds.iter().enumerate() {
        if i > 0 {
            form.push('/');
            alias.push_str(&format!("/{k}N"));
        }
        form.push_str(&format!("{k}N"));
    }
    format!("at is a {form} address (N from 1), or {alias} with an alias an earlier as defined")
}

/// addressRule returns the table address rule for the given depth.
pub(crate) fn address_rule<T: 'static>(
    depth: usize,
    at: impl Fn(&T) -> String + 'static,
    example: &str,
) -> Rule {
    address_rule_as(&["table:", "row:", "cell:"][..depth], at, example)
}

/// addressRuleAs returns the table address rule for the given kinds.
pub(crate) fn address_rule_as<T: 'static>(
    kinds: &'static [&'static str],
    at: impl Fn(&T) -> String + 'static,
    example: &str,
) -> Rule {
    rule_x(
        table_address_rule(kinds),
        move |t: &T| table_address_as(&at(t), kinds).map(|msg| fault(msg, "at")),
        example,
    )
}

/// dimensionMsg is the range of a table, row or cell length. Its rules are
/// Stored: read shows a longer length a table holds.
pub(crate) const DIMENSION_MSG: &str =
    "table, row and cell lengths must be between 0 and 1584 points";

/// borderStyles are the border styles format_table and format_cell write.
pub(crate) static BORDER_STYLES: &[&str] = &[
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

/// BorderSide is a side's plan name and its border.
type BorderSide = (&'static str, fn(&TableBorders) -> Option<TableBorder>);

/// PaddingSide is a side's plan name and its padding.
type PaddingSide = (&'static str, fn(&CellPadding) -> Option<Points>);

/// borderSides are the borders in the order docxdriver checks them.
static BORDER_SIDES: [BorderSide; 6] = [
    ("top", |b| b.top.clone()),
    ("left", |b| b.left.clone()),
    ("bottom", |b| b.bottom.clone()),
    ("right", |b| b.right.clone()),
    ("inside_horizontal", |b| b.inside_horizontal.clone()),
    ("inside_vertical", |b| b.inside_vertical.clone()),
];

/// paddingSides are the padding sides in the order docxdriver checks them.
static PADDING_SIDES: [PaddingSide; 4] = [
    ("top", |p| p.top),
    ("right", |p| p.right),
    ("bottom", |p| p.bottom),
    ("left", |p| p.left),
];

/// paddingRules are padding_valid's checks, one rule per side.
pub(crate) fn padding_rules<T: 'static>(
    pad: impl Fn(&T) -> Option<CellPadding> + 'static,
    op: &str,
    at: &str,
) -> Vec<Rule> {
    let pad = Rc::new(pad);
    let (op, at) = (quote(op), quote(at));
    let mut out = Vec::new();
    for (name, side) in PADDING_SIDES {
        let pad = pad.clone();
        out.push(stored(rule(
            DIMENSION_MSG,
            &format!("padding.{name}"),
            move |t: &T| pad(t).is_some_and(|p| over_length(side(&p).as_ref())),
            &format!(
                r#"{{"op":{},"at":{},"padding":{{{}:1584.05}}}}"#,
                op,
                at,
                quote(name)
            ),
        )));
    }
    out
}

/// widthRules are width_valid's checks.
pub(crate) fn width_rules<T: 'static>(
    width: impl Fn(&T) -> Option<TableWidth> + 'static,
    op: &str,
    at: &str,
) -> Vec<Rule> {
    let width = Rc::new(width);
    let (points, percent) = (width.clone(), width);
    let (op, at) = (quote(op), quote(at));
    vec![
        stored(rule(
            DIMENSION_MSG,
            "width",
            move |t: &T| matches!(points(t), Some(TableWidth::Points(w)) if over_length(Some(&w))),
            &format!(r#"{{"op":{},"at":{},"width":1584.05}}"#, op, at),
        )),
        rule(
            "table percentage width must be > 0 and <= 100",
            "width",
            move |t: &T| matches!(percent(t), Some(TableWidth::Percent(w)) if !(w > 0.0 && w <= 100.0)),
            &format!(r#"{{"op":{},"at":{},"width":"150%"}}"#, op, at),
        ),
    ]
}

/// borderRules are borders_valid's checks: per side, style, color and
/// width.
pub(crate) fn border_rules<T: 'static>(
    borders: impl Fn(&T) -> Option<TableBorders> + 'static,
    op: &str,
    at: &str,
) -> Vec<Rule> {
    let borders = Rc::new(borders);
    let (op, at) = (quote(op), quote(at));
    let mut out = Vec::new();
    for (name, side) in BORDER_SIDES {
        let get = || {
            let borders = borders.clone();
            move |t: &T| borders(t).and_then(|b| side(&b))
        };
        let (style, color, width) = (get(), get(), get());
        let base = format!("borders.{name}");
        let key = quote(name);
        out.push(rule(
            "unsupported table border style",
            &format!("{base}.style"),
            move |t: &T| style(t).is_some_and(|b| !BORDER_STYLES.contains(&b.style.as_str())),
            &format!(
                r#"{{"op":{},"at":{},"borders":{{{}:{{"style":"groove"}}}}}}"#,
                op, at, key
            ),
        ));
        out.push(rule(
            "border color must be #RRGGBB",
            &format!("{base}.color"),
            move |t: &T| {
                color(t)
                    .and_then(|b| b.color)
                    .is_some_and(|c| !is_color(&c))
            },
            &format!(
                r#"{{"op":{},"at":{},"borders":{{{}:{{"style":"single","color":"red"}}}}}}"#,
                op, at, key
            ),
        ));
        out.push(rule(
            "border width must be 0.25..12 points in quarter-point increments",
            &format!("{base}.width"),
            move |t: &T| {
                width(t)
                    .and_then(|b| b.width)
                    .is_some_and(|w| w.float() > 12.0 || w.float() < 0.25 || w.0 % 5 != 0)
            },
            &format!(
                r#"{{"op":{},"at":{},"borders":{{{}:{{"style":"single","width":0.3}}}}}}"#,
                op, at, key
            ),
        ));
    }
    out
}

/// clearRule is clear_valid: the first clear entry not in names.
pub(crate) fn clear_rule<T: 'static>(
    clear_of: impl Fn(&T) -> Vec<String> + 'static,
    names: &'static [&'static str],
    example: &str,
) -> Rule {
    rule_x(
        format!("clear lists only {}", names.join(", ")),
        move |t: &T| {
            let clear = clear_of(t);
            let i = clear.iter().position(|c| !names.contains(&c.as_str()))?;
            Some(fault(
                format!("unknown clear property {}", quote(&clear[i])),
                format!("clear[{i}]"),
            ))
        },
        example,
    )
}

pub(crate) fn format_table_rules() -> Vec<Rule> {
    let mut rules = vec![address_rule(
        1,
        |f: &FormatTable| f.at.clone(),
        r#"{"op":"table.format","at":"table:1/row:1","alignment":"center"}"#,
    )];
    rules.extend(padding_rules(
        |f: &FormatTable| f.padding.clone(),
        "table.format",
        "table:1",
    ));
    rules.extend([
        stored(rule(
            DIMENSION_MSG,
            "cell_spacing",
            |f: &FormatTable| over_length(f.cell_spacing.as_ref()),
            r#"{"op":"table.format","at":"table:1","cell_spacing":1584.05}"#,
        )),
        stored(rule_x(
            DIMENSION_MSG,
            |f: &FormatTable| {
                let i = f
                    .column_widths
                    .as_ref()?
                    .iter()
                    .position(|w| over_length(Some(w)))?;
                Some(fault(DIMENSION_MSG, format!("column_widths[{i}]")))
            },
            r#"{"op":"table.format","at":"table:1","column_widths":[1584.05]}"#,
        )),
    ]);
    rules.extend(width_rules(
        |f: &FormatTable| f.width.clone(),
        "table.format",
        "table:1",
    ));
    rules.extend(border_rules(
        |f: &FormatTable| f.borders.clone(),
        "table.format",
        "table:1",
    ));
    rules.extend([
        clear_rule(
            |f: &FormatTable| f.clear.clone(),
            &[
                "width",
                "layout",
                "alignment",
                "borders",
                "cell_spacing",
                "padding",
                "style",
            ],
            r#"{"op":"table.format","at":"table:1","clear":["shading"]}"#,
        ),
        rule(
            "layout must be autofit or fixed",
            "layout",
            |f: &FormatTable| not_one_of(&f.layout, &["autofit", "fixed"]),
            r#"{"op":"table.format","at":"table:1","layout":"auto"}"#,
        ),
        rule(
            "table alignment must be left, center or right",
            "alignment",
            |f: &FormatTable| not_one_of(&f.alignment, &["left", "center", "right"]),
            r#"{"op":"table.format","at":"table:1","alignment":"justify"}"#,
        ),
        rule(
            "column_widths must contain positive point widths",
            "column_widths",
            |f: &FormatTable| {
                f.column_widths
                    .as_ref()
                    .is_some_and(|ws| ws.is_empty() || ws.iter().any(|w| w.0 <= 0))
            },
            r#"{"op":"table.format","at":"table:1","column_widths":[72,0]}"#,
        ),
        rule(
            "table.format requires a property",
            "",
            |f: &FormatTable| {
                f.width.is_none()
                    && f.column_widths.is_none()
                    && f.layout.is_none()
                    && f.alignment.is_none()
                    && f.borders.is_none()
                    && f.cell_spacing.is_none()
                    && f.padding.is_none()
                    && f.style.is_none()
                    && f.clear.is_empty()
            },
            r#"{"op":"table.format","at":"table:1"}"#,
        ),
    ]);
    rules
}

pub(crate) fn format_cell_rules() -> Vec<Rule> {
    let mut rules = vec![address_rule(
        3,
        |f: &FormatCell| f.at.clone(),
        r##"{"op":"cell.format","at":"table:1/row:1/cell:0","fill":"#FFFFFF"}"##,
    )];
    rules.extend(padding_rules(
        |f: &FormatCell| f.padding.clone(),
        "cell.format",
        "table:1/row:1/cell:1",
    ));
    rules.extend(width_rules(
        |f: &FormatCell| f.width.clone(),
        "cell.format",
        "table:1/row:1/cell:1",
    ));
    rules.extend(border_rules(
        |f: &FormatCell| f.borders.clone(),
        "cell.format",
        "table:1/row:1/cell:1",
    ));
    rules.extend([
        clear_rule(
            |f: &FormatCell| f.clear.clone(),
            &["width", "borders", "fill", "padding", "vertical_alignment"],
            r#"{"op":"cell.format","at":"table:1/row:1/cell:1","clear":["shading"]}"#,
        ),
        rule(
            "cell fill must be #RRGGBB",
            "fill",
            |f: &FormatCell| f.fill.as_ref().is_some_and(|c| !is_color(c)),
            r##"{"op":"cell.format","at":"table:1/row:1/cell:1","fill":"#fff"}"##,
        ),
        rule(
            "vertical_alignment must be top, center or bottom",
            "vertical_alignment",
            |f: &FormatCell| not_one_of(&f.vertical_alignment, &["top", "center", "bottom"]),
            r#"{"op":"cell.format","at":"table:1/row:1/cell:1","vertical_alignment":"middle"}"#,
        ),
        rule(
            "cell.format requires a property",
            "",
            |f: &FormatCell| {
                f.width.is_none()
                    && f.borders.is_none()
                    && f.fill.is_none()
                    && f.padding.is_none()
                    && f.vertical_alignment.is_none()
                    && f.clear.is_empty()
            },
            r#"{"op":"cell.format","at":"table:1/row:1/cell:1"}"#,
        ),
    ]);
    rules
}

pub(crate) fn format_row_rules() -> Vec<Rule> {
    vec![
        address_rule(
            2,
            |f: &FormatRow| f.at.clone(),
            r#"{"op":"row.format","at":"table:1/cell:1","allow_split":true}"#,
        ),
        stored(rule(
            DIMENSION_MSG,
            "height",
            |f: &FormatRow| over_length(f.height.as_ref()),
            r#"{"op":"row.format","at":"table:1/row:1","height":1584.05}"#,
        )),
        clear_rule(
            |f: &FormatRow| f.clear.clone(),
            &["height", "height_rule", "repeating_header", "allow_split"],
            r#"{"op":"row.format","at":"table:1/row:1","clear":["width"]}"#,
        ),
        rule(
            "height_rule must be auto, at_least or exact",
            "height_rule",
            |f: &FormatRow| not_one_of(&f.height_rule, &["auto", "at_least", "exact"]),
            r#"{"op":"row.format","at":"table:1/row:1","height_rule":"atLeast"}"#,
        ),
        rule(
            "row.format requires a property",
            "",
            |f: &FormatRow| {
                f.height.is_none()
                    && f.height_rule.is_none()
                    && f.repeating_header.is_none()
                    && f.allow_split.is_none()
                    && f.clear.is_empty()
            },
            r#"{"op":"row.format","at":"table:1/row:1"}"#,
        ),
    ]
}

pub(crate) static COLUMN_ADDRESS: &[&str] = &["table:", "column:"];

pub(crate) const COUNT_MSG: &str = "count must be 1..100";

/// badCount reports whether count n lies outside 1 to 100.
pub(crate) fn bad_count(n: Whole) -> bool {
    n.0 == 0 || n.0 > 100
}

pub(crate) fn delete_table_rules() -> Vec<Rule> {
    vec![address_rule(
        1,
        |d: &DeleteTable| d.at.clone(),
        r#"{"op":"table.delete","at":"1"}"#,
    )]
}

/// oneLineMsg is the rule of cells: the html of one new row or column.
const ONE_LINE_MSG: &str = "cells needs count 1";

pub(crate) fn insert_rows_rules() -> Vec<Rule> {
    vec![
        address_rule(
            2,
            |r: &InsertRows| r.at.clone(),
            r#"{"op":"row.insert","at":"table:1/row:0","position":"after","count":1}"#,
        ),
        rule(
            cli::ALIAS_RULE,
            "as",
            |r: &InsertRows| r.alias.as_ref().is_some_and(|a| !cli::valid_alias(a)),
            r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"as":"new rows"}"#,
        ),
        rule(
            COUNT_MSG,
            "count",
            |r: &InsertRows| bad_count(r.count),
            r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":0}"#,
        ),
        rule(
            ONE_LINE_MSG,
            "count",
            |r: &InsertRows| r.cells.is_some() && r.count.0 != 1,
            r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":2,"cells":["a"]}"#,
        ),
    ]
}

pub(crate) fn delete_rows_rules() -> Vec<Rule> {
    vec![
        address_rule(
            2,
            |r: &DeleteRows| r.at.clone(),
            r#"{"op":"row.delete","at":"table:1","count":1}"#,
        ),
        rule(
            COUNT_MSG,
            "count",
            |r: &DeleteRows| bad_count(r.count),
            r#"{"op":"row.delete","at":"table:1/row:1","count":101}"#,
        ),
    ]
}

pub(crate) fn insert_columns_rules() -> Vec<Rule> {
    vec![
        address_rule_as(
            COLUMN_ADDRESS,
            |c: &InsertColumns| c.at.clone(),
            r#"{"op":"column.insert","at":"table:1/row:1","position":"after","count":1}"#,
        ),
        rule(
            cli::ALIAS_RULE,
            "as",
            |c: &InsertColumns| c.alias.as_ref().is_some_and(|a| !cli::valid_alias(a)),
            r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"as":"new columns"}"#,
        ),
        rule(
            COUNT_MSG,
            "count",
            |c: &InsertColumns| bad_count(c.count),
            r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":101}"#,
        ),
        rule(
            ONE_LINE_MSG,
            "count",
            |c: &InsertColumns| c.cells.is_some() && c.count.0 != 1,
            r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":2,"cells":["a"]}"#,
        ),
    ]
}

pub(crate) fn delete_columns_rules() -> Vec<Rule> {
    vec![
        address_rule_as(
            COLUMN_ADDRESS,
            |c: &DeleteColumns| c.at.clone(),
            r#"{"op":"column.delete","at":"table:1/column:0","count":1}"#,
        ),
        rule(
            COUNT_MSG,
            "count",
            |c: &DeleteColumns| bad_count(c.count),
            r#"{"op":"column.delete","at":"table:1/column:1","count":0}"#,
        ),
    ]
}

pub(crate) fn merge_cells_rules() -> Vec<Rule> {
    vec![
        address_rule(
            3,
            |m: &MergeCells| m.at.clone(),
            r#"{"op":"cell.merge","at":"table:1/row:1","row_span":2,"column_span":1}"#,
        ),
        rule_x(
            "row_span and column_span must be positive and cover more than one cell",
            |m: &MergeCells| {
                let msg = "row_span and column_span must be positive and cover more than one cell";
                if m.row_span.0 == 0 {
                    return Some(fault(msg, "row_span"));
                }
                (m.column_span.0 == 0 || m.row_span.0 <= 1 && m.column_span.0 <= 1)
                    .then(|| fault(msg, "column_span"))
            },
            r#"{"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":1,"column_span":1}"#,
        ),
    ]
}

pub(crate) fn split_cell_rules() -> Vec<Rule> {
    vec![address_rule(
        3,
        |c: &SplitCell| c.at.clone(),
        r#"{"op":"cell.split","at":"table:1/row:1/cell:0"}"#,
    )]
}

pub(crate) fn insert_table_rules() -> Vec<Rule> {
    vec![
        rule_x(
            "table.insert dimensions must be 1..100",
            |t: &InsertTable| {
                let msg = "table.insert dimensions must be 1..100";
                if bad_count(t.rows) {
                    return Some(fault(msg, "rows"));
                }
                bad_count(t.columns).then(|| fault(msg, "columns"))
            },
            r#"{"op":"table.insert","at":"0000000A","position":"after","rows":0,"columns":2}"#,
        ),
        rule(
            cli::ALIAS_RULE,
            "as",
            |t: &InsertTable| t.alias.as_ref().is_some_and(|a| !cli::valid_alias(a)),
            r#"{"op":"table.insert","at":"0000000A","position":"after","rows":1,"columns":1,"as":"t/1"}"#,
        ),
        rule_x(
            "cells has at most rows rows",
            |t: &InsertTable| {
                let n = t.cells.as_ref()?.len() as i64;
                let rows = t.rows.int();
                if n <= rows {
                    return None;
                }
                let to = if n - rows > 1 {
                    format!(" to row {n}")
                } else {
                    String::new()
                };
                Some(fault(
                    format!(
                        "cells has {n} rows but the table has {rows}: remove cells[{rows}..] (row {}{to})",
                        rows + 1
                    ),
                    "cells",
                ))
            },
            r#"{"op":"table.insert","at":"0000000A","position":"after","rows":1,"columns":1,"cells":[["a"],["b"],["c"]]}"#,
        ),
        rule_x(
            "each row of cells has at most columns cells",
            |t: &InsertTable| {
                let columns = t.columns.int();
                let (i, row) = t
                    .cells
                    .as_ref()?
                    .iter()
                    .enumerate()
                    .find(|(_, row)| row.len() as i64 > columns)?;
                let n = row.len() as i64;
                let to = if n - columns > 1 {
                    format!(" to column {n}")
                } else {
                    String::new()
                };
                Some(fault(
                    format!(
                        "cells[{i}] (row {}) has {n} cells but the table has {columns} columns: remove cells[{i}][{columns}..] (column {}{to})",
                        i + 1,
                        columns + 1
                    ),
                    format!("cells[{i}]"),
                ))
            },
            r#"{"op":"table.insert","at":"0000000A","position":"after","rows":2,"columns":1,"cells":[["a"],["b","c"]]}"#,
        ),
    ]
}
