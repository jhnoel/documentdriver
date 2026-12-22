use std::collections::HashSet;

/// measureRels are the relationship types of the main document's parts
/// whose lengths read shows beside its own and the styles': headers,
/// footers, footnotes and endnotes.
pub(crate) static MEASURE_RELS: &[&str] = &[
    ooxml_ctypes::REL_HEADER,
    ooxml_ctypes::REL_FOOTER,
    ooxml_ctypes::REL_FOOTNOTES,
    ooxml_ctypes::REL_ENDNOTES,
];

/// noteMeasureFaults notes, at each part read shows lengths from (the
/// main document, its styles, headers, footers and notes), every length
/// or percentage left out because its value is in no form its schema
/// type allows (view.MeasureFaults).
pub(crate) fn note_measure_faults(st: &docx_model::Document) {
    let pkg = &st.pkg;
    let main = pkg.document_part_name();
    let note = |name: &str, x: &docx_model::XML| {
        for r in docx_view::measure_faults(x.root()) {
            pkg.note(name, &r);
        }
    };
    note(&main, &st.xml);
    let styles = pkg.styles_part_name();
    if let Some(x) = pkg.part(&styles) {
        note(&styles, &x);
    }
    let mut seen: HashSet<String> = HashSet::new();
    for r in pkg.rels(&main).iter() {
        if r.external() || !MEASURE_RELS.iter().any(|t| ooxml_ctypes::is(&r.type_, t)) {
            continue;
        }
        let name = docx_model::resolve_rel_target(&main, &r.target);
        if seen.contains(&name) {
            continue;
        }
        if let Some(x) = pkg.part(&name) {
            note(&name, &x);
        }
        seen.insert(name);
    }
}
