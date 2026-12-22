use crate::*;
use xlsx_formula::FormulaCell;

/// Freeze derives the frozen-pane cell of h's first sheetView: the
/// first cell that scrolls, so that the rows above it and the columns
/// left of it stay in view (Excel's View > Freeze Panes at that cell).
/// On each axis that has a split it is the view's top-left cell
/// (topLeftCell, A1 when absent) moved xSplit columns right or ySplit
/// rows down; an axis without one starts at column A or row 1. The pane
/// must be frozen or frozenSplit; a frozen pane stores whole column and
/// row counts. The pane's own topLeftCell is where the lower pane is
/// scrolled and plays no part. frozen is false when there is no such pane, or both counts
/// are 0. ok is false when the pane is frozen but its numbers or the
/// view's top-left cell do not parse, or the cell falls outside the
/// grid: the fact cannot be derived.
pub fn freeze(h: &HeadInfo) -> (FormulaCell, bool, bool) {
    if !h.pane || h.pane_state != "frozen" && h.pane_state != "frozenSplit" {
        return (FormulaCell::default(), false, true);
    }
    let mut base = FormulaCell {
        row: 1,
        col: 1,
        ..Default::default()
    };
    if !h.view_top_left.is_empty() {
        match xlsx_formula::parse_cell(&h.view_top_left) {
            None => return (FormulaCell::default(), true, false),
            Some(c) => (base.row, base.col) = (c.row, c.col),
        }
    }
    let (Some(x), Some(y)) = (split_count(&h.x_split), split_count(&h.y_split)) else {
        return (FormulaCell::default(), true, false);
    };
    if x == 0 && y == 0 {
        return (FormulaCell::default(), false, true);
    }
    // An axis with no split freezes nothing: its start is where the
    // view is scrolled, not a frozen edge (libreoffice tdf152037.xlsx:
    // topLeftCell B1, ySplit 10 is rows 1 to 10 frozen, A11).
    let mut c = FormulaCell {
        row: 1,
        col: 1,
        ..Default::default()
    };
    if y > 0 {
        c.row = base.row + y;
    }
    if x > 0 {
        c.col = base.col + x;
    }
    if c.row > xlsx_formula::MAX_ROWS || c.col > xlsx_formula::MAX_COLS {
        return (FormulaCell::default(), true, false);
    }
    (c, true, true)
}

/// splitCount parses a frozen pane's xSplit or ySplit: a whole,
/// non-negative count ("" is 0, the schema default).
pub(crate) fn split_count(s: &str) -> Option<i64> {
    if s.is_empty() {
        return Some(0);
    }
    let f = gostd::strconv::parse_float(s, 64).ok()?;
    if f < 0.0 || f != f.trunc() || f > xlsx_formula::MAX_ROWS as f64 {
        return None;
    }
    Some(f as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freeze_cells() {
        for (name, h, want, frozen, ok) in [
            (
                "no pane",
                HeadInfo {
                    view: true,
                    ..Default::default()
                },
                "",
                false,
                true,
            ),
            (
                "split, not frozen",
                HeadInfo {
                    view: true,
                    pane: true,
                    x_split: "2000".to_string(),
                    y_split: "600".to_string(),
                    ..Default::default()
                },
                "",
                false,
                true,
            ),
            (
                "top row, scrolled pane",
                HeadInfo {
                    view: true,
                    pane: true,
                    y_split: "1".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "A2",
                true,
                true,
            ),
            (
                "both",
                HeadInfo {
                    view: true,
                    view_top_left: "A1".to_string(),
                    pane: true,
                    x_split: "5".to_string(),
                    y_split: "10".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "F11",
                true,
                true,
            ),
            (
                "rows only, view scrolled right",
                HeadInfo {
                    view: true,
                    view_top_left: "B1".to_string(),
                    pane: true,
                    y_split: "10".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "A11",
                true,
                true,
            ),
            (
                "columns only, view scrolled down",
                HeadInfo {
                    view: true,
                    view_top_left: "A40".to_string(),
                    pane: true,
                    x_split: "2".to_string(),
                    pane_state: "frozenSplit".to_string(),
                    ..Default::default()
                },
                "C1",
                true,
                true,
            ),
            (
                "both, view scrolled",
                HeadInfo {
                    view: true,
                    view_top_left: "C5".to_string(),
                    pane: true,
                    x_split: "1".to_string(),
                    y_split: "2".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "D7",
                true,
                true,
            ),
            (
                "zero splits",
                HeadInfo {
                    view: true,
                    pane: true,
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "",
                false,
                true,
            ),
            (
                "fractional split",
                HeadInfo {
                    view: true,
                    pane: true,
                    y_split: "1.5".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "",
                true,
                false,
            ),
            (
                "bad top-left",
                HeadInfo {
                    view: true,
                    view_top_left: "1A".to_string(),
                    pane: true,
                    y_split: "1".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "",
                true,
                false,
            ),
            (
                "past the grid",
                HeadInfo {
                    view: true,
                    pane: true,
                    y_split: "1048576".to_string(),
                    pane_state: "frozen".to_string(),
                    ..Default::default()
                },
                "",
                true,
                false,
            ),
        ] {
            let (cell, got_frozen, got_ok) = freeze(&h);
            let got = if got_frozen && got_ok {
                cell.string()
            } else {
                String::new()
            };
            assert_eq!(
                (got.as_str(), got_frozen, got_ok),
                (want, frozen, ok),
                "{name}"
            );
        }
    }

    #[test]
    fn split_counts() {
        for (s, want) in [
            ("", Some(0)),
            ("0", Some(0)),
            ("1e1", Some(10)),
            ("1048576", Some(1048576)),
            ("1048577", None),
            ("-1", None),
            ("1.5", None),
            ("NaN", None),
            ("Inf", None),
            ("x", None),
        ] {
            assert_eq!(split_count(s), want, "{s}");
        }
    }
}
