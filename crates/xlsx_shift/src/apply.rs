use crate::*;
use gostd::ErrorValue as _;
use gostd::errorf;
use gostd::strings;
use gostd::{Error, Result};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Refused is a structural edit refused because it would cut or move a
/// construct the tool cannot adjust (operation_failed; decision 12).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Refused {
    /// Construct names it as the contract's detail does ("a multi-cell
    /// array formula at Budget!B2:B5", "a pivot table on Budget").
    pub construct: String,
    /// Notes is set when it is comments that comment.delete and comment.add
    /// can take away and put back.
    pub notes: bool,
}

impl gostd::ErrorValue for Refused {
    fn message(&self) -> String {
        format!("the edit would cut or move {}", self.construct)
    }
}

impl From<Refused> for Error {
    fn from(r: Refused) -> Error {
        Error::of(r)
    }
}

/// Report is what Apply did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Adjusted is the number of formulas rewritten, by sheet name (the
    /// edited sheet included when any of its formulas changed; a sheet
    /// with none is left out, the edited sheet always in).
    pub adjusted: std::collections::BTreeMap<String, i64>,
    /// RefErrors are the cells ("Budget!B2"), conditional formatting and
    /// validation blocks (their first area, "Budget!A1:C3") and names
    /// ("name:Tax") a delete turned into #REF! (the ref_error hazard).
    pub ref_errors: Vec<String>,
    /// Tables are the tables of the edited sheet whose part the edit
    /// rewrote, by name, in the sheet's order (Workspace.Tables, read's
    /// order). Every ref a table part holds lies inside table@ref, so a
    /// rewrite always moves or grows table@ref: read shows each one
    /// differently.
    pub tables: Vec<String>,
    /// Names are the defined names whose text the edit rewrote, by
    /// address ("name:Tax", "name:Budget!Local"), in the workbook's
    /// order (read's order).
    pub names: Vec<String>,
}

