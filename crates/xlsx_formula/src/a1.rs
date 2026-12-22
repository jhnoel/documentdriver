use crate::*;
use gostd::strings;
use std::fmt::Write;

/// Grid limits of a worksheet (ECMA-376 Part 1 §18.3.1.73 and the
/// ST_CellRef range: rows 1 to 1,048,576, columns A to XFD).
pub const MAX_ROWS: i64 = 1048576;

pub const MAX_COLS: i64 = 16384;

/// Cell is one A1 cell reference. Row and Col are 1-based; RowAbs and
/// ColAbs are the "$" flags.
///
/// (Go: `Cell`)
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaCell {
    pub row: i64,
    pub col: i64,
    pub row_abs: bool,
    pub col_abs: bool,
}

impl FormulaCell {
    /// String writes the cell in A1 form with its "$" flags.
    pub fn string(self) -> String {
        let mut b = String::new();
        self.write(&mut b);
        b
    }

    /// write appends the cell in A1 form with its "$" flags to b.
    pub(crate) fn write(self, b: &mut String) {
        write_col(b, self);
        write_row(b, self);
    }
}

/// RangeKind says which coordinates a Range carries.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum RangeKind {
    /// Cells is a cell or a rectangle of cells (A1, A1:B2).
    #[default]
    Cells = 0,
    /// Rows is a run of whole rows (1:3); its Col fields are unused.
    Rows = 1,
    /// Cols is a run of whole columns (A:C); its Row fields are unused.
    Cols = 2,
}

/// Range is an A1 range: a cell, an area, whole rows or whole columns.
/// From and To are as written (a reversed area such as B2:A1 is kept
/// reversed); Single marks a lone cell written without ":".
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Range {
    pub kind: RangeKind,
    pub from: FormulaCell,
    pub to: FormulaCell,
    pub single: bool,
}

impl Range {
    /// String writes the range in A1 form, a lone cell without ":".
    pub fn string(self) -> String {
        let mut b = String::new();
        self.write(&mut b);
        b
    }

    /// write appends the range in A1 form to b, a lone cell without ":".
    pub(crate) fn write(self, b: &mut String) {
        match self.kind {
            RangeKind::Rows => {
                write_row(b, self.from);
                b.push(':');
                write_row(b, self.to);
            }
            RangeKind::Cols => {
                write_col(b, self.from);
                b.push(':');
                write_col(b, self.to);
            }
            RangeKind::Cells => {
                self.from.write(b);
                if !self.single {
                    b.push(':');
                    self.to.write(b);
                }
            }
        }
    }
}

/// writeRow appends the row number in A1 form to b, with "$" when absolute.
pub(crate) fn write_row(b: &mut String, c: FormulaCell) {
    if c.row_abs {
        b.push('$');
    }
    let _ = write!(b, "{}", c.row);
}

/// writeCol appends the column name in A1 form to b, with "$" when absolute.
pub(crate) fn write_col(b: &mut String, c: FormulaCell) {
    if c.col_abs {
        b.push('$');
    }
    append_column_name(b, c.col);
}

impl Range {
    /// Bounds returns the rows and columns the range covers, smallest first;
    /// a Rows range covers every column and a Cols range every row.
    pub fn bounds(self) -> (i64, i64, i64, i64) {
        let (r1, r2) = order(self.from.row, self.to.row);
        let (c1, c2) = order(self.from.col, self.to.col);
        match self.kind {
            RangeKind::Rows => (r1, 1, r2, MAX_COLS),
            RangeKind::Cols => (1, c1, MAX_ROWS, c2),
            RangeKind::Cells => (r1, c1, r2, c2),
        }
    }

    /// Contains reports whether the cell at row, col is inside the range.
    pub fn contains(self, row: i64, col: i64) -> bool {
        let (r1, c1, r2, c2) = self.bounds();
        row >= r1 && row <= r2 && col >= c1 && col <= c2
    }
}

/// order returns a and b smallest first.
pub(crate) fn order(a: i64, b: i64) -> (i64, i64) {
    if a > b { (b, a) } else { (a, b) }
}

/// ColumnName is the letters of 1-based column n (1 is A, 16384 is XFD).
/// It returns "" for n below 1.
pub fn column_name(n: i64) -> String {
    let mut b = String::new();
    append_column_name(&mut b, n);
    b
}

/// ColumnIndex is the 1-based column of letters such as "A" or "xfd"; ok is
/// false when s is not one to three letters or is past XFD.
pub fn column_index(s: &str) -> Option<i64> {
    if s.is_empty() || s.len() > 3 {
        return None;
    }
    let mut n = 0;
    for c in s.bytes() {
        if !is_ascii_letter(c) {
            return None;
        }
        n = n * 26 + i64::from((c | 0x20) - b'a') + 1;
    }
    (n <= MAX_COLS).then_some(n)
}

