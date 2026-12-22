use crate::*;
use std::collections::HashSet;
use vsdx_inherit::{Resolver, Shape};

/// textOfInto is textOf building the formats in form (formatsInto),
/// which a page walk reuses for every shape.
pub(crate) fn text_of_into(o: &Object, r: &Resolver, s: &Shape, form: &mut vsdx_text::Formats) {
    let (Some(node), origin) = r.text(Some(s)) else {
        return;
    };
    let (body, _) = vsdx_text::parse(node);
    let have = formats_into(r, s, form);
    o.html.replace(vsdx_text::render(&body, form, &o.id));
    o.text.replace(vsdx_text::plain(&body));
    o.has_text.set(true);
    set_origin(o, "html", origin);
    o.omitted
        .borrow_mut()
        .extend(missing_row_notes(&body, form, &have));
}

/// missingRowNotes returns one omission on html for each Character or
/// Paragraph row IX that a cp or pp marker of body names and no sheet
/// of the shape's chain stores (neither a key of form nor in have, the
/// style-only rows), in the order the text names them, each once.
pub(crate) fn missing_row_notes(
    body: &vsdx_text::Body,
    form: &vsdx_text::Formats,
    have: &FormatRows,
) -> Vec<Omission> {
    let mut out = Vec::new();
    let (mut seen_char, mut seen_para) = (HashSet::new(), HashSet::new());
    for p in &body.paras {
        if p.pp >= 0
            && !form.para.contains_key(&p.pp)
            && !have.para.contains(&p.pp)
            && seen_para.insert(p.pp)
        {
            out.push(missing_row_note(vsdx_vsd::SECTION_PARAGRAPH, p.pp));
        }
        for run in &p.runs {
            if run.cp >= 0
                && !form.char.contains_key(&run.cp)
                && !have.char.contains(&run.cp)
                && seen_char.insert(run.cp)
            {
                out.push(missing_row_note(vsdx_vsd::SECTION_CHARACTER, run.cp));
            }
        }
    }
    out
}

/// missingRowNote returns the omission on html for row ix of section,
/// which the text names and no sheet stores.
pub(crate) fn missing_row_note(section: &str, ix: i64) -> Omission {
    Omission {
        prop: "html".into(),
        reason: format!("{section} row {ix} the text names is not stored: its format is not shown"),
    }
}