/// Apply performs e (formula.Edit: Sheet, Kind, At, Count) on ws (chunk
/// 10). It is the imperative shell over the pure rewrites: it reads the
/// inputs through the edit layer, computes every rewrite first (Guard
/// over Parts; ChartRange over every chart; SheetData and Element over the edited sheet's
/// Sheet.Pieces, and ExtLst over its extLst; OtherSheet over each other
/// worksheet's text, OtherElements over its conditionalFormatting and
/// dataValidations and OtherExtLst over its extLst (their formulas may
/// name the edited sheet), Released when it needs nothing; DefinedName
/// over each definedName; Table over
/// each table part of the sheet), and only when none refused writes them:
/// Sheet.SetPieces, Sheet.SetFormulaText per FormulaEdit (masters stay
/// shared; Sheet.SetFormula for a Plain one) and Sheet.SetElement per rewritten element, the definedNames'
/// text (SetDefinedNameTexts, one call for all of them) and the table parts (SetPartText). It
/// marks values and formulas (Sheet.SetText does). The glue in
/// ops/structural.go records the edit in Env.Shifted. Errors are *Refused, *edit.Unreadable,
/// edit.ErrNotFound (the sheet) or a bug.
///
/// Another worksheet that cannot be edited is left alone when its text
/// holds no reference the edit moves (Workspace.LeavesAlone, contract
/// §10); otherwise its *edit.Unreadable stops the edit.
///
/// The edit must stay inside the grid: an insert that would push a cell
/// holding a value or a formula past row 1,048,576 (column XFD) refuses
/// (*Refused "a cell past row 1,048,576"), as does any reference
/// formula.Shift refuses; formatting alone pushed past it goes (ruling
/// C7: a cols run, a row's attributes, a cell with only a style). A
/// formula the shift must rewrite that does not lex is *edit.Unreadable
/// (ruling C2).
pub fn apply(ws: &Rc<xlsx_edit::Workspace>, e: &xlsx_formula::Edit) -> Result<Report> {
    let s = ws.sheet(&e.sheet)?;
    let e = &xlsx_formula::Edit {
        sheet: s.name(),
        ..e.clone()
    };
    let mut sh = Rc::new(xlsx_formula::Sheets {
        own: e.sheet.clone(),
        order: ws.order(),
    });
    guard_parts(ws, &s, e).map_err(|err| shift_error(&err, &e.sheet))?;
    guard_charts(ws, e).map_err(|err| shift_error(&err, &e.sheet))?;
    let mut pieces = s.pieces()?;
    let mut report = Report {
        adjusted: BTreeMap::from([(e.sheet.clone(), 0)]),
        ..Default::default()
    };
    let mut add_stats = |name: &str, stats: &Stats| {
        if stats.adjusted.get() != 0 {
            *report.adjusted.entry(name.to_string()).or_default() += stats.adjusted.get();
        }
        for cell in stats.ref_errors.borrow().iter() {
            report
                .ref_errors
                .push(xlsx_formula::sheet_prefix(name, "") + cell);
        }
    };
    // held is what the sheet holds past its grid after e (ruling B52):
    // moved through e (back is what e brings inside the grid again), and
    // what e itself pushes past the grid added.
    let held = clone_held(s.held().as_deref());
    let back = move_held(&held, e).map_err(|err| shift_error(&err, &e.sheet))?;
    let (mut sd_piece, mut cols_piece) = (-1, -1);
    for (i, p) in pieces.iter_mut().enumerate() {
        if p.local.is_empty() {
            continue;
        }
        let (out, stats) = match p.local.as_str() {
            "sheetData" => {
                sd_piece = i as i64;
                sheet_data_held(&p.xml, &sh, e, ws.room()).map(|(out, stats, pushed)| {
                    add_held(&held, Some(&pushed));
                    (out, stats)
                })
            }
            "cols" => {
                cols_piece = i as i64;
                shift_cols_(&p.xml, e, true).map(|(out, pushed)| {
                    add_held(&held, pushed.as_deref());
                    (out, Stats::default())
                })
            }
            local => element(local, &p.xml, &sh, e),
        }
        .and_then(|done| {
            if p.local == "extLst" {
                ext_lst(&p.xml, &sh, e)?;
            }
            Ok(done)
        })
        .map_err(|err| room_error(err, &s, ws.room()))
        .map_err(|err| shift_error(&err, &e.sheet))?;
        p.xml = out.into();
        add_stats(&e.sheet, &stats);
    }
    let (new_cols, later) = restore_held(&mut pieces, sd_piece, cols_piece, &back, &held)
        .map_err(|err| shift_error(&err, &e.sheet))?;
    struct SheetEdits {
        name: String,
        edits: Vec<FormulaEdit>,
        /// elems are the rewritten conditionalFormatting and
        /// dataValidations elements, by local name.
        elems: BTreeMap<String, String>,
    }
    let mut others = Vec::new();
    for ref_ in ws.sheets() {
        if strings::equal_fold(&ref_.name, &e.sheet)
            || ref_.kind != xlsx_edit::SheetKind::KindWorksheet
        {
            continue;
        }
        Rc::make_mut(&mut sh).own = ref_.name.clone();
        let other = match ws.sheet(&ref_.name) {
            Ok(other) => other,
            Err(err) => {
                // A sheet that cannot be edited but holds no reference the
                // edit moves is left alone (contract §10).
                let (sh, e) = (sh.clone(), e.clone());
                let affects = move |text: &str| !matches!(xlsx_formula::shift(text, &sh, &e), Ok(out) if out == text);
                if ws.leaves_alone(&ref_.name, &err, &affects) {
                    continue;
                }
                return Err(err);
            }
        };
        let text = other.text()?;
        let (edits, stats) = other_sheet_(&text, &sh, e, ws.room())
            .map_err(|err| room_error(err, &other, ws.room()))
            .map_err(|err| shift_error(&err, &e.sheet))?;
        add_stats(&ref_.name, &stats);
        let elems = other_elements_(&other, &sh, e, &mut add_stats)?;
        if !edits.is_empty() || !elems.is_empty() {
            others.push(SheetEdits {
                name: ref_.name.clone(),
                edits,
                elems,
            });
        }
        ws.release(&ref_.name);
    }
    let names = ws.defined_names()?;
    let mut name_texts = Vec::with_capacity(names.len());
    for name in &names {
        Rc::make_mut(&mut sh).own = name.sheet.clone();
        let (text, ref_error) = defined_name(&name.text, &sh, e)
            .or_else(|err| {
                let id = xlsx_model::name_id(&name.sheet, &name.name);
                unlexed(
                    Some(&err),
                    &mut Unlexed {
                        target: id.clone(),
                        where_: id,
                        ..Default::default()
                    },
                    &name.text,
                )?;
                Err(err)
            })
            .map_err(|err| shift_error(&err, &e.sheet))?;
        name_texts.push(text);
        if ref_error {
            report
                .ref_errors
                .push(xlsx_model::name_id(&name.sheet, &name.name));
        }
    }
    let tables = ws.tables(&e.sheet)?;
    let mut table_texts = Vec::with_capacity(tables.len());
    for t in &tables {
        let text = ws.part_text(&t.part)?;
        let out = table(&text, e).map_err(|err| shift_error(&err, &e.sheet))?;
        if out != text {
            report.tables.push(t.name.clone());
        }
        table_texts.push(out);
    }
    s.set_pieces(pieces)?;
    if !new_cols.is_empty() {
        s.set_element("cols", &new_cols)?;
    }
    put_back_later(&s, &later)?;
    s.set_held(held);
    for other in &others {
        let sheet = ws.sheet(&other.name)?;
        for f in &other.edits {
            if f.plain || f.shared {
                let formula = xlsx_edit::Formula {
                    text: f.text.clone(),
                    type_: if f.shared { "shared" } else { "" }.into(),
                    ref_: f.ref_.clone(),
                    si: f.si,
                    has_si: f.shared,
                };
                sheet.set_formula(f.row, f.col, Some(&formula))?;
            } else {
                sheet.set_formula_text(f.row, f.col, &f.text)?;
            }
        }
        for (local, xml) in &other.elems {
            sheet.set_element(local, xml)?;
        }
    }
    let mut name_edits = Vec::new();
    for (i, (name, text)) in names.iter().zip(name_texts).enumerate() {
        if text != name.text {
            name_edits.push(xlsx_edit::NameText {
                index: i as i64,
                text,
            });
            if name.local_id >= -1 {
                // A name in no scope (an invalid localSheetId) has no address.
                report
                    .names
                    .push(xlsx_model::name_id(&name.sheet, &name.name));
            }
        }
    }
    if !name_edits.is_empty() {
        ws.set_defined_name_texts(&name_edits)?;
        ws.mark_values();
    }
    for (t, text) in tables.iter().zip(&table_texts) {
        ws.set_part_text(&t.part, text)?;
    }
    Ok(report)
}

