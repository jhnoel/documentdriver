use crate::*;
use gostd::strings;
use ooxml_tree::Document;
use xlsx_formula::{FormulaCell, Range, RangeKind};

/// Table is one table part (xl/tables/tableN.xml) of a worksheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Table {
    /// Name is table@displayName, the name formulas and table: addresses
    /// use (table@name when displayName is absent).
    pub name: String,
    /// Sheet is the name of the sheet holding it.
    pub sheet: String,
    /// Ref is table@ref, normalised (formula.ParseArea rules); a table
    /// whose ref does not parse is left out with a NotePart note.
    pub ref_: Range,
    /// HeaderRows is table@headerRowCount (default 1); TotalsRows is
    /// table@totalsRowCount (default 0). totalsRowShown does not count.
    pub header_rows: i64,
    pub totals_rows: i64,
    /// Columns are tableColumns/tableColumn@name in order.
    pub columns: Vec<String>,
    /// Style is tableStyleInfo@name ("" for none).
    pub style: String,
}

/// parseTable reads a parsed table part of sheet. It fails when the
/// root is not <table> in a main namespace or its ref does not parse.
pub(crate) fn parse_table(doc: Document, sheet: &str) -> std::result::Result<Table, gostd::Error> {
    let t = xlsx_sml::parse_table(doc.root())?;
    Ok(Table {
        name: t.name,
        sheet: sheet.into(),
        ref_: t.ref_,
        header_rows: t.header_rows,
        totals_rows: t.totals_rows,
        columns: t.columns,
        style: t.style,
    })
}

impl Table {
    /// ColumnRange is the plain range of column col (matched ignoring case)
    /// for table:T/column:C: the column's cells in Ref without the header and
    /// totals rows. found is false when the table has no such column (the
    /// caller's not_found); hasData is false when no row is left (the caller
    /// refuses with invalid_operation: "table Sales has no data rows").
    pub fn column_range(&self, col: &str) -> (Range, bool, bool) {
        let Some(idx) = self
            .columns
            .iter()
            .position(|c| strings::equal_fold(c, col))
        else {
            return (Range::default(), false, false);
        };
        let (r1, c1, r2, _) = self.ref_.bounds();
        let from = r1.wrapping_add(self.header_rows);
        let to = r2.wrapping_sub(self.totals_rows);
        if from > to {
            return (Range::default(), true, false);
        }
        let cn = c1 + idx as i64;
        let r = Range {
            kind: RangeKind::Cells,
            from: FormulaCell {
                row: from,
                col: cn,
                ..FormulaCell::default()
            },
            to: FormulaCell {
                row: to,
                col: cn,
                ..FormulaCell::default()
            },
            single: from == to,
        };
        (r, true, true)
    }
}

impl Book {
    /// Tables returns the tables of sheet sh, in the order of its
    /// relationships of type ctypes.RelTable, each parsed on first use and
    /// cached per sheet part. A table part that is missing or unreadable is
    /// left out with a NotePart note. It does not read the worksheet itself.
    pub fn tables(&self, sh: Option<&SheetInfo>) -> Vec<Table> {
        let Some(sh) = sh.filter(|sh| !sh.part.is_empty()) else {
            return Vec::new();
        };
        if let Some(ts) = self.tables.borrow().get(&sh.part) {
            return ts.clone();
        }
        let out = self.read_tables(sh);
        self.tables
            .borrow_mut()
            .insert(sh.part.clone(), out.clone());
        out
    }

    /// read_tables is Tables without the cache.
    fn read_tables(&self, sh: &SheetInfo) -> Vec<Table> {
        let mut out = Vec::new();
        let note = |part: &str, reason: &str| self.notes.add(xlsx_model::NOTE_PART, part, reason);
        let Ok(rels) = self.pkg.rels(&sh.part) else {
            note(&sh.part, "the sheet's relationships cannot be read");
            return out;
        };
        for r in rels.all() {
            if !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_TABLE) || r.external() {
                continue;
            }
            let Ok(tp) = rels.target_part(&r) else {
                continue;
            };
            if !self.pkg.has(&tp) {
                note(&tp, "the table part is missing");
                continue;
            }
            match self
                .part_tree(&tp)
                .and_then(|doc| parse_table(doc, &sh.name))
            {
                Ok(t) => out.push(t),
                Err(err) => {
                    self.record_limit(&err);
                    note(&tp, "the table part cannot be read");
                }
            }
        }
        out
    }

    /// Table finds a table by name on any worksheet, ignoring case; ok is
    /// false when there is none.
    pub fn table(&self, name: &str) -> Option<Table> {
        self.sheets.iter().find_map(|sh| {
            self.tables(Some(sh))
                .into_iter()
                .find(|t| strings::equal_fold(&t.name, name))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures_test::{XMLNS, table};

    #[test]
    fn parse() {
        let parse = |xml: String| parse_table(ooxml_tree::parse_string(xml.leak())?, "S");
        let tb = parse(table("Sales", "B2:D10", &["Region", "Q1", "Q 2"])).unwrap();
        assert_eq!(
            (
                tb.name.as_str(),
                tb.sheet.as_str(),
                tb.ref_.string().as_str()
            ),
            ("Sales", "S", "B2:D10")
        );
        assert_eq!(
            (tb.header_rows, tb.totals_rows, tb.columns.len()),
            (1, 0, 3)
        );
        for (col, want) in [("Region", "B3:B10"), ("q 2", "D3:D10")] {
            let (r, found, has_data) = tb.column_range(col);
            assert_eq!(
                (r.string().as_str(), found, has_data),
                (want, true, true),
                "{col}"
            );
        }
        assert!(!tb.column_range("Nope").1);
        let header_only = parse(format!(
            r#"<table {XMLNS} name="n" displayName="Disp" ref="A1:A1" headerRowCount="1"><tableColumns><tableColumn name="c"/></tableColumns></table>"#
        ))
        .unwrap();
        assert_eq!(header_only.name, "Disp");
        let (_, found, has_data) = header_only.column_range("c");
        assert!(found && !has_data, "a header-only table has no data rows");
        assert!(
            parse(format!(r#"<table {XMLNS} name="n" ref="bad"/>"#)).is_err(),
            "bad ref accepted"
        );
    }
}
