use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::strings;
use ooxml_xmlscan as xmlscan;
use std::cell::RefCell;
use std::rc::Rc;
use xlsx_formula::FormulaCell;

/// FormulaEdit is one formula cell of another sheet to rewrite: its new
/// <f> text (stored form). A cell keeps its <f>'s type, ref and si, except
/// with Plain: a member of a shared group that the edit takes apart becomes
/// a plain formula, or with Shared a member of the shared group SI, its
/// master when Ref (the group's cells) is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaEdit {
    pub row: i64,
    pub col: i64,
    pub text: String,
    pub plain: bool,
    pub shared: bool,
    pub si: i64,
    pub ref_: String,
}

/// OtherSheet returns the formula rewrites another worksheet needs for e
/// (src its whole text, sh.Own its name): a byte prefilter for e.Sheet's
/// name (bare or quoted, ignoring case) returns nothing at once for a
/// sheet that cannot reference it; otherwise one sheet.Scan finds every
/// <f> with text and formula.Shift rewrites it; a shared group that reads
/// e.Sheet is rewritten as a whole, by what each member reads
/// (otherShared). Stats.RefErrors are the
/// cells (A1, no sheet) that gained #REF!. A formula that does not lex
/// cleanly (formula.Validate fails) and mentions the sheet's name is an
/// *Unlexed naming the cell (unreadable_target, ruling C2).
pub fn other_sheet(
    src: &str,
    sh: &Rc<xlsx_formula::Sheets>,
    e: &xlsx_formula::Edit,
) -> Result<(Vec<FormulaEdit>, Stats)> {
    other_sheet_(src, sh, e, 0)
}

/// otherSheet is OtherSheet, and NoRoom when the shared formulas it takes
/// apart need more than room bytes (check_room).
pub(crate) fn other_sheet_(
    src: &str,
    sh: &Rc<xlsx_formula::Sheets>,
    e: &xlsx_formula::Edit,
    room: i64,
) -> Result<(Vec<FormulaEdit>, Stats)> {
    if !may_name(src, &e.sheet) {
        return Ok(Default::default());
    }
    let name = casefold::simple(&e.sheet);
    let quoted = strings::replace_all(&name, "'", "''");
    let edits = Rc::new(RefCell::new(Vec::new()));
    let ref_errors = Rc::new(RefCell::new(Vec::new()));
    let shared = Rc::new(RefCell::new(OtherShared::default()));
    let row = {
        let (edits, ref_errors, sh, e) = (edits.clone(), ref_errors.clone(), sh.clone(), e.clone());
        let shared = shared.clone();
        move |row: &xlsx_sheet::Row| -> Result<()> {
            for cell in &row.cells {
                let text = &cell.f.text;
                shared.borrow_mut().note_si(cell);
                if text.is_empty() {
                    shared.borrow_mut().add_child(cell);
                    continue;
                }
                let at = FormulaCell {
                    row: cell.row,
                    col: cell.col,
                    ..Default::default()
                };
                if xlsx_formula::validate(text).is_err() {
                    let lower_text = casefold::simple(text);
                    if name.is_empty() || lower_text.contains(&name) || lower_text.contains(&quoted)
                    {
                        return Err(gostd::Error::of(Unlexed {
                            text: text.clone(),
                            ..cell_formula(&sh.own, at)
                        }));
                    }
                    continue;
                }
                if shared.borrow_mut().add_master(cell, &e.sheet) {
                    continue;
                }
                let (out, ref_error) = defined_name(text, &sh, &e).map_err(
                    |err| errorf!(wrap err; "formula at {}!{}: {err}", sh.own, at.string()),
                )?;
                if out != *text {
                    edits.borrow_mut().push(FormulaEdit {
                        row: cell.row,
                        col: cell.col,
                        text: out,
                        ..Default::default()
                    });
                }
                if ref_error {
                    ref_errors.borrow_mut().push(at.string());
                }
            }
            Ok(())
        }
    };
    let opt = xlsx_sheet::ScanOptions {
        from: 1,
        to: xlsx_formula::MAX_ROWS,
        row: Some(Rc::new(row)),
        ..Default::default()
    };
    xlsx_sheet::scan(src, &opt)?;
    let mut edits = edits.take();
    let stats = Stats {
        adjusted: (edits.len() as i64).into(),
        ref_errors: ref_errors.take().into(),
    };
    shared.borrow().rewrites(&mut edits, &stats, sh, e, room)?;
    Ok((edits, stats))
}

