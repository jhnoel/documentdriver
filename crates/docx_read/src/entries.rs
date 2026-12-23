use crate::*;
use docx_model::View;
use gostd::json::Value;
use ooxml_tree::Node;

/// paragraphEntries returns the read/find entry of every body paragraph:
/// its index, id (the canonical w14:paraId address), text in view,
/// selectable (current-view) text, equations (as LaTeX, with the content
/// the LaTeX leaves out), style, list label (number)
/// and list membership. Labels and lists are counted as the markup view
/// shows them, whatever view the text is in. match gives each
/// paragraph's text, as read shows it under the paragraph's address, and
/// whether to list it, so equations are converted only for the entries
/// returned.
pub(crate) fn paragraph_entries(
    st: &docx_model::Document,
    opt: &Options,
    match_: &mut dyn FnMut(Node) -> Option<String>,
) -> gostd::Result<Vec<Object>> {
    let markers = st.list_markers(View::All);
    let lists = st.lists(View::All);
    let mut out = Vec::new();
    for p in st.xml.paragraphs() {
        let Some(text) = match_(p.node) else { continue };
        // Only a hit needs the ids.
        let ids = st.para_ids();
        let id = ids.ids.get(&p.node).map(|id| id.id.as_str());
        let mut e = paragraph_entry(p.node, text, id, opt)?;
        e.insert("index".into(), p.index.into());
        if let Some(m) = markers.get(&p.node).filter(|m| !m.is_empty()) {
            e.insert("number".into(), m.as_str().into());
        }
        if let Some(l) = lists.get(&p.node) {
            let list = object! {
                "num_id" => l.id.as_str(),
                "level" => l.level.saturating_add(1),
                "format" => l.format.as_str(),
                "start" => l.start,
                "value" => l.value,
                "continued" => l.continued,
                "continuation_paragraph" => l.continuation,
            };
            e.insert("list".into(), list.into());
        }
        out.push(e);
    }
    Ok(out)
}

/// paragraphEntry is the find entry of paragraph p whose text read shows
/// is text: the text, the selectable text (p's own current text, what
/// select matches) when it differs (in the final view only when the view
/// joins another paragraph's text into p's),
/// the address id when it has one, the paragraph's current equations (as LaTeX,
/// with the content the LaTeX leaves out) and its style. The caller adds
/// what depends on the paragraph's story (a body paragraph's index and
/// list facts, another story's name).
pub(crate) fn paragraph_entry(
    p: Node,
    text: String,
    id: Option<&str>,
    opt: &Options,
) -> gostd::Result<Object> {
    let mut e = Object::new();
    let current = docx_model::paragraph_text(p, View::Current);
    if current != text {
        e.insert("selectable_text".into(), current.into());
    }
    e.insert("text".into(), text.into());
    if let Some(id) = id {
        e.insert("id".into(), id.into());
    }
    let eqs = docx_model::current_equations(p);
    if !eqs.is_empty() {
        let Some(equation) = &opt.equation else {
            return Err(err_no_equation());
        };
        let mut list: Vec<Value> = Vec::with_capacity(eqs.len());
        for (i, eq) in eqs.into_iter().enumerate() {
            let n = i as i64 + 1;
            let (latex, _, losses) = equation(eq);
            let mut entry = object! {
                "index" => n,
                "latex" => latex,
                "display" => docx_model::is_local(eq, "oMathPara"),
                "editable" => eq.parent() == Some(p),
            };
            let lost = docx_view::content_losses(&losses);
            if !lost.is_empty() {
                entry.insert("loss".into(), lost.into());
            }
            if let Some(id) = id {
                entry.insert("id".into(), equation_address(id, n).into());
            }
            list.push(entry.into());
        }
        e.insert("equations".into(), list.into());
    }
    if let Some(s) = docx_model::paragraph_style(p) {
        e.insert("style".into(), s.into());
    }
    Ok(e)
}
