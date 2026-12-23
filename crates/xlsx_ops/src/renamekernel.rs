use crate::*;
use gostd::{Error, Result};
use std::cell::RefCell;
use std::rc::Rc;

/// FormulaRename is one formula cell to rewrite for a sheet rename.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaRename {
    pub row: i64,
    pub col: i64,
    pub text: String,
}

/// RenameInSheet returns the formula rewrites a worksheet (src its whole
/// text) needs when sheet old becomes name: formula.Rename of every <f>
/// text that changes; an *InvalidFormula (At the cell) for a formula
/// RenameChecked refuses. A byte prefilter for old (nameInBytes) returns
/// nothing at once when the sheet cannot mention it. Only cell formulas;
/// the glue does defined names, CF and DV formulas, and hyperlink
/// locations with RenameText.
pub fn rename_in_sheet(src: &str, old: &str, name: &str) -> Result<Vec<FormulaRename>> {
    if !src.contains('&') && !name_in_bytes(src, old) {
        return Ok(Vec::new());
    }
    let edits = RefCell::new(Vec::new());
    let row = |row: &xlsx_sheet::Row| -> Result<()> {
        for cell in &row.cells {
            if !cell.f.present || cell.f.text.is_empty() {
                continue;
            }
            let Some(text) = rename_checked(&cell.f.text, old, name) else {
                let at = xlsx_formula::FormulaCell {
                    row: cell.row,
                    col: cell.col,
                    ..Default::default()
                };
                return Err(Error::of(InvalidFormula { at: at.string() }));
            };
            if text != cell.f.text {
                edits.borrow_mut().push(FormulaRename {
                    row: cell.row,
                    col: cell.col,
                    text,
                });
            }
        }
        Ok(())
    };
    xlsx_sheet::scan(
        src,
        &xlsx_sheet::ScanOptions {
            from: 1,
            to: xlsx_formula::MAX_ROWS,
            row: Some(Rc::new(row)),
            ..Default::default()
        },
    )?;
    Ok(edits.into_inner())
}

/// RenameText is formula.Rename for a hyperlink location ("Budget!A1",
/// "'Q1 Budget'!B2": a reference without "="), and for any stored
/// formula text.
pub fn rename_text(text: &str, old: &str, name: &str) -> String {
    xlsx_formula::rename(text, old, name)
}

/// InvalidFormula is the error a rename kernel returns for a formula that
/// names the renamed sheet and does not lex cleanly (RenameChecked): At
/// is where, when the kernel knows (a cell such as C1), else "".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InvalidFormula {
    pub at: String,
}

impl gostd::ErrorValue for InvalidFormula {
    fn message(&self) -> String {
        format!(
            "a formula that does not lex cleanly names the sheet {}",
            self.at
        )
    }
}

/// RenameChecked is formula.Rename of text for sheet old becoming name,
/// with ok false when text does not lex cleanly (formula.Validate) and
/// names old: in a token the rewrite changes, or anywhere in its bytes
/// (bare or with apostrophes doubled, ignoring case), since a reference
/// inside an invalid stretch would keep the old name. An invalid formula
/// that does not name old is returned as it is.
pub fn rename_checked(text: &str, old: &str, name: &str) -> Option<String> {
    let out = xlsx_formula::rename(text, old, name);
    if xlsx_formula::validate(text).is_err() && (out != text || name_in_bytes(text, old)) {
        return None;
    }
    Some(out)
}

/// nameInBytes reports whether sheet name old is anywhere in text, bare
/// or with apostrophes doubled (as a quoted sheet prefix spells it),
/// ignoring case as formula.Rename does (strings.EqualFold): the byte
/// prefilter of RenameInSheet, and the conservative test for a formula
/// that does not lex cleanly, where a reference inside an invalid stretch
/// cannot be told from other text.
pub(crate) fn name_in_bytes(text: &str, old: &str) -> bool {
    let (folded, key) = (casefold::simple(text), casefold::simple(old));
    folded.contains(&key) || folded.contains(&key.replace('\'', "''"))
}

/// mayNameSheet reports whether formula text may reference sheet old:
/// a sheet prefix of this workbook naming it (namesSheet) when text lexes
/// cleanly (formula.Validate), else old anywhere in its bytes
/// (nameInBytes), the test RenameChecked refuses by.
pub(crate) fn may_name_sheet(text: &str, old: &str) -> bool {
    if xlsx_formula::validate(text).is_ok() {
        return names_sheet(text, old);
    }
    name_in_bytes(text, old)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_cells() {
        let src = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="2"><c r="B2"><f>'B&#117;dget'!A1&amp;"x"</f></c><c r="C2"><f t="shared" si="0"/></c></row></sheetData></worksheet>"#;
        let got = rename_in_sheet(src, "Budget", "New Name").unwrap();
        assert_eq!(
            got,
            [FormulaRename {
                row: 2,
                col: 2,
                text: r#"'New Name'!A1&"x""#.into()
            }]
        );
        assert!(rename_in_sheet("<worksheet>Budget", "Budget", "New").is_err());
        // The prefilter: a sheet that cannot name old is not scanned.
        assert!(
            rename_in_sheet("<worksheet>", "Budget", "New")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn renames_cells_whatever_the_old_name() {
        // Apostrophes, which a reference spells doubled, and letters whose
        // cases are more than two (the final sigma).
        for (old, ref_) in [
            ("Bob's", "'Bob''s'"),
            ("a''b", "'a''''b'"),
            ("BOB'S", "'bob''s'"),
            ("ΟΔΟΣ", "οδος"),
        ] {
            let src = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>{ref_}!B2+1</f></c></row></sheetData></worksheet>"#
            );
            let got = rename_in_sheet(&src, old, "New").unwrap();
            let texts: Vec<&str> = got.iter().map(|e| e.text.as_str()).collect();
            assert_eq!(texts, ["New!B2+1"], "{old} in {ref_}");
        }
    }

    #[test]
    fn renames_text() {
        assert_eq!(
            rename_text(r#""Budget!A1"+Budget!A1"#, "Budget", "New"),
            r#""Budget!A1"+New!A1"#
        );
        assert_eq!(rename_text("Budget!A1", "Budget", "Q1"), "'Q1'!A1"); // Q1 looks like a cell
        assert_eq!(rename_checked("Budget!A1+(", "Budget", "New"), None);
        assert_eq!(
            rename_checked("Other!A1+(", "Budget", "New").as_deref(),
            Some("Other!A1+(")
        );
        assert!(name_in_bytes("'BOB''S'!A1", "Bob's") && !name_in_bytes("Other", "Budget"));
    }

    #[test]
    fn names_the_unlexable_cell() {
        let bad = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="C1"><f>Budget!A1+(</f></c></row></sheetData></worksheet>"#;
        let err = rename_in_sheet(bad, "Budget", "New").unwrap_err();
        assert_eq!(
            err.with_as(|e: &InvalidFormula| e.at.clone()).as_deref(),
            Some("C1")
        );
    }
}
