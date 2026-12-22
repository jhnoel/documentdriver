use crate::*;
use gostd::Result;
use ooxml_tree::ScanStack;
use ooxml_xmlscan::Kind;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use xlsx_edit::{NameText, Sheet, SheetRef, Workspace};
use xlsx_formula::FormulaCell;

/// renameRestore is that comparison for one sheet.rename: fold says the
/// rename gives the sheet its input name back, so names are compared
/// ignoring case (a reference may spell the sheet in another case than
/// the sheet entry does).
///
/// fold is None when the sheet still has its input name (or none, being
/// new in this plan): then no earlier rename of this sheet changed a
/// spelling there is to restore, and every method returns what it is given.
#[derive(Clone)]
pub(crate) struct RenameRestore {
    pub(crate) ws: Rc<Workspace>,
    pub(crate) fold: Option<bool>,
}

/// newRenameRestore returns the restorer for the rename of sheet ref to
/// name.
pub(crate) fn new_rename_restore(env: &Env, ref_: &SheetRef, name: &str) -> Result<RenameRestore> {
    let h = env.ws.workbook_handle()?;
    let entry = xlsx_sml::main_child(h.elem(0), "sheets").and_then(|sheets| {
        sheets
            .elements_seq()
            .filter(|e| e.is(sheets.space(), "sheet"))
            .nth(usize::try_from(ref_.index).ok()?)
    });
    let was = entry
        .and_then(|e| h.original_attr(e, "name"))
        .filter(|was| *was != ref_.name);
    Ok(RenameRestore {
        ws: env.ws.clone(),
        fold: was.map(|was| was == name),
    })
}

impl RenameRestore {
    /// same_text reports whether out, the rename of a formula whose input
    /// text was in_, differs from it at most in how sheet prefixes are
    /// spelt.
    fn same_text(&self, in_: &str, out: &str) -> bool {
        in_ == out
            || self
                .fold
                .is_some_and(|fold| xlsx_formula::same_references(in_, out, fold))
    }

    /// text returns out, the rename of a formula whose input text was in,
    /// or in when the two differ only in how sheet prefixes are spelt.
    pub(crate) fn text(&self, in_: Cow<'_, str>, out: String) -> String {
        if self.same_text(&in_, &out) {
            in_.into_owned()
        } else {
            out
        }
    }

    /// cells writes the cell rewrites of sheet s. With r set and a part the
    /// input had: a rewrite whose input formula differs from it only in
    /// spelling is written as the input's formula text, and as the input
    /// cell's bytes when the cell now differs from the input cell only in
    /// the text of its <f>. The others are written with SetFormulaText.
    pub(crate) fn cells(&self, s: &Sheet, rewrites: Vec<FormulaRename>) -> Result<()> {
        let src = if self.fold.is_some() && !rewrites.is_empty() {
            self.input_part(&s.part_name())?
        } else {
            None
        };
        let input = src
            .as_deref()
            .map(|src| input_cells(src, &rewrites))
            .unwrap_or_default();
        for mut f in rewrites {
            if let Some(was) = input.get(&FormulaCell {
                row: f.row,
                col: f.col,
                ..Default::default()
            }) {
                let cur = s.cell(f.row, f.col)?;
                if self.same_cell(was, &cur.xml, &f.text) {
                    s.set_cell(f.row, f.col, was)?;
                    continue;
                }
                if let Some((wf, _, _)) = cell_formula(was) {
                    f.text = self.text(wf, f.text);
                }
            }
            s.set_formula_text(f.row, f.col, &f.text)?;
        }
        Ok(())
    }

