use crate::*;
use gostd::strings;
use std::mem::swap;

/// ParseArea parses an A1 cell or area such as "B2:D10" or "c5:a1" (no
/// whole rows or columns; spaces around it are trimmed) and normalises
/// it: From top-left, To bottom-right, no "$" flags, Single when it is
/// one cell (A1:A1 included). It reports false for anything ParseRange
/// refuses and for row or column ranges.
pub fn parse_area(s: &str) -> Option<Range> {
    let r = parse_range(strings::trim_space(s))?;
    if r.kind != RangeKind::Cells {
        return None;
    }
    let (r1, c1, r2, c2) = r.bounds();
    Some(Range {
        kind: RangeKind::Cells,
        from: FormulaCell {
            row: r1,
            col: c1,
            ..Default::default()
        },
        to: FormulaCell {
            row: r2,
            col: c2,
            ..Default::default()
        },
        single: r1 == r2 && c1 == c2,
    })
}

impl Range {
    /// Normalized returns r without "$" flags, From at the top-left and To at
    /// the bottom-right (for whole rows, the lower row first; for whole
    /// columns, the left one). A Single cell is returned as it is, flags
    /// cleared; Single is never set or cleared.
    pub fn normalized(self) -> Range {
        let mut r = self;
        (r.from.row_abs, r.from.col_abs) = (false, false);
        (r.to.row_abs, r.to.col_abs) = (false, false);
        let (rows, cols) = match r.kind {
            RangeKind::Rows => (true, false),
            RangeKind::Cols => (false, true),
            RangeKind::Cells => (!r.single, !r.single),
        };
        if rows && r.from.row > r.to.row {
            swap(&mut r.from.row, &mut r.to.row);
        }
        if cols && r.from.col > r.to.col {
            swap(&mut r.from.col, &mut r.to.col);
        }
        r
    }
}

/// AppendColumnName appends the letters of 1-based column n to b (1 is
/// A, 16384 is XFD); nothing for n below 1. It does not allocate beyond
/// b's growth. ColumnName is its string
/// form.
pub fn append_column_name(b: &mut String, n: i64) {
    // 14 letters hold any i64.
    let mut tmp = ['A'; 14];
    let mut i = tmp.len();
    let mut n = n;
    while n > 0 {
        n -= 1;
        i -= 1;
        tmp[i] = char::from(b'A' + (n % 26) as u8);
        n /= 26;
    }
    b.extend(&tmp[i..]);
}

/// QuoteSheet returns sheet name as a reference prefix writes it, without
/// the "!": bare when NeedsQuote is false, else in single quotes with each
/// quote doubled: "Q1 Budget" becomes 'Q1 Budget', and a name holding a
/// quote gets it twice inside the quotes.
pub fn quote_sheet(name: &str) -> String {
    if needs_quote(name) {
        return format!("'{}'", name.replace('\'', "''"));
    }
    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_areas() {
        for (s, want) in [(" b2:$A$1 ", "A1:B2"), ("A1:A1", "A1"), ("C4", "C4")] {
            assert_eq!(parse_area(s).unwrap().string(), want);
        }
        for s in ["A:C", "1:3", "bad"] {
            assert_eq!(parse_area(s), None, "{s:?}");
        }
        for (s, want) in [
            ("$3:$1", "1:3"),
            ("$C:$A", "A:C"),
            ("$B$2:$A$1", "A1:B2"),
            ("$A$1:$A$1", "A1:A1"),
        ] {
            assert_eq!(parse_range(s).unwrap().normalized().string(), want);
        }
    }

    #[test]
    fn appends_column_names() {
        for (n, want) in [
            (0, ""),
            (1, "A"),
            (26, "Z"),
            (27, "AA"),
            (52, "AZ"),
            (53, "BA"),
            (703, "AAA"),
            (16384, "XFD"),
        ] {
            let mut b = "x".to_string();
            append_column_name(&mut b, n);
            assert_eq!(b, format!("x{want}"));
        }
        for n in 1..=MAX_COLS {
            assert_eq!(column_index(&column_name(n)), Some(n));
        }
        append_column_name(&mut String::new(), i64::MAX);
    }

    #[test]
    fn quotes_sheets() {
        for name in ["Budget", "Q1 Budget", "Bob's", "A1", ""] {
            assert_eq!(quote_sheet(name) + "!", sheet_prefix(name, ""));
        }
    }
}
