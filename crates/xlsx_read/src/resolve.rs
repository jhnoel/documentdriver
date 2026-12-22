use crate::*;
use gostd::Result;
use gostd::strings::equal_fold;
use xlsx_formula::{FormulaCell, Kind, Range, RangeKind};

/// target is what a cell read reads: a worksheet and a rectangle.
#[derive(Clone, Default)]
pub(crate) struct Target<'a> {
    pub(crate) sheet: Option<&'a SheetInfo>,
    /// path is the flag the target came from ("--range" or "--sheet"),
    /// for unreadable_target.
    pub(crate) path: &'static str,
    /// whole says the rectangle is the sheet's used range, known only
    /// after the scan (--sheet alone, or --range sheet:S).
    pub(crate) whole: bool,
    /// kind is the requested range's kind: formula.Cells, Rows or Cols;
    /// it decides how Range and Truncated.Next are written.
    pub(crate) kind: RangeKind,
    /// r1, c1, r2, c2 is the rectangle, inside the grid (a Rows range has
    /// c1 = 1, c2 = MaxCols; a Cols range r1 = 1, r2 = MaxRows). Unset
    /// when whole.
    pub(crate) r1: i64,
    pub(crate) c1: i64,
    pub(crate) r2: i64,
    pub(crate) c2: i64,
}

impl Book {
    /// resolve maps a cell read's --range and --sheet to a target.
    ///
    ///   - --sheet S alone, or --range sheet:S: the worksheet named S
    ///     (Book.Sheet), whole.
    ///   - --range R (model.ParseRef):
    ///   - RefRange: its sheet and range.
    ///   - RefName: the defined name (matched ignoring case; a sheet-scoped
    ///     name with that scope, else none: name:Local does not find a
    ///     sheet-scoped name). Its stored text must be exactly one Ref token
    ///     of formula.Lex, possibly padded with Space tokens, with a one-sheet
    ///     prefix (no workbook, no 3-D span) and a cell, area, rows or cols
    ///     body ("$" flags dropped); anything else (a constant, a formula, a
    ///     union, #REF!) is invalid_operation "name X does not refer to one
    ///     plain range". The sheet must exist (else not_found for the sheet).
    ///   - RefTable: the table's Ref (Book.Table).
    ///   - RefTableColumn: Table.ColumnRange.
    ///   - Both flags: the range's sheet must be the --sheet sheet (ignoring
    ///     case), else invalid_operation at --range ("the range is on
    ///     sheet X, not Y").
    ///   - Neither: not called (the summary runs instead).
    ///
    /// The target sheet must be a Worksheet: a chartsheet, dialogsheet or
    /// macrosheet is not an error but an empty read with a NoteSheetKind note
    /// (brief: "reading their cells is a note"); resolve returns it with
    /// whole set and the caller skips the scan. A MissingSheet is
    /// unreadable_target.
    ///
    /// Errors: invalid_operation for a malformed address (badAddress) or an
    /// unresolvable name; not_found for an unknown sheet, name, table or
    /// column; as listed in doc.go.
    pub(crate) fn resolve(&self, range_flag: &str, sheet_flag: &str) -> Result<Target<'_>> {
        let refuse = |message: String| {
            Err(cli::Error::new(cli::CODE_INVALID_OPERATION, "--range", message).into())
        };
        let mut requested = None;
        if !sheet_flag.is_empty() {
            let name =
                xlsx_model::parse_sheet(sheet_flag).map_err(|err| bad_address("--sheet", &err))?;
            let sheet = self.sheet(&name);
            if sheet.is_none() {
                return Err(not_found("--sheet", &format!("sheet {name}")));
            }
            requested = sheet;
        }
        let mut t = Target {
            path: "--range",
            ..Target::default()
        };
        if range_flag.is_empty() {
            (t.sheet, t.whole, t.path) = (requested, true, "--sheet");
        } else {
            let ref_ =
                xlsx_model::parse_ref(range_flag).map_err(|err| bad_address("--range", &err))?;
            let (mut name, mut r) = (ref_.sheet.clone(), ref_.range);
            match ref_.kind {
                xlsx_model::REF_SHEET => t.whole = true,
                xlsx_model::REF_NAME => {
                    let found = self.names.iter().find(|n| {
                        if !equal_fold(&n.name, &ref_.name) {
                            return false;
                        }
                        if ref_.sheet.is_empty() {
                            return n.local == -1;
                        }
                        let scope = usize::try_from(n.local)
                            .ok()
                            .and_then(|i| self.sheets.get(i));
                        scope.is_some_and(|sh| equal_fold(&sh.name, &ref_.sheet))
                    });
                    let Some(n) = found else {
                        return Err(not_found("--range", &format!("name {}", ref_.name)));
                    };
                    let Some(plain) = name_range(&n.text) else {
                        return refuse(format!(
                            "name {} does not refer to one plain range",
                            ref_.name
                        ));
                    };
                    (name, r) = plain;
                }
                xlsx_model::REF_TABLE | xlsx_model::REF_TABLE_COLUMN => {
                    let Some(table) = self.table(&ref_.name) else {
                        return Err(not_found("--range", &format!("table {}", ref_.name)));
                    };
                    r = table.ref_;
                    if ref_.kind == xlsx_model::REF_TABLE_COLUMN {
                        let (column, found, has) = table.column_range(&ref_.column);
                        if !found {
                            return Err(not_found("--range", &format!("column {}", ref_.column)));
                        }
                        if !has {
                            return refuse(format!("table {} has no data rows", ref_.name));
                        }
                        r = column;
                    }
                    name = table.sheet;
                }
                _ => {}
            }
            let Some(sheet) = self.sheet(&name) else {
                return Err(not_found("--range", &format!("sheet {name}")));
            };
            if let Some(requested) = requested
                && !std::ptr::eq(requested, sheet)
            {
                return refuse(format!(
                    "the range is on sheet {}, not {}",
                    sheet.name, requested.name
                ));
            }
            t.sheet = Some(sheet);
            if !t.whole {
                t.kind = r.kind;
                (t.r1, t.c1, t.r2, t.c2) = r.bounds();
            }
        }
        let Some(sheet) = t.sheet else {
            return Err(bad_address(t.path, &gostd::errorf!("no sheet specified")));
        };
        if sheet.kind == SheetKind::MissingSheet {
            return Err(unreadable(t.path, &sheet.name, None));
        }
        if sheet.kind != SheetKind::Worksheet {
            t.whole = true;
        }
        Ok(t)
    }
}

