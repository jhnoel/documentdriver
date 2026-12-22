use crate::*;
use gostd::json::Value;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// propChanges are the property-change record elements.
pub(crate) static PROP_CHANGES: &[&str] = &[
    "rPrChange",
    "pPrChange",
    "sectPrChange",
    "tblPrChange",
    "trPrChange",
    "tcPrChange",
    "tblGridChange",
    "numberingChange",
];

/// revisionKind is the kind name of a revision element by its local name,
/// and false for other elements.
pub(crate) fn revision_kind(n: Node) -> Option<&'static str> {
    if !docx_model::is_element(n) {
        return None;
    }
    let l = n.local();
    (is_content_change(l) || PROP_CHANGES.contains(&l)).then_some(l)
}

/// Whether kind is an insertion, a deletion or a move, not a property change.
fn is_content_change(kind: &str) -> bool {
    matches!(kind, "ins" | "del" | "moveFrom" | "moveTo")
}

/// revisionEntry is one listed revision: its attributes, its paragraph's
/// part-local index, locator and text, and (not printed) the revision
/// element and its paragraph (nil for a table row's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RevisionEntry {
    pub(crate) id: String,
    pub(crate) kind: &'static str,
    pub(crate) author: String,
    pub(crate) date: String,
    pub(crate) paragraph: i64,
    pub(crate) locator: String,
    pub(crate) text: String,
    pub(crate) node: Node,
    pub(crate) para: Option<Node>,
}

/// entryFor returns a revision entry from node n's revision attributes;
/// para is the paragraph holding n, nil for a row revision.
pub(crate) fn entry_for(
    n: Node,
    para: Option<Node>,
    kind: &'static str,
    paragraph: i64,
    locator: String,
    text: String,
) -> RevisionEntry {
    RevisionEntry {
        id: docx_model::attr_or(n, "id").into_owned(),
        kind,
        author: docx_model::attr_or(n, "author").into_owned(),
        date: docx_model::attr_or(n, "date").into_owned(),
        paragraph,
        locator,
        text,
        node: n,
        para,
    }
}

/// collectRevisions lists the tracked changes of the story paragraphs
/// under container: content wrappers (with their all-view span and text),
/// paragraph-mark insertions and deletions, property changes, then table
/// row insertions and deletions.
pub(crate) fn collect_revisions(container: Node) -> Vec<RevisionEntry> {
    let mut out = Vec::new();
    for p in docx_model::paragraphs_in(container) {
        let segs = docx_model::build_segments(p.node);
        let loc = |a: i64, b: i64| format!("p{}:{a}-{b}", p.index);
        let wrappers = docx_model::descendants(p.node, &mut |n| {
            (docx_model::is_rev_ins(n) || docx_model::is_rev_del(n))
                && !docx_model::inside_p_pr(n, p.node)
        });
        // The span and text of the segments inside each wrapper.
        let mut inside: HashMap<Node, Option<(i64, i64, String)>> =
            wrappers.iter().map(|&w| (w, None)).collect();
        if !wrappers.is_empty() {
            for s in &segs {
                for n in
                    std::iter::successors(Some(s.leaf), |n| n.parent()).take_while(|&n| n != p.node)
                {
                    if let Some(span) = inside.get_mut(&n) {
                        let (start, end, text) =
                            span.get_or_insert_with(|| (s.start, s.end, String::new()));
                        *start = (*start).min(s.start);
                        *end = (*end).max(s.end);
                        text.push_str(&s.text);
                    }
                }
            }
        }
        for w in wrappers {
            let (start, end, text) = inside.remove(&w).flatten().unwrap_or_default();
            let fallback = if docx_model::is_rev_ins(w) {
                "ins"
            } else {
                "del"
            };
            let kind = revision_kind(w).unwrap_or(fallback);
            out.push(entry_for(
                w,
                Some(p.node),
                kind,
                p.index,
                loc(start, end),
                text,
            ));
        }
        for m in [
            docx_model::paragraph_mark_ins(p.node),
            docx_model::paragraph_mark_del(p.node),
        ]
        .into_iter()
        .flatten()
        {
            let kind = revision_kind(m).unwrap_or("ins");
            let n = docx_model::all_text(&segs).chars().count() as i64;
            out.push(entry_for(
                m,
                Some(p.node),
                kind,
                p.index,
                loc(n, n),
                String::new(),
            ));
        }
        let props = docx_model::descendants(p.node, &mut |n| {
            revision_kind(n).is_some_and(|k| !is_content_change(k))
        });
        for n in props {
            let kind = revision_kind(n).unwrap_or_default();
            out.push(entry_for(
                n,
                Some(p.node),
                kind,
                p.index,
                loc(0, 0),
                String::new(),
            ));
        }
    }
    for row in docx_model::descendants(container, &mut |n| docx_model::is_w(n, "tr")) {
        if let Some(m) = docx_model::row_revision(row) {
            let kind = revision_kind(m).unwrap_or("ins");
            out.push(entry_for(m, None, kind, 0, "row".into(), String::new()));
        }
    }
    out
}