/// scanCol reads "$"? letters{1,3} at s[i:], returning the column, its flag
/// and the end. It does not check bounds beyond three letters.
pub(crate) fn scan_col(s: &str, i: i64) -> Option<(i64, bool, i64)> {
    let b = s.as_bytes();
    let mut i = i as usize;
    let abs = b.get(i) == Some(&b'$');
    if abs {
        i += 1;
    }
    let mut j = i;
    while j < b.len() && j - i < 4 && is_ascii_letter(b[j]) {
        j += 1;
    }
    if j == i || j - i > 3 {
        return None;
    }
    let col = column_index(&s[i..j])?;
    Some((col, abs, j as i64))
}

/// scanRow reads "$"? digits at s[i:], returning the row, its flag and the
/// end; ok is false for no digits or a row outside 1 to MaxRows.
pub(crate) fn scan_row(s: &str, i: i64) -> Option<(i64, bool, i64)> {
    let b = s.as_bytes();
    let mut i = i as usize;
    let abs = b.get(i) == Some(&b'$');
    if abs {
        i += 1;
    }
    let mut j = i;
    let mut row = 0;
    while j < b.len() && is_digit(b[j]) {
        if j - i > 7 {
            return None;
        }
        row = row * 10 + i64::from(b[j] - b'0');
        j += 1;
    }
    if j == i || !(1..=MAX_ROWS).contains(&row) {
        return None;
    }
    Some((row, abs, j as i64))
}

/// scanCell reads one A1 cell at s[i:] and returns its end.
pub(crate) fn scan_cell(s: &str, i: i64) -> Option<(FormulaCell, i64)> {
    let (col, col_abs, j) = scan_col(s, i)?;
    let (row, row_abs, k) = scan_row(s, j)?;
    Some((
        FormulaCell {
            row,
            col,
            row_abs,
            col_abs,
        },
        k,
    ))
}

/// scanRange reads the longest range at s[i:]: an area, a cell, whole
/// columns or whole rows. It does not look at what follows.
pub(crate) fn scan_range(s: &str, i: i64) -> Option<(Range, i64)> {
    let colon = |j: i64| s.as_bytes().get(j as usize) == Some(&b':');
    if let Some((c, j)) = scan_cell(s, i) {
        if colon(j)
            && let Some((d, k)) = scan_cell(s, j + 1)
        {
            return Some((
                Range {
                    kind: RangeKind::Cells,
                    from: c,
                    to: d,
                    single: false,
                },
                k,
            ));
        }
        return Some((
            Range {
                kind: RangeKind::Cells,
                from: c,
                to: c,
                single: true,
            },
            j,
        ));
    }
    if let Some((col, col_abs, j)) = scan_col(s, i)
        && colon(j)
        && let Some((to, to_abs, k)) = scan_col(s, j + 1)
    {
        let from = FormulaCell {
            col,
            col_abs,
            ..Default::default()
        };
        let to = FormulaCell {
            col: to,
            col_abs: to_abs,
            ..Default::default()
        };
        return Some((
            Range {
                kind: RangeKind::Cols,
                from,
                to,
                single: false,
            },
            k,
        ));
    }
    if let Some((row, row_abs, j)) = scan_row(s, i)
        && colon(j)
        && let Some((to, to_abs, k)) = scan_row(s, j + 1)
    {
        let from = FormulaCell {
            row,
            row_abs,
            ..Default::default()
        };
        let to = FormulaCell {
            row: to,
            row_abs: to_abs,
            ..Default::default()
        };
        return Some((
            Range {
                kind: RangeKind::Rows,
                from,
                to,
                single: false,
            },
            k,
        ));
    }
    None
}

/// ParseCell parses one A1 cell such as "B2" or "$B$2" (letters in either
/// case).
pub fn parse_cell(s: &str) -> Option<FormulaCell> {
    let (c, end) = scan_cell(s, 0)?;
    (end as usize == s.len()).then_some(c)
}

/// ParseRange parses an A1 range: "A1", "A1:B2", "A:C", "1:3", each part
/// with optional "$" flags.
pub fn parse_range(s: &str) -> Option<Range> {
    let (r, end) = scan_range(s, 0)?;
    (end as usize == s.len()).then_some(r)
}

/// ParseSqref parses a space-separated list of ranges (ST_Sqref), as in a
/// mergeCell, conditional formatting or data validation sqref. Runs of
/// spaces between ranges are accepted; an empty list is not.
pub fn parse_sqref(s: &str) -> Option<Vec<Range>> {
    let out = strings::fields_seq(s)
        .map(parse_range)
        .collect::<Option<Vec<_>>>()?;
    (!out.is_empty()).then_some(out)
}

