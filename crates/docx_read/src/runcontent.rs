use std::rc::Rc;

/// outsideRunNote is the note at a paragraph holding run content outside
/// a run, which read does not show and find does not count (ruling B76
/// (d), contract §10).
pub(crate) const OUTSIDE_RUN_NOTE: &str = "content outside a run is not shown";

/// noteOutsideRuns notes, once at each, the addressed paragraphs of the
/// body and of the headers, footers and notes that hold run content
/// outside a run (model.HasContentOutsideRun). The bytes stay as they are.
pub(crate) fn note_outside_runs(st: &Rc<docx_model::Document>) {
    let ids = st.para_ids();
    for p in st.xml.paragraphs() {
        if let Some(id) = ids.ids.get(&p.node)
            && docx_model::has_content_outside_run(p.node)
        {
            st.pkg.note(&id.id, OUTSIDE_RUN_NOTE);
        }
    }
    for p in docx_view::story_paragraphs(st) {
        if !p.comment && docx_model::has_content_outside_run(p.node) {
            st.pkg.note(&p.id, OUTSIDE_RUN_NOTE);
        }
    }
}