/// otherElements computes the rewrites another worksheet s needs for e
/// outside its cells (sh.Own its name): the formulas of its conditional
/// formatting and data validations (OtherElements) and of its extension
/// list (OtherExtLst: x14 conditional formats, validations and
/// sparklines, ruling C9), by local name, only those that change, with
/// their stats given to addStats. It writes nothing.
pub(crate) fn other_elements_(
    s: &xlsx_edit::Sheet,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
    add_stats: &mut dyn FnMut(&str, &Stats),
) -> Result<std::collections::BTreeMap<String, String>> {
    let mut elems = BTreeMap::new();
    for local in ["conditionalFormatting", "dataValidations", "extLst"] {
        let Some(xml) = s.element(local)? else {
            continue;
        };
        let (out, stats) = if local == "extLst" {
            other_ext_lst(&xml, sh, e)
        } else {
            other_elements(local, &xml, sh, e)
        }
        .map_err(|err| shift_error(&err, &e.sheet))?;
        add_stats(&sh.own, &stats);
        if out != xml {
            elems.insert(local.to_string(), out);
        }
    }
    Ok(elems)
}

/// shiftError translates a kernel's error: an *Unlexed formula is the
/// op's unreadable target (*edit.Unreadable naming what holds it, ruling
/// C2); any other formula rewrite refusal is a structural refusal; a Refused or an edit.Unreadable stays; any other
/// is content of the sheet's parts the kernel cannot read (a malformed
/// sqref, a VML drawing that is not well formed), which the shift cannot
/// adjust safely: the op's own target is unreadable (contract §10), never
/// an internal error.
pub(crate) fn shift_error(err: &Error, sheet: &str) -> Error {
    if let Some(u) = err.with_as(|u: &Unlexed| xlsx_edit::Unreadable {
        target: u.target.clone(),
        detail: u.message(),
    }) {
        return Error::of(u);
    }
    if let Some(r) = err.with_as(|r: &xlsx_formula::Refusal| Refused {
        construct: format!("a reference ({})", r.reason),
        ..Refused::default()
    }) {
        return r.into();
    }
    if err.find::<Refused>().is_some()
        || err.find::<xlsx_edit::Unreadable>().is_some()
        || err.find::<TooLarge>().is_some()
    {
        return err.clone();
    }
    Error::of(xlsx_edit::Unreadable {
        target: xlsx_model::sheet_id(sheet),
        detail: err.to_string(),
    })
}