/// nameRange is the plain range a defined name's stored text refers to,
/// or ok false (the resolve rules for RefName).
pub(crate) fn name_range(text: &str) -> Option<(String, Range)> {
    let toks = xlsx_formula::lex(text);
    let mut toks = toks.iter().filter(|tok| tok.kind != Kind::Space);
    let ref_ = toks
        .next()
        .filter(|tok| tok.kind == Kind::Ref && !tok.text.is_empty())?;
    if toks.next().is_some() {
        return None;
    }
    let (p, body) = xlsx_formula::split_qualified(&ref_.text)?;
    if !p.has_sheet() || p.has_book || p.three_d() {
        return None;
    }
    let (mut r, is_err) = xlsx_formula::parse_ref_body(&body)?;
    if is_err {
        return None;
    }
    let (r1, c1, r2, c2) = r.bounds();
    (r.from, r.to) = match r.kind {
        RangeKind::Rows => (
            FormulaCell {
                row: r1,
                ..Default::default()
            },
            FormulaCell {
                row: r2,
                ..Default::default()
            },
        ),
        RangeKind::Cols => (
            FormulaCell {
                col: c1,
                ..Default::default()
            },
            FormulaCell {
                col: c2,
                ..Default::default()
            },
        ),
        RangeKind::Cells => (
            FormulaCell {
                row: r1,
                col: c1,
                ..Default::default()
            },
            FormulaCell {
                row: r2,
                col: c2,
                ..Default::default()
            },
        ),
    };
    Some((p.first, r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_ranges() {
        for (text, want) in [
            ("Budget!$B$2", "Budget|B2"),
            ("Budget!$B$2:$C$3", "Budget|B2:C3"),
            (" Budget!B2 ", "Budget|B2"),
            ("'Q1 Budget'!$A:$A", "Q1 Budget|A:A"),
            ("Budget!$2:$3", "Budget|2:3"),
            ("'Bob''s'!A1", "Bob's|A1"),
            ("0.5", ""),
            ("Budget!$A$1,Budget!B", ""),
            ("Budget!#REF!", ""),
            ("[1]Budget!A1", ""),
            ("Jan:Mar!A1", ""),
            ("A1", ""),
            ("SUM(Budget!A1)", ""),
            ("OFFSET(Budget!A1,1,1)", ""),
            ("Budget!A1 Budget!A1:B2", ""),
            ("", ""),
        ] {
            let got = name_range(text)
                .map(|(sheet, r)| format!("{sheet}|{}", r.string()))
                .unwrap_or_default();
            assert_eq!(got, want, "name_range({text:?})");
        }
    }
}