    /// inputPart returns part's input bytes; None for a part the
    /// input did not have.
    pub(crate) fn input_part(&self, part: &str) -> Result<Option<Cow<'static, str>>> {
        let pkg = self.ws.package();
        if !pkg.has(part) {
            return Ok(None);
        }
        Ok(pkg.part(part)?.original_string()?.map(Cow::from))
    }

    /// sameCell reports whether input cell was (its <c> bytes) and the cell
    /// now (cur) differ only in their <f> text, and the input's formula
    /// differs from out, the rename of cur's, only in spelling.
    pub(crate) fn same_cell(&self, was: &str, cur: &str, out: &str) -> bool {
        let (Some((wf, wa, wb)), Some((_, ca, cb))) = (cell_formula(was), cell_formula(cur)) else {
            return false;
        };
        let around = was[..wa].bytes().chain(was[wb..].bytes());
        around.eq(cur[..ca].bytes().chain(cur[cb..].bytes())) && self.same_text(&wf, out)
    }

    /// element returns out, the renamed top-level element local of sheet s,
    /// or the sheet's base element when the two differ only in the spelling
    /// of their formulas; open and closing wrap both for the walk, as
    /// RenameElement takes them ("" for extLst).
    pub(crate) fn element(
        &self,
        s: &Sheet,
        local: &str,
        out: String,
        open: &str,
        closing: &str,
    ) -> String {
        if self.fold.is_none() {
            return out;
        }
        let Some(base) = s.base_element(local) else {
            return out;
        };
        if self.same_formulas(
            local,
            &[open, &base, closing].concat(),
            &[open, &out, closing].concat(),
        ) {
            return base;
        }
        out
    }

    /// sameFormulas reports whether a and b, two texts of element run local
    /// (conditionalFormatting, dataValidations, hyperlinks, extLst, or a
    /// "table" part), are the same but for the texts of their formulas, and
    /// those differ only in spelling.
    pub(crate) fn same_formulas(&self, local: &str, a: &str, b: &str) -> bool {
        let Some((sa, fa)) = formula_skeleton(local, a) else {
            return false;
        };
        let Some((sb, fb)) = formula_skeleton(local, b) else {
            return false;
        };
        sa == sb && fa.len() == fb.len() && fa.iter().zip(&fb).all(|(a, b)| self.same_text(a, b))
    }

    /// names returns, for the renamed texts of the defined names (by index
    /// in document order, ascending, as Run collects them), each text or the
    /// input's text of that definedName when the two differ only in
    /// spelling: one walk of the definedName elements for all of them.
    pub(crate) fn names(&self, texts: &mut [NameText]) -> Result<()> {
        if self.fold.is_none() || texts.is_empty() {
            return Ok(());
        }
        let h = self.ws.workbook_handle()?;
        let Some(c) = xlsx_sml::main_child(h.elem(0), "definedNames") else {
            return Ok(());
        };
        let space = c.space();
        let mut left = texts.iter_mut().peekable();
        for (k, e) in c
            .elements_seq()
            .filter(|e| e.is(space, "definedName"))
            .enumerate()
        {
            if left.peek().is_none() {
                break;
            }
            let Some(t) = left.next_if(|t| t.index == k as i64) else {
                continue;
            };
            let orig = h.original(e);
            if let Some(was) = orig.and_then(input_name_text) {
                t.text = self.text(was, std::mem::take(&mut t.text));
            }
        }
        Ok(())
    }

    /// table returns changed, the renamed text of table part part, or the
    /// part's input bytes when the two differ only in the spelling of their
    /// column formulas.
    pub(crate) fn table(&self, part: &str, changed: String) -> Result<String> {
        if self.fold.is_none() {
            return Ok(changed);
        }
        Ok(match self.input_part(part)? {
            Some(src) if self.same_formulas("table", &src, &changed) => src.into_owned(),
            _ => changed,
        })
    }
}

/// cellFormula returns the decoded text of cell element c's <f> and the
/// span of its raw content; None when c has no <f> with text
/// only (CDATA or markup in it, or none at all).
pub(crate) fn cell_formula(c: &str) -> Option<(Cow<'_, str>, usize, usize)> {
    let root = ooxml_xmlscan::next(c, 0)
        .ok()
        .filter(|t| t.kind == Kind::StartTag)?;
    let mut i = root.end;
    while i < c.len() as i64 {
        let t = ooxml_xmlscan::next(c, i).ok()?;
        i = t.end;
        if t.kind == Kind::StartTag {
            let (content_end, end) = ooxml_xmlscan::element_end(c, t).ok()?;
            if t.local(c) == "f" {
                let (start, end) = (t.end as usize, content_end as usize);
                let raw = Some(&c[start..end]).filter(|raw| !raw.contains('<'))?;
                return Some((ooxml_xmlscan::decode_text(raw), start, end));
            }
            i = end;
        }
    }
    None
}

/// inputCells returns the <c> elements of worksheet text src at the
/// cells of rewrites, by cell, as stored. A cell without an r attribute
/// that formula.ParseCell reads is not found (it is then written by
/// SetFormulaText).
pub(crate) fn input_cells<'a>(
    src: &'a str,
    rewrites: &[FormulaRename],
) -> HashMap<FormulaCell, &'a str> {
    let at = |row, col| FormulaCell {
        row,
        col,
        ..Default::default()
    };
    let want: HashSet<FormulaCell> = rewrites.iter().map(|f| at(f.row, f.col)).collect();
    let mut out = HashMap::new();
    let mut i = 0;
    while i < src.len() as i64 && out.len() < want.len() {
        let Ok(t) = ooxml_xmlscan::next(src, i) else {
            break;
        };
        i = t.end;
        if t.kind != Kind::StartTag || t.local(src) != "c" {
            continue;
        }
        let Ok((_, end)) = ooxml_xmlscan::element_end(src, t) else {
            break;
        };
        i = end;
        let cell = ooxml_xmlscan::find_attr(src, t, "r")
            .and_then(|a| xlsx_formula::parse_cell(&a.value(src)));
        if let Some(c) = cell.map(|c| at(c.row, c.col)).filter(|c| want.contains(c)) {
            out.insert(c, &src[t.start as usize..end as usize]);
        }
    }
    out
}