/// listRevisions is the revisions read kind: the body's tracked changes,
/// then those of every header and footer part the sections use
/// (view.ChromePartNames, the order the markup and the revision address
/// resolver use), then those of the footnotes and endnotes read shows
/// (view.NotesShown), each with its part and, for a note's, the address
/// read shows it under (paragraph). Each is listed under the number read's
/// markup shows (ruling B46): its stored id, with "~k" for the kth entry
/// with that id. The notes are rendered only when a notes part holds a
/// revision element, so a document without note revisions lists exactly
/// what it listed before.
pub(crate) fn list_revisions(
    st: &Rc<docx_model::Document>,
    opt: &Options,
) -> gostd::Result<Object> {
    let (pkg, x) = (&st.pkg, &st.xml);
    let shown = if notes_have_revisions(pkg) {
        let view_opt = docx_view::Options {
            equation: opt.equation.clone(),
            section_inventory: true,
        };
        Some(docx_view::notes_shown_of(st, &view_opt).map_err(math_err)?)
    } else {
        None
    };
    let number: Box<dyn Fn(Node) -> String + '_> = match &shown {
        Some(shown) => Box::new(|n| shown.number(n)),
        None => {
            let numbers = docx_view::story_revision_numbers(pkg, x);
            Box::new(move |n| numbers.of(n))
        }
    };
    // The listing of one revision: part when it is not the body's, at when
    // the address of its paragraph is known.
    let entry = |e: RevisionEntry, part: &str, at: String| {
        let mut o = object! {
            "id" => format!("revision:{}", number(e.node)), "kind" => e.kind, "author" => e.author, "date" => e.date,
            "paragraph_index" => e.paragraph, "locator" => e.locator, "text" => e.text,
        };
        if !part.is_empty() {
            o.insert("part".into(), part.into());
        }
        if !at.is_empty() {
            o.insert("paragraph".into(), at.into());
        }
        Value::Object(o)
    };
    let root = |name: &str| pkg.part(name).and_then(|px| px.root());
    let mut revisions: Vec<Value> = Vec::new();
    if let Some(b) = x.body() {
        revisions.extend(
            collect_revisions(b)
                .into_iter()
                .map(|e| entry(e, "", String::new())),
        );
    }
    for name in docx_view::chrome_part_names(pkg, x) {
        let Some(root) = root(&name) else { continue };
        revisions.extend(
            collect_revisions(root)
                .into_iter()
                .map(|e| entry(e, &name, String::new())),
        );
    }
    let Some(shown) = &shown else {
        return Ok(object! { "revisions" => revisions });
    };
    let ids: HashMap<Node, String> = docx_view::story_paragraphs(st)
        .into_iter()
        .map(|p| (p.node, p.id))
        .collect();
    let refs = note_reference_paragraphs(st);
    for name in [FOOTNOTES_PART, ENDNOTES_PART] {
        let Some(root) = root(name) else { continue };
        for e in collect_revisions(root) {
            if shown.holds(e.node) {
                let at = note_revision_location(&ids, &refs, e.node, e.para);
                revisions.push(entry(e, name, at));
            }
        }
    }
    Ok(object! { "revisions" => revisions })
}

/// noteRevisionLocation returns the address read shows a note paragraph
/// under (ruling B38): its own address when it has one (ids, from
/// view.StoryParagraphs), else that of the body paragraph holding the
/// first reference to the note holding rev (refs,
/// noteReferenceParagraphs), "" when neither exists.
pub(crate) fn note_revision_location(
    ids: &HashMap<Node, String>,
    refs: &HashMap<String, String>,
    rev: Node,
    paragraph: Option<Node>,
) -> String {
    if let Some(id) = paragraph.and_then(|p| ids.get(&p)) {
        return id.clone();
    }
    std::iter::successors(Some(rev), |n| n.parent())
        .find(|&n| docx_model::is_w(n, "footnote") || docx_model::is_w(n, "endnote"))
        .and_then(|n| refs.get(&format!("{}\0{}", n.local(), docx_model::attr_or(n, "id"))))
        .cloned()
        .unwrap_or_default()
}

/// noteReferenceParagraphs maps each note a body reference names ("footnote"
/// or "endnote", a NUL and the note id) to the address of the body
/// paragraph holding its first reference in document order, in one walk
/// of the main document.
pub(crate) fn note_reference_paragraphs(st: &docx_model::Document) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(body) = st.xml.body() else {
        return out;
    };
    let ids = st.para_ids();
    body.walk(&mut |n| {
        let kind = if docx_model::is_w(n, "footnoteReference") {
            "footnote"
        } else if docx_model::is_w(n, "endnoteReference") {
            "endnote"
        } else {
            return true;
        };
        let key = format!("{kind}\0{}", docx_model::attr_or(n, "id"));
        if out.contains_key(&key) {
            return true;
        }
        let para =
            std::iter::successors(n.parent(), |p| p.parent()).find(|&p| docx_model::is_w(p, "p"));
        if let Some(a) = para.and_then(|p| ids.ids.get(&p)) {
            out.insert(key, a.id.clone());
        }
        true
    });
    out
}

/// notesHaveRevisions reports whether the footnotes or endnotes part
/// holds a revision element (revisionKind), without rendering.
pub(crate) fn notes_have_revisions(pkg: &docx_model::Package) -> bool {
    [FOOTNOTES_PART, ENDNOTES_PART].into_iter().any(|name| {
        let mut found = false;
        if let Some(root) = pkg.part(name).and_then(|px| px.root()) {
            root.walk(&mut |n| {
                found = found || revision_kind(n).is_some();
                !found
            });
        }
        found
    })
}
