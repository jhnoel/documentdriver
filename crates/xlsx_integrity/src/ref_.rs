/// Excel's limits, as findings (not opc.Limits).
pub(crate) const MAX_ROWS: i64 = 1048576;

pub(crate) const MAX_COLS: i64 = 16384;

pub(crate) const MAX_CELL_CHARS: i64 = 32767;

pub(crate) const MAX_FORMULA_LEN: i64 = 8192;

pub(crate) const MAX_SHEET_NAME: i64 = 31;

pub(crate) const MAX_DEFINED_NAME: i64 = 255;

/// parseCell reads an A1 cell reference (no sheet, no $) into its 1-based
/// column and row. The values may exceed Excel's limits; ok is false only
/// when s is not letters followed by digits, or is absurdly long.
///
/// It is not formula.ParseCell, which refuses a column past XFD or a row
/// past 1,048,576: a cell there must still be read, so an out-of-range
/// column is a LimitColumn finding and a mismatched row is
/// WorksheetCellRow, not a malformed reference.
pub(crate) fn parse_cell(s: &str) -> Option<(i64, i64)> {
    let i = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    if i == 0 || i > 4 {
        return None;
    }
    let col = s.bytes().take(i).fold(0, |col, c| {
        col * 26 + i64::from(c.to_ascii_uppercase() - b'A') + 1
    });
    match xlsx_sml::parse_index(&s[i..]) {
        None | Some(0) => None,
        Some(row) => Some((col, row)),
    }
}

/// rect is a range's corners, 1-based and inclusive.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Rect {
    pub(crate) c1: i64,
    pub(crate) r1: i64,
    pub(crate) c2: i64,
    pub(crate) r2: i64,
}

/// parseRange reads "A1" or "A1:B2" (corners in any order are normalised)
/// into a rect.
///
/// It is not formula.ParseRange: that parser refuses a column past XFD or
/// a row past 1,048,576. A range whose corners exceed the grid still has
/// to be read here — a merge, array or table ref then fails its own
/// inLimits check, and a dimension names it without a finding — so the
/// corners must come through beyond the limits.
pub(crate) fn parse_range(s: &str) -> Option<Rect> {
    let (a, b) = match s.split_once(':') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let (c1, r1) = parse_cell(a)?;
    let (c2, r2) = match b {
        Some(b) => parse_cell(b)?,
        None => (c1, r1),
    };
    Some(Rect {
        c1: c1.min(c2),
        r1: r1.min(r2),
        c2: c1.max(c2),
        r2: r1.max(r2),
    })
}

impl Rect {
    /// inLimits reports whether the rect's far corner is within Excel's grid limits.
    pub(crate) fn in_limits(self) -> bool {
        self.c2 <= MAX_COLS && self.r2 <= MAX_ROWS
    }

    /// overlaps reports whether the rect and o share at least one cell.
    pub(crate) fn overlaps(self, o: Rect) -> bool {
        self.c1 <= o.c2 && o.c1 <= self.c2 && self.r1 <= o.r2 && o.r1 <= self.r2
    }

    /// contains reports whether the cell at column col and row row is in the rect.
    pub(crate) fn contains(self, col: i64, row: i64) -> bool {
        col >= self.c1 && col <= self.c2 && row >= self.r1 && row <= self.r2
    }
}

/// cellName is the A1 name of a cell.
pub(crate) fn cell_name(col: i64, row: i64) -> String {
    xlsx_formula::column_name(col) + &row.to_string()
}