/// LooksLikeCellRef reports whether s, ignoring case, reads as a cell
/// reference in A1 form ("A1", "xfd1048576", with or without "$") or R1C1
/// form ("R", "C", "RC", "R1", "C2", "R1C1", "R[-1]C[2]"). A sheet or
/// defined name that looks like one cannot be written bare.
pub fn looks_like_cell_ref(s: &str) -> bool {
    parse_cell(s).is_some() || looks_like_r1_c1(s)
}

/// looksLikeR1C1 matches R<part>?C<part>? with at least one of R and C,
/// where a part is digits or a bracketed signed offset, ignoring case.
pub(crate) fn looks_like_r1_c1(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    let mut seen = false;
    for letter in *b"rc" {
        if b.get(i as usize).is_some_and(|c| c | 0x20 == letter) {
            seen = true;
            i = r1c1_part(s, i + 1);
            if i < 0 {
                return false;
            }
        }
    }
    seen && i as usize == b.len()
}

/// r1c1Part skips digits or "[" signed digits "]" at s[i:]; -1 means a
/// malformed bracket.
pub(crate) fn r1c1_part(s: &str, i: i64) -> i64 {
    let b = s.as_bytes();
    let mut i = i as usize;
    if b.get(i) == Some(&b'[') {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'-' | b'+')) {
            j += 1;
        }
        let mut k = j;
        while k < b.len() && is_digit(b[k]) {
            k += 1;
        }
        if k == j || b.get(k) != Some(&b']') {
            return -1;
        }
        return k as i64 + 1;
    }
    while i < b.len() && is_digit(b[i]) {
        i += 1;
    }
    i as i64
}

/// isASCIILetter reports whether c is an ASCII letter.
pub(crate) fn is_ascii_letter(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

/// isDigit reports whether c is an ASCII digit.
pub(crate) fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cell(row: i64, col: i64, abs: bool) -> FormulaCell {
        FormulaCell {
            row,
            col,
            row_abs: abs,
            col_abs: abs,
        }
    }

    #[test]
    fn parses_cells() {
        for (s, want) in [
            ("A1", cell(1, 1, false)),
            ("$B$2", cell(2, 2, true)),
            ("xfd1048576", cell(MAX_ROWS, MAX_COLS, false)),
        ] {
            assert_eq!(parse_cell(s), Some(want), "{s:?}");
        }
        for s in ["XFE1", "A1048577", "A0", "ABCD1", "A", "1", "A1 ", ""] {
            assert_eq!(parse_cell(s), None, "{s:?}");
        }
    }

    #[test]
    fn ranges_round_trip() {
        for s in [
            "A1",
            "A1:B2",
            "$A$1:$B$2",
            "A:C",
            "$A:$C",
            "1:3",
            "$1:$3",
            "B2:A1",
            "XFD1048576",
        ] {
            assert_eq!(parse_range(s).map(|r| r.string()).as_deref(), Some(s));
        }
        for s in ["A1:", ":A1", "A1:B", "A:1", "0:1", "A1:B2:C3", "Sheet1!A1"] {
            assert_eq!(parse_range(s), None, "{s:?}");
        }
    }

    #[test]
    fn parses_sqref() {
        let rs = parse_sqref("A1:B2  D4 E:E").unwrap();
        assert_eq!(rs.len(), 3);
        assert_eq!(rs[2].kind, RangeKind::Cols);
        for s in ["", " ", "A1 B"] {
            assert_eq!(parse_sqref(s), None, "{s:?}");
        }
    }

    #[test]
    fn names_columns() {
        for (n, s) in [
            (1, "A"),
            (26, "Z"),
            (27, "AA"),
            (702, "ZZ"),
            (703, "AAA"),
            (MAX_COLS, "XFD"),
        ] {
            assert_eq!(column_name(n), s);
            assert_eq!(column_index(s), Some(n));
        }
        assert_eq!(column_name(0), "");
    }

    #[test]
    fn sees_cell_like_names() {
        for s in [
            "A1",
            "$A$1",
            "xfd1",
            "R",
            "c",
            "RC",
            "R1C1",
            "R[-1]C[2]",
            "r12",
            "C3",
        ] {
            assert!(looks_like_cell_ref(s), "{s:?}");
        }
        for s in ["XFE1", "Sheet1", "Rate", "RC1x", "R[1", "", "Total"] {
            assert!(!looks_like_cell_ref(s), "{s:?}");
        }
    }
}