/// DefinedName rewrites one definedName's stored formula for e (sh.Own
/// the name's localSheetId sheet, "" for workbook scope): formula.Shift,
/// and whether it gained #REF!.
pub fn defined_name(
    text: &str,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<(String, bool)> {
    let out = xlsx_formula::shift(text, sh, e)?;
    let ref_error = strings::count(&out, "#REF!") > strings::count(text, "#REF!");
    Ok((out, ref_error))
}

/// mayName is OtherSheet's byte prefilter: whether src may hold a
/// reference to sheet (its name, bare or quoted, ignoring case, or an
/// entity or character reference that could spell it).
pub(crate) fn may_name(src: &str, sheet: &str) -> bool {
    let name = casefold::simple(sheet);
    if name.is_empty() || src.contains('&') {
        return true;
    }
    let lower = casefold::simple(src);
    lower.contains(&name) || lower.contains(&strings::replace_all(&name, "'", "''"))
}

/// OtherElements rewrites the formulas of another worksheet's
/// conditionalFormatting or dataValidations elements (local; xml every
/// occurrence's bytes in document order, as edit.Sheet.Element returns
/// them) for e: on another sheet no cell moves, so the sqrefs stay and
/// each formula text is shifted with sh (sh.Own the other sheet's name),
/// which moves only its references to e.Sheet (RewriteFormulas).
pub fn other_elements(
    local: &str,
    xml: &str,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<(String, Stats)> {
    if !may_name(xml, &e.sheet) {
        return Ok((xml.to_string(), Stats::default()));
    }
    rewrite_formulas(local, xml, &mut |text| {
        xlsx_formula::shift(text, sh, e).or_else(|err| {
            unlexed(Some(&err), &mut block_formula(local, &sh.own), text)?;
            Err(err)
        })
    })
}

/// RewriteFormulas rewrites every formula text of a worksheet's
/// conditionalFormatting or dataValidations elements (local; xml every
/// occurrence's bytes in document order, as edit.Sheet.Element returns
/// them) with fn, their ranges kept: a rewrite of references to another
/// sheet (OtherElements; ops' sheet.delete). Stats.Adjusted counts the
/// texts changed; Stats.RefErrors are the first area of each block
/// (a conditionalFormatting element, a dataValidation) whose formula
/// gained #REF!, once per block. It returns xml itself when nothing
/// changes; the bytes between the elements are kept.
pub fn rewrite_formulas(
    local: &str,
    xml: &str,
    fn_: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<(String, Stats)> {
    let mut patches = Vec::new();
    let mut adjusted = 0i64;
    let mut ref_errors = Vec::new();
    let mut pos = 0;
    while pos < xml.len() as i64 {
        let t = xmlscan::next(xml, pos)?;
        let mut end = t.end;
        if t.kind == xmlscan::Kind::StartTag {
            (_, end) = xmlscan::element_end(xml, t)?;
        }
        if t.is_element() && t.local(xml) == local {
            let element = &xml[t.start as usize..end as usize];
            let (out, st) = rewrite_sq_xml(
                element,
                &Default::default(),
                local == "dataValidations",
                false,
                &mut |text, _| fn_(text),
            )?;
            if out != element {
                patches.push(xmlscan::Edit {
                    start: t.start,
                    end,
                    text: out,
                });
            }
            adjusted += st.adjusted.get();
            ref_errors.append(&mut st.ref_errors.take());
        }
        pos = end;
    }
    let out = if patches.is_empty() {
        xml.to_string()
    } else {
        xmlscan::apply(xml, &mut patches)?
    };
    Ok((
        out,
        Stats {
            adjusted: adjusted.into(),
            ref_errors: ref_errors.into(),
        },
    ))
}

/// ExtLst refuses the edited sheet's extension list (xml, its extLst
/// element; sh.Own the sheet's name) when e would move a reference of
/// one of its formulas (the xm:f of x14 conditional formats, validations
/// and sparklines): their xm:sqref ranges would have to move too, which
/// the tool does not do, so the structural list refuses x14 extension
/// references on the edited sheet (ruling C9; another sheet's are
/// rewritten by OtherExtLst). A formula that does not lex and may name e.Sheet is
/// an *Unlexed, as in OtherSheet.
pub fn ext_lst(xml: &str, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> Result<()> {
    let own = strings::equal_fold(&sh.own, &e.sheet);
    if !own && !may_name(xml, &e.sheet) {
        return Ok(());
    }
    xlsx_sheet::ext_lst_formulas(xml, &mut |text| {
        if xlsx_formula::validate(text).is_err() {
            if own || may_name(text, &e.sheet) {
                return Err(gostd::Error::of(Unlexed {
                    text: text.to_string(),
                    ..block_formula("extLst", &sh.own)
                }));
            }
            return Ok(text.to_string());
        }
        if xlsx_formula::shift(text, sh, e)? != text {
            return Err(Refused {
                construct: format!("an x14 extension reference on {}", sh.own),
                ..Refused::default()
            }
            .into());
        }
        Ok(text.to_string())
    })?;
    Ok(())
}

/// blockFormula is the Unlexed of a formula in a worksheet element
/// (local: conditionalFormatting, dataValidations or extLst) of sheet.
pub(crate) fn block_formula(local: &str, sheet: &str) -> Unlexed {
    let what = match local {
        "conditionalFormatting" => "a conditional format",
        "dataValidations" => "a data validation",
        "extLst" => "an x14 extension formula",
        _ => "",
    };
    Unlexed {
        target: xlsx_model::sheet_id(sheet),
        where_: format!("{what} on {sheet}"),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::tests::edit;
    use xlsx_formula::EditKind::*;

    fn sheets(own: &str) -> Rc<xlsx_formula::Sheets> {
        Rc::new(xlsx_formula::Sheets {
            own: own.into(),
            order: vec!["Budget".into(), "Other".into()],
        })
    }

    macro_rules! doc {
        ($rows:expr) => {
            concat!(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#, $rows, "</sheetData></worksheet>")
        };
    }

    #[test]
    fn other_sheets_find_the_name_in_another_case() {
        // Only simple folding matches the final sigma.
        let src = doc!(r#"<row r="1"><c r="A1"><f>οδος!A3</f></c></row>"#);
        let e = xlsx_formula::Edit {
            sheet: "ΟΔΟΣ".into(),
            ..edit(InsertRows, 2, 1)
        };
        let sh = Rc::new(xlsx_formula::Sheets {
            own: "Other".into(),
            order: vec!["ΟΔΟΣ".into(), "Other".into()],
        });
        let (edits, _) = other_sheet(src, &sh, &e).unwrap();
        let texts: Vec<&str> = edits.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["οδος!A4"]);
    }

    #[test]
    fn other_sheets() {
        let ins = edit(InsertRows, 2, 1);
        let src = doc!(
            r#"<row r="1"><c r="A1"><f>Budget!A3*2</f><v>1</v></c><c r="B1"><f>A3</f></c><c r="C1"><f>'budget'!A1</f></c></row>"#
        );
        let (edits, stats) = other_sheet(src, &sheets("Other"), &ins).unwrap();
        assert_eq!(
            edits,
            [FormulaEdit {
                row: 1,
                col: 1,
                text: "Budget!A4*2".into(),
                ..Default::default()
            }]
        );
        assert_eq!(stats.adjusted.get(), 1);

        let src = doc!(
            r#"<row r="1"><c r="A1"><f>Budget!A2</f></c><c r="B1"><f>#REF!+Budget!A2</f></c></row>"#
        );
        let (edits, stats) = other_sheet(src, &sheets("Other"), &ins.inverse()).unwrap();
        assert_eq!((edits.len(), stats.adjusted.get()), (2, 2));
        assert_eq!(stats.ref_errors.take(), ["A1", "B1"]);
    }

    // A formula that does not lex and names the shifted sheet is the op's
    // unreadable target, not a refusal (ruling C2).
    #[test]
    fn unlexed_formula() {
        let src = doc!(r#"<row r="1"><c r="A1"><f>Budget!A2&amp;?</f></c></row>"#);
        let err = other_sheet(src, &sheets("Other"), &edit(InsertRows, 2, 1)).unwrap_err();
        let want = Unlexed {
            target: "sheet:Other".into(),
            where_: "Other!A1".into(),
            text: "Budget!A2&?".into(),
        };
        assert_eq!(err.with_as(|u: &Unlexed| u.clone()), Some(want));
        let got = shift_error(&err, "Budget")
            .with_as(|u: &xlsx_edit::Unreadable| (u.target.clone(), u.detail.clone()));
        let detail = r#"the formula at Other!A1 ("Budget!A2&?") does not lex cleanly, so the shift cannot rewrite it faithfully"#;
        assert_eq!(got, Some(("sheet:Other".into(), detail.into())));
    }

    #[test]
    fn defined_names() {
        let ins = edit(InsertRows, 2, 1);
        for (text, e, want) in [
            ("Budget!$A$2:$A$9", &ins, ("Budget!$A$3:$A$10", false)),
            ("Budget!$A$2", &ins.inverse(), ("Budget!#REF!", true)),
            ("#REF!+Budget!A1", &ins, ("#REF!+Budget!A1", false)),
        ] {
            let (got, gained) = defined_name(text, &sheets(""), e).unwrap();
            assert_eq!((got.as_str(), gained), want);
        }
    }

    // Every element of the text is rewritten, its range kept; a block that
    // gains #REF! is named once by its first area.
    #[test]
    fn other_sheet_formats() {
        let cf = |a: &str, b: &str| {
            format!(
                r#"<conditionalFormatting sqref="A1:C3 E1"><cfRule><formula>A1&gt;{a}</formula><formula>{a}</formula></cfRule></conditionalFormatting> <conditionalFormatting sqref="B1"><cfRule><formula>{b}=1</formula></cfRule></conditionalFormatting>"#
            )
        };
        let xml = cf("Other!$B$1", "Other!$A$2");
        let mut e = edit(DeleteRows, 1, 1);
        e.sheet = "Other".into();
        let (got, stats) =
            other_elements("conditionalFormatting", &xml, &sheets("Budget"), &e).unwrap();
        assert_eq!(got, cf("Other!#REF!", "Other!$A$1"));
        assert_eq!(
            (stats.adjusted.get(), stats.ref_errors.take()),
            (3, vec!["A1:C3".to_string()])
        );
    }
}
