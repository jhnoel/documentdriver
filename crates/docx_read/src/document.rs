use crate::*;
use docx_model::{RevWrap, View};
use gostd::json::Value;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// readDocument is the document read kind (api.rs typed_read "document"):
/// the agent markup of the view, with the style catalog, tables, sections,
/// equations, selections, assets and comment threads it refers to.
/// viewName is the --view value ("" for none).
pub(crate) fn read_document(
    st: &Rc<docx_model::Document>,
    view_name: &str,
    opt: &Options,
) -> gostd::Result<Object> {
    let v = docx_view::named(view_name).map_err(|err| cli::wrap(cli::CODE_USAGE, "--view", err))?;
    let view_opt = docx_view::Options {
        equation: opt.equation.clone(),
        section_inventory: true,
        ..Default::default()
    };
    let rendered = docx_view::render_agent(st, v, &view_opt).map_err(math_err)?;
    note_measure_faults(st);
    note_outside_runs(st);
    note_box_copies(st);
    let mut value = inspection_header(st.para_ids().repairs + story_id_repairs(st));
    let mut set = |key: &str, v: Value| {
        value.insert(key.to_string(), v);
    };
    set("kind", "document".into());
    set("view", view_or(view_name).into());
    set("properties", properties(&st.pkg).into());
    if let Some(on) = even_and_odd(st) {
        set("even_and_odd", on.into());
    }

    let styles = docx_view::load_styles(&st.pkg);
    let catalog = styles.catalog();
    let def = styles.default_paragraph_style();
    let mut other: Vec<Value> = Vec::new();
    let mut kept = Object::new();
    for (id, css) in catalog {
        if rendered.style_ids.contains_key(&id) || def == Some(id.as_str()) {
            kept.insert(id, css.into());
        } else {
            other.push(id.into());
        }
    }
    value.extend(tables(st)?);
    let mut set = |key: &str, v: Value| {
        value.insert(key.to_string(), v);
    };
    set("sections", sections(st, v == docx_view::View::Original));
    set("styles", kept.into());
    if let Some(def) = def {
        set("default_style", def.into());
    }
    if !other.is_empty() {
        set("other_styles", other.into());
    }
    let eqs = equation_descriptors(st);
    if !eqs.is_empty() {
        set("equations", eqs.into());
    }
    let sel = selections(st, model_view(view_name));
    if !sel.is_empty() {
        set("selection_space", selection_space().into());
        set("selections", object! { "paragraphs" => sel }.into());
    }
    let mut markup = None;
    let assets = docx_model::assets(&st.pkg, false);
    if !assets.is_empty() {
        let aliases = docx_model::aliases(&assets);
        // Whether the markup names an asset.
        if rendered.sources.keys().any(|src| aliases.contains_key(src)) {
            markup = Some(docx_view::alias_sources(&rendered.html, &aliases));
        }
        set("assets", asset_manifest(&assets, true, false).into());
    }
    set(
        "markup",
        markup
            .unwrap_or_else(|| Rc::unwrap_or_clone(rendered).html)
            .into(),
    );
    match comment_threads(st) {
        Err(msg) => st.pkg.note(
            &comment_part_name(&st.pkg, ooxml_ctypes::REL_COMMENTS),
            &msg,
        ),
        Ok(threads) if !threads.is_empty() => {
            set("selection_space", selection_space().into());
            set("comments", threads.into());
        }
        Ok(_) => {}
    }
    Ok(value)
}

/// tables lists the tables of the body with their addresses (tables), and
/// the properties their cells share (shared_cell_properties); a table it
/// leaves out has a note.
pub(crate) fn tables(st: &docx_model::Document) -> gostd::Result<Object> {
    let mut value = object! { "tables" => docx_view::agent_table_inventory(&st.xml) };
    for at in docx_view::hidden_tables(&st.xml) {
        st.pkg.note(&at, "the table is inside a text box, which the markup shows without table addresses, or inside other content read leaves out (a run); it is not listed and the table operations do not edit it");
    }
    share_cell_properties(&mut value)?;
    Ok(value)
}

/// sections lists the sections with their addresses, as they are or, with
/// original, as rejecting every tracked change leaves them.
pub(crate) fn sections(st: &docx_model::Document, original: bool) -> Value {
    docx_view::prune_empty(section_inventory(st, original).into())
}

/// mathErr maps the view's missing-converter error to the read side's.
pub(crate) fn math_err(err: gostd::Error) -> gostd::Error {
    if err.is(&docx_view::err_no_equation()) {
        err_no_equation()
    } else {
        err
    }
}

/// viewOr returns view v, or markup when v is empty.
pub(crate) fn view_or(v: &str) -> &str {
    if v.is_empty() { "markup" } else { v }
}

/// inspectionHeader is the inspection envelope: how many paragraph ids
/// are assigned, not yet stored in the file.
pub(crate) fn inspection_header(repairs: i64) -> Object {
    object! { "id_repairs_needed" => repairs }
}

/// story_id_repairs is how many paragraphs of the headers, footers and notes
/// have an id the file does not store, with a note for each whose stored one
/// is not an id.
fn story_id_repairs(st: &Rc<docx_model::Document>) -> i64 {
    let mut n = 0;
    for p in docx_view::story_paragraphs(st) {
        n += i64::from(p.repaired || p.unstable);
        if p.unstable {
            st.note_unstable_id(p.node, &p.id);
        }
    }
    n
}

