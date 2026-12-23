use crate::*;
use gostd::Result;

/// Workbook is `xlsx read <file>` with neither --range nor --sheet: the
/// workbook summary.
///
///   - sheets: every <sheet> in tab order (SheetEntry). For a Worksheet,
///     dimension comes from sheet.Head of its text (the cells are not
///     tokenized), and the part is forgotten after (Book.Forget), so the
///     summary holds one sheet's text at a time. A worksheet whose head
///     does not scan gets no dimension and a NoteSheet note; a stored
///     dimension that does not parse as a range likewise. A chartsheet,
///     dialogsheet or macrosheet is listed with a NoteSheetKind note ("a
///     chartsheet has no cells to read"); a MissingSheet with its
///     NoteSheet note from openBook. tables lists Book.Tables names.
///     freeze is sheet.Freeze of the first sheetView (a NoteSheet note
///     when a frozen pane does not parse).
///   - names: every defined name (NameEntry), hidden and _xlnm. ones
///     included, as stored (approved); hidden is definedName@hidden.
///   - tables: every table of every worksheet, in sheet order then
///     relationship order (TableEntry).
///   - hazards: Book.Hazards.
///   - properties: the core properties (coreprops.Read); a part that
///     cannot be read is a NotePart note.
///   - notes: Book.Notes.List().
///
/// Errors: the invalid_document cases of openBook; nothing else fails.
pub fn workbook(input: &(impl opc::Input + ?Sized), opt: &Options) -> Result<WorkbookResult> {
    let b = open_book(&input.shared(), opt)?;
    let res = summary(&b);
    b.close();
    res
}

/// summary is workbook on the open Book.
pub(crate) fn summary(b: &Book) -> Result<WorkbookResult> {
    let mut res = WorkbookResult {
        base: b.base.clone(),
        hazards: b.hazards(),
        properties: properties(b),
        ..WorkbookResult::default()
    };
    let mut persons = None;
    for sh in &b.sheets {
        let id = xlsx_model::sheet_id(&sh.name);
        let note = |reason: &str| b.notes.add(xlsx_model::NOTE_SHEET, &id, reason);
        let mut se = SheetEntry {
            id: id.clone(),
            name: sh.name.clone(),
            state: state_name(&sh.state),
            ..SheetEntry::default()
        };
        match sh.kind {
            SheetKind::Worksheet => match b.sheet_text(sh) {
                Err(_) => note("the worksheet cannot be read"),
                Ok(text) => {
                    match text.text().and_then(xlsx_sheet::read_head) {
                        Err(_) => note("the worksheet cannot be read"),
                        Ok(head) => {
                            // No stored dimension: left out, no note.
                            if head.has_dimension {
                                match xlsx_formula::parse_range(&head.dimension) {
                                    None => note("the stored dimension does not parse"),
                                    Some(r) => se.dimension = xlsx_model::qualified(&sh.name, r),
                                }
                            }
                            let (c, frozen, ok) = xlsx_sheet::freeze(&head);
                            if !ok {
                                note("the frozen pane does not parse");
                            } else if frozen {
                                se.freeze = xlsx_formula::FormulaCell {
                                    row: c.row,
                                    col: c.col,
                                    ..Default::default()
                                }
                                .string();
                            }
                        }
                    }
                    b.forget(sh);
                }
            },
            SheetKind::Chartsheet | SheetKind::Dialogsheet | SheetKind::Macrosheet => b.notes.add(
                xlsx_model::NOTE_SHEET_KIND,
                &id,
                &format!("a {} has no cells to read", sheet_kind_word(sh.kind)),
            ),
            SheetKind::MissingSheet => {}
        }
        for t in b.tables(Some(sh)) {
            se.tables.push(t.name.clone());
            res.tables.push(TableEntry {
                name: t.name,
                sheet: xlsx_model::sheet_id(&t.sheet),
                ref_: xlsx_model::qualified(&t.sheet, t.ref_),
                columns: t.columns,
            });
        }
        if sh.kind == SheetKind::Worksheet {
            se.comments = b.sheet_comments(sh, &mut persons, false).len() as i64;
        }
        res.sheets.push(se);
    }

    for n in &b.names {
        let mut ne = NameEntry {
            name: n.name.clone(),
            refers_to: format!("={}", xlsx_formula::display(&n.text)),
            hidden: n.hidden,
            ..NameEntry::default()
        };
        match n.local {
            -1 => ne.scope = "workbook".to_string(),
            -2 => b.notes.add(
                xlsx_model::NOTE_NAME,
                &format!("name:{}", n.name),
                "the name's sheet scope does not exist",
            ),
            _ => ne.scope = b.sheet_of(n),
        }
        res.names.push(ne);
    }

    res.notes = b.notes.list();
    b.err().map_err(over_limit)?;
    Ok(res)
}

/// sheetKindWord is the noun for a non-worksheet sheet kind's note.
pub(crate) fn sheet_kind_word(k: SheetKind) -> &'static str {
    match k {
        SheetKind::Chartsheet => "chartsheet",
        SheetKind::Dialogsheet => "dialogsheet",
        SheetKind::Macrosheet => "macrosheet",
        _ => "sheet",
    }
}