/// guardParts checks each relationship separately, including multiple drawings.
pub(crate) fn guard_parts(
    ws: &xlsx_edit::Workspace,
    s: &xlsx_edit::Sheet,
    e: &xlsx_formula::Edit,
) -> Result<()> {
    let sheet_part = s.part_name();
    for source in [sheet_part.clone(), ws.workbook_part()] {
        let rels = ws.package().rels(&source).map_err(|err| {
            Error::of(xlsx_edit::Unreadable {
                target: xlsx_model::sheet_id(&s.name()),
                detail: format!("relationships cannot be read: {err}"),
            })
        })?;
        // Comments come first: their boxes are in the VML drawing, which the
        // refusal would name otherwise. A thread's comment is a note too.
        let mut all = rels.all().to_vec();
        all.sort_by_key(|rel| match () {
            _ if rel.type_.ends_with("/threadedComment") => 0,
            _ if ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_COMMENTS) => 1,
            _ => 2,
        });
        for rel in all {
            let is = |want| ooxml_ctypes::is(&rel.type_, want);
            let text;
            let mut p = Parts::default();
            type Put = for<'a> fn(&mut Parts<'a>, &'a str);
            let mut put: Option<Put> = None;
            if source == sheet_part {
                if is(ooxml_ctypes::REL_PIVOT_TABLE) {
                    p.sheet_rel_types = vec![ooxml_ctypes::REL_PIVOT_TABLE.to_string()];
                }
                if is(ooxml_ctypes::REL_DRAWING) {
                    put = Some(|p, text| p.drawing = text);
                } else if is(ooxml_ctypes::REL_VML_DRAWING) {
                    put = Some(|p, text| p.vml = text);
                } else if is(ooxml_ctypes::REL_COMMENTS) {
                    put = Some(|p, text| p.comments = text);
                } else if rel.type_.ends_with("/threadedComment") {
                    put = Some(|p, text| p.threaded_comments = text);
                }
            } else if is(ooxml_ctypes::REL_PIVOT_CACHE_DEFINITION) {
                put = Some(|p, text| p.pivot_caches = vec![text]);
            } else if is(ooxml_ctypes::REL_EXTERNAL_LINK) {
                put = Some(|p, text| p.external_links = vec![text]);
            }
            if let (Some(put), false) = (put, rel.external()) {
                let part = rels
                    .target_part(&rel)
                    .map_err(|err| errorf!(wrap err; "resolve guard relationship: {err}"))?;
                text = ws.part_text(&part)?;
                put(&mut p, &text);
            }
            guard(&p, &e.sheet, e)?;
        }
    }
    Ok(())
}