/// selectionSpace returns the selection space descriptor object.
pub(crate) fn selection_space() -> Object {
    object! { "view" => "final", "offset_unit" => "unicode_scalar" }
}

/// equationDescriptors lists the current equations of every paragraph of
/// the body and then of its text boxes by address and editability
/// (commands/equations.rs descriptors).
pub(crate) fn equation_descriptors(st: &docx_model::Document) -> Vec<Value> {
    let ids = st.para_ids();
    let mut out = Vec::new();
    let mut paras = nodes_of(st.xml.paragraphs());
    paras.extend(box_paragraphs(st.xml.body(), &paras, View::All));
    for p in paras {
        let id = ids.ids.get(&p).map(|id| id.id.as_str());
        for (i, eq) in docx_model::current_equations(p).into_iter().enumerate() {
            let mut e = object! {
                "display" => docx_model::is_local(eq, "oMathPara"),
                "editable" => eq.parent() == Some(p),
                "at" => opt_value(id),
            };
            if let Some(id) = id {
                e.insert("id".into(), equation_address(id, i as i64 + 1).into());
            }
            out.push(e.into());
        }
    }
    out
}

/// EquationAddress is the address of the n-th equation (from 1) of the
/// paragraph with id para.
pub fn equation_address(para: &str, n: i64) -> String {
    format!("{para}/equation:{n}")
}

/// complexLocals are the elements that make a paragraph's HTML text differ
/// from its selectable text.
pub(crate) static COMPLEX_LOCALS: &[&str] = &[
    "oMath",
    "oMathPara",
    "drawing",
    "pict",
    "tab",
    "ptab",
    "br",
    "footnoteReference",
    "endnoteReference",
    "fldChar",
    "fldSimple",
    "AlternateContent",
    // A note's mark, which the markup shows as a placeholder.
    "footnoteRef",
    "endnoteRef",
    // Leaves the text model counts that the HTML does not show as text.
    "cr",
    "sym",
    "softHyphen",
    "object",
    "contentPart",
    "pgNum",
    "dayShort",
    "dayLong",
    "monthShort",
    "monthLong",
    "yearShort",
    "yearLong",
];

/// selections gives the exact selectable (final-view) text of every
/// paragraph read shows with an address whose HTML text is ambiguous: one
/// with revisions, generated objects or boundaries (commands/reading.rs
/// selections). The body's come first, in document order, then those of
/// the text boxes, headers, footers, footnotes and endnotes in find's
/// order (shownStoryParagraphs in view v); docxdriver lists the body's alone.
pub(crate) fn selections(st: &Rc<docx_model::Document>, v: View) -> Vec<Value> {
    let ids = st.para_ids();
    let pair = |id: &str, p: Node| -> Value {
        vec![id.to_string(), current_text(&docx_model::build_segments(p))].into()
    };
    let mut out = Vec::new();
    for p in st.xml.paragraphs() {
        if !ambiguous_text(p.node) {
            continue;
        }
        if let Some(id) = ids.ids.get(&p.node) {
            out.push(pair(&id.id, p.node));
        }
    }
    let stories = shown_story_paragraphs(st, &st.xml, v);
    if stories.is_empty() {
        return out;
    }
    let mut addr: HashMap<Node, String> = docx_view::story_paragraphs(st)
        .into_iter()
        .map(|p| (p.node, p.id))
        .collect();
    addr.extend(ids.ids.iter().map(|(&p, id)| (p, id.id.clone())));
    for p in stories {
        if let Some(id) = addr.get(&p.node)
            && ambiguous_text(p.node)
        {
            out.push(pair(id, p.node));
        }
    }
    out
}

/// ambiguousText reports whether paragraph p's HTML text may differ from
/// its selectable text: it holds a revision or one of the complexLocals.
pub(crate) fn ambiguous_text(p: Node) -> bool {
    let mut ambiguous = false;
    p.walk(&mut |n| {
        if ambiguous {
            return false;
        }
        ambiguous = n != p
            && docx_model::is_element(n)
            && (docx_model::is_rev_ins(n)
                || docx_model::is_rev_del(n)
                || COMPLEX_LOCALS.iter().any(|l| docx_model::is_local(n, l)));
        !ambiguous
    });
    ambiguous
}

/// modelView is the read model's view of a --view name: markup (or none)
/// shows all, final the current text, original the baseline.
pub(crate) fn model_view(name: &str) -> View {
    match name {
        "final" => View::Current,
        "original" => View::Baseline,
        _ => View::All,
    }
}

/// currentText returns the segments' text excluding deleted segments.
pub(crate) fn current_text(segs: &[docx_model::Segment]) -> String {
    segs.iter()
        .filter(|s| s.wrap != RevWrap::WrapDel)
        .map(|s| &*s.text)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Addresses, order, whitespace and the final selection space in every view.
    #[test]
    fn selection_pairs() {
        let b = testdoc::doc_only(
            r#"<w:p w14:paraId="0000000A"><w:r><w:t>α</w:t><w:tab/></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:br/></w:r></w:p>"#,
        );
        for v in ["markup", "final", "original"] {
            let got = read(&b, "document", v, &Options::default()).unwrap();
            let want: Value = vec![vec!["0000000A", "α\t"], vec!["0000000B", "\n"]].into();
            assert_eq!(got.value["selections"].get("paragraphs"), Some(&want));
        }
    }
}
