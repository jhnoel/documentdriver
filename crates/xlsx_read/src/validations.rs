use crate::*;
use xlsx_sheet::SheetBox;

impl Book {
    /// validations returns the entries of the sheet's data validations (the
    /// dataValidations element at the Index's span of text) that have a
    /// cell in rows r1..r2, columns c1..c2, each at its whole sqref, in
    /// document order. Left out, each with a NoteValidation note: a
    /// validation whose sqref does not parse, whose type, operator or error
    /// style is not a value of its schema enumeration, or that holds markup
    /// the tool does not model (Validation.Opaque); every validation of the
    /// extension list (x14) that meets the rectangle, which is read-only;
    /// and every validation when the element cannot be read or the sheet
    /// has more than one. The second result holds each entry's areas, for
    /// the read's cut.
    pub(crate) fn validations(
        &self,
        sh: &SheetInfo,
        text: &str,
        ix: &xlsx_sheet::Index,
        r1: i64,
        c1: i64,
        r2: i64,
        c2: i64,
    ) -> (Vec<ValidationEntry>, Vec<Vec<SheetBox>>) {
        let mut out = Vec::new();
        let mut areas = Vec::new();
        let (spans, exts) = ix.validation_spans();
        let rect = SheetBox { r1, c1, r2, c2 };
        let id = xlsx_model::sheet_id(&sh.name);
        let note = |at: &str, reason: &str| self.notes.add(xlsx_model::NOTE_VALIDATION, at, reason);
        let mut items = Vec::new();
        match spans[..] {
            [] => {}
            [span] => match xlsx_sheet::read_validations(span_text(text, span)) {
                Ok(list) => items = list.items,
                Err(_) => note(
                    &id,
                    "the sheet's data validations cannot be read; they are left out",
                ),
            },
            _ => note(
                &id,
                "the sheet has more than one dataValidations element; its data validations are left out",
            ),
        }
        for v in items {
            if !v.areas_ok {
                note(
                    &id,
                    "a data validation whose range does not parse is left out",
                );
                continue;
            }
            if !meets(&v.areas, rect) {
                continue;
            }
            let at = sqref_at(&sh.name, &v.areas);
            if v.opaque {
                note(
                    &at,
                    "the data validation holds markup the tool does not model (such as an x12ac:list); it is left out",
                );
                continue;
            }
            match validation_entry(&at, &v) {
                None => note(
                    &at,
                    "the data validation's type, operator or error style is not a schema value; it is left out",
                ),
                Some(e) => {
                    out.push(e);
                    areas.push(v.areas);
                }
            }
        }
        for x in exts {
            let Ok(sqrefs) = xlsx_sheet::x14_validation_sqrefs(span_text(text, x)) else {
                continue; // the sheet scanned, so this does not happen
            };
            for sq in sqrefs {
                match xlsx_sheet::sqref_boxes(&sq) {
                    None => note(
                        &id,
                        "an extension-list (x14) data validation is read-only and left out",
                    ),
                    Some(boxes) if meets(&boxes, rect) => note(
                        &sqref_at(&sh.name, &boxes),
                        "an extension-list (x14) data validation, such as a list from another sheet in an Excel 2010 file, is read-only and left out",
                    ),
                    Some(_) => {}
                }
            }
        }
        (out, areas)
    }
}

/// span_text is the text of a span of the Index.
pub(crate) fn span_text(text: &str, span: [i64; 2]) -> &str {
    text.get(span[0] as usize..span[1] as usize).unwrap_or("")
}

/// meets reports whether any of boxes shares a cell with rect.
pub(crate) fn meets(boxes: &[SheetBox], rect: SheetBox) -> bool {
    boxes.iter().any(|a| a.meets(rect))
}

/// SqrefAt is the address read shows for a validation's areas on sheet:
/// the first area sheet-qualified and each other one after a space,
/// unqualified and without "$" ("Budget!A1:A10 C1 D2:E3"), the form
/// range.set_validation takes in at.
pub fn sqref_at(sheet_name: &str, areas: &[SheetBox]) -> String {
    xlsx_formula::sheet_prefix(sheet_name, "") + &xlsx_sheet::sqref_text(areas)
}

/// validationEntry converts v to its entry at at: enumerations through
/// sheet.ShownEnum (an absent type is "none", the schema default),
/// formulas as "=" and formula.Display of the stored text, a list
/// formula ListFormula writes as items, texts and true booleans as
/// stored. None when an enumerated value is not a schema value.
pub(crate) fn validation_entry(at: &str, v: &xlsx_sheet::Validation) -> Option<ValidationEntry> {
    let shown = |typ: &str, stored: &str| {
        if stored.is_empty() {
            Some(String::new())
        } else {
            xlsx_sheet::shown_enum(typ, stored)
        }
    };
    let typ = if v.type_.is_empty() { "none" } else { &v.type_ };
    let mut e = ValidationEntry {
        at: at.into(),
        type_: xlsx_sheet::shown_enum(xlsx_sheet::TYPE_ENUM, typ)?,
        operator: shown(xlsx_sheet::OPERATOR_ENUM, &v.operator)?,
        allow_blank: v.allow_blank,
        show_drop_down: v.show_drop_down,
        show_input_message: v.show_input_message,
        show_error_message: v.show_error_message,
        ..ValidationEntry::default()
    };
    let style = shown(xlsx_sheet::ERROR_STYLE_ENUM, &v.error_style)?;
    match xlsx_sheet::list_items(&v.formula1) {
        Some(items) if typ == "list" => e.items = items,
        _ if !v.formula1.is_empty() => {
            e.formula1 = format!("={}", xlsx_formula::display(&v.formula1))
        }
        _ => {}
    }
    if !v.formula2.is_empty() {
        e.formula2 = format!("={}", xlsx_formula::display(&v.formula2));
    }
    if !v.prompt_title.is_empty() || !v.prompt.is_empty() {
        e.prompt = Some(ValidationPrompt {
            title: v.prompt_title.clone(),
            text: v.prompt.clone(),
        });
    }
    if !style.is_empty() || !v.error_title.is_empty() || !v.error.is_empty() {
        e.error = Some(ValidationAlert {
            style,
            title: v.error_title.clone(),
            text: v.error.clone(),
        });
    }
    Some(e)
}
