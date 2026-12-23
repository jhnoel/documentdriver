use std::rc::Rc;

/// xfDangling returns the cellXfs indices past the list that a cell,
/// row or column style of input's worksheets parts names, read from the
/// integrity check of those parts (each style is checked against the
/// list there, so nothing scans sheetData a second time): the
/// worksheet.style-range findings' keys. A finding whose key the check
/// dropped (more distinct values in a part than it keeps) sets XFMore;
/// a value that is not an index names no entry an append could take.
/// The append guard asks for it once, at the plan's first cellXfs
/// append, and judges a hit against the workbook as the plan has left
/// it (edit.Workspace.SetDangling; ruling C18).
pub(crate) fn xf_dangling(input: &Rc<Vec<u8>>, parts: &[String]) -> xlsx_edit::Dangling {
    let scope = xlsx_integrity::Scope {
        parts: parts.to_vec(),
        ..Default::default()
    };
    let mut d = xlsx_edit::Dangling::default();
    for k in xlsx_integrity::check_scoped(input, &scope).kinds() {
        if k.kind != xlsx_integrity::WORKSHEET_STYLE {
            continue;
        }
        if k.key.is_empty() {
            d.xf_more = true;
        } else if let Some(i) = xlsx_sml::parse_index(&k.key) {
            d.xf.insert(i);
        }
    }
    d
}
