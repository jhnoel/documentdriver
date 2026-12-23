use crate::*;
use gostd::{Error, Result};
use std::borrow::Cow;

/// RenameTable rewrites a table part's text (xml, the whole part) for
/// sheet old becoming name: each calculatedColumnFormula and
/// totalsRowFormula (sheet.FormulaTexts' "table" kind) through
/// RenameChecked, an *InvalidFormula for one it refuses. It returns the new text and the number of formulas
/// changed; xml itself when none is.
pub fn rename_table<'a>(xml: &'a str, old: &str, name: &str) -> Result<(Cow<'a, str>, i64)> {
    let mut edits = formula_edits("table", xml, 0, &mut |text| {
        rename_checked(text, old, name).ok_or_else(|| Error::of(InvalidFormula::default()))
    })?;
    apply_renames(xml, &mut edits)
}

/// RenameExtLst rewrites a worksheet's extLst element (xml, as
/// edit.Sheet.Element returns it) for sheet old becoming name: the text
/// of every element whose local name is f (xm:f, the formula of the x14
/// conditional formats, data validations and sparklines and of the other
/// Excel extensions; sheet.ExtLstFormulas) through RenameChecked, CDATA
/// sections included (written back escaped); an *InvalidFormula for one
/// it refuses. It returns the new bytes and the number of formulas
/// changed; xml itself when none is. Errors: markup xmlscan cannot lex
/// and unbalanced tags.
pub fn rename_ext_lst<'a>(xml: &'a str, old: &str, name: &str) -> Result<(Cow<'a, str>, i64)> {
    let edits = xlsx_sheet::ext_lst_formulas(xml, &mut |text| {
        rename_checked(text, old, name).ok_or_else(|| Error::of(InvalidFormula::default()))
    });
    let mut edits = edits.map_err(|err| {
        if err.find::<InvalidFormula>().is_some() {
            return err;
        }
        gostd::errorf!(wrap err; "rename {err}")
    })?;
    apply_renames(xml, &mut edits)
}

gostd::sentinel! {
    /// errNamesSheet stops ExtLstNamesSheet's walk at the first formula that
    /// may reference the sheet.
    pub(crate) fn err_names_sheet = "an extLst formula names the sheet"
}

/// ExtLstNamesSheet reports whether a worksheet's extLst element (xml,
/// as edit.Sheet.Element returns it) has an f formula (sheet.ExtLstFormulas,
/// CDATA included) that may reference sheet old (mayNameSheet: a parsed
/// sheet prefix, or old in the bytes of a formula that does not lex).
/// When the markup itself cannot be walked it falls back to old anywhere
/// in xml (nameInBytes), since what it names is unknown.
pub fn ext_lst_names_sheet(xml: &str, old: &str) -> bool {
    let walked = xlsx_sheet::ext_lst_formulas(xml, &mut |text| {
        if may_name_sheet(text, old) {
            return Err(err_names_sheet());
        }
        Ok(text.to_string())
    });
    walked.is_err_and(|err| err.is(&err_names_sheet()) || name_in_bytes(xml, old))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An extLst holding one sparkline whose formula is f, raw markup.
    fn sparkline(f: &str) -> String {
        format!(
            r#"<extLst><ext uri="{{05C60535-1F16-4fd2-B633-F4F36F0B64E0}}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:sparklineGroups xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:sparkline><xm:f>{f}</xm:f><xm:sqref>H2</xm:sqref></x14:sparkline></x14:sparklineGroups></ext></extLst>"#
        )
    }

    #[test]
    fn ext_lst_references() {
        for (gone, f, want) in [
            ("Accent", "'Accent Darker 25%'!A2:G2", false),
            ("Dark", "Darker!A2:G2", false),
            ("Dark", r#""Dark!A1""#, false),
            ("Dark", "Other!A2+(", false),
            (
                "Dark",
                "Other!A2:G2</xm:f><xm:sqref>Dark</xm:sqref><xm:f>Other!A3",
                false,
            ),
            ("Q 1", "'Q 1'!A2:G2", true),
            ("Q 1", "'q 1'!$A$2:$G$2", true),
            ("Bob's", "'Bob''s'!A1:A3", true),
            ("Dark", "Dark!A2:G2", true),
            ("Dark", "SUM(Other:Dark!A1)", true),
            ("Q 1", "<![CDATA['Q 1'!A2:G2]]>", true),
            ("Dark", "Dark!A2+(", true),
        ] {
            assert_eq!(
                ext_lst_names_sheet(&sparkline(f), gone),
                want,
                "{gone}: {f}"
            );
        }
    }

    #[test]
    fn renames_ext_lst_and_table() {
        let (src, want) = (sparkline("Old!A1"), sparkline("'New 1'!A1"));
        let (got, n) = rename_ext_lst(&src, "Old", "New 1").unwrap();
        assert_eq!((&*got, n), (want.as_str(), 1));
        assert!(rename_ext_lst(&sparkline("Old!A1+("), "Old", "New").is_err());
        let table = "<table><tableColumns><tableColumn><calculatedColumnFormula>Old!A1</calculatedColumnFormula></tableColumn></tableColumns></table>";
        let (got, n) = rename_table(table, "Old", "New").unwrap();
        assert_eq!((&*got, n), (table.replace("Old!", "New!").as_str(), 1));
    }
}