/// formulaSkeleton returns xml with the text of every formula of element
/// run local emptied, and those texts in order; None when xml
/// cannot be walked.
pub(crate) fn formula_skeleton(local: &str, xml: &str) -> Option<(String, Vec<String>)> {
    let mut texts = Vec::new();
    let mut take = |text: &str| {
        texts.push(text.to_string());
        "\0".to_string() // never a formula text: every one is an edit
    };
    let edits = match local {
        "hyperlinks" => {
            let mut v = RenameElementVisitor {
                ns: ScanStack::default(),
                src: xml,
                fn_: &mut take,
                edits: Vec::new(),
            };
            ooxml_tree::scan_borrowed(xml, &mut v).map(|()| v.edits)
        }
        "extLst" => xlsx_sheet::ext_lst_formulas(xml, &mut |text| Ok(take(text))),
        "table" => formula_edits(local, xml, 0, &mut |text| Ok(take(text))),
        _ => element_formula_edits(local, xml, &mut |text| Ok(take(text))),
    };
    let mut edits = edits.ok()?;
    for e in &mut edits {
        e.text.clear();
    }
    Some((ooxml_xmlscan::apply(xml, &mut edits).ok()?, texts))
}

/// inputNameText returns the decoded text of a definedName element's
/// input bytes orig, when its content is text only.
pub(crate) fn input_name_text(orig: &str) -> Option<Cow<'_, str>> {
    let start = ooxml_xmlscan::next(orig, 0)
        .ok()
        .filter(|t| t.kind == Kind::StartTag)?;
    let (content_end, _) = ooxml_xmlscan::element_end(orig, start).ok()?;
    let raw = &orig[start.end as usize..content_end as usize];
    (!raw.contains('<')).then(|| ooxml_xmlscan::decode_text(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_formulas() {
        let c = r#"<c r="A1"><is><f>no</f></is><f t="x">A&amp;B</f><v>1</v></c>"#;
        let (text, start, end) = cell_formula(c).unwrap();
        assert_eq!((&*text, &c[start..end]), ("A&B", "A&amp;B"));
        for none in [
            "<c/>",
            "<c><v>1</v></c>",
            "<c><f/></c>",
            "<c><f><![CDATA[A1]]></f></c>",
            "",
            "<c><f>A1",
        ] {
            assert!(cell_formula(none).is_none(), "{none}");
        }
        assert_eq!(
            input_name_text("<definedName>A&lt;B</definedName>").as_deref(),
            Some("A<B")
        );
        assert_eq!(input_name_text("<definedName/>"), None);
    }

    #[test]
    fn finds_input_cells() {
        let src = r#"<sheetData><row><c r="A1"><f>1</f></c><c r="B1"/><c><f>2</f></c><c r="C1"><f>3</f></c></row></sheetData>"#;
        let want = |col| FormulaRename {
            row: 1,
            col,
            text: String::new(),
        };
        let got = input_cells(src, &[want(2), want(3)]);
        assert_eq!(got.len(), 1);
        assert_eq!(got.values().next(), Some(&r#"<c r="C1"><f>3</f></c>"#));
    }

    #[test]
    fn skeletons() {
        let (skel, texts) = formula_skeleton("table", "<table><tableColumns><tableColumn><calculatedColumnFormula>A!B1</calculatedColumnFormula></tableColumn></tableColumns></table>").unwrap();
        assert_eq!(
            (skel.as_str(), texts),
            (
                "<table><tableColumns><tableColumn><calculatedColumnFormula></calculatedColumnFormula></tableColumn></tableColumns></table>",
                vec!["A!B1".to_string()]
            )
        );
        let (skel, texts) = formula_skeleton(
            "hyperlinks",
            r#"<w><hyperlinks><hyperlink ref="A1" location="A!B1"/></hyperlinks></w>"#,
        )
        .unwrap();
        assert_eq!(
            (skel.as_str(), texts),
            (
                r#"<w><hyperlinks><hyperlink ref="A1" location=""/></hyperlinks></w>"#,
                vec!["A!B1".to_string()]
            )
        );
        assert!(formula_skeleton("hyperlinks", "<w>").is_none());
    }
}
