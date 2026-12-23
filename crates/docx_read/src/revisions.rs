use crate::*;
use gostd::json::Value;
use ooxml_tree::Node;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

/// propChanges are the property-change record elements and the marks of
/// inserted, deleted and merged cells.
pub(crate) static PROP_CHANGES: &[&str] = &[
    "rPrChange",
    "pPrChange",
    "sectPrChange",
    "tblPrChange",
    "trPrChange",
    "tcPrChange",
    "tblGridChange",
    "numberingChange",
    "tblPrExChange",
    "cellIns",
    "cellDel",
    "cellMerge",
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
/// element and its paragraph (nil for one that belongs to no paragraph).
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
/// para is the paragraph holding n, nil for a change of a table or section.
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
/// row insertions and deletions, then the other changes of tables and
/// sections (revise.StructureRevisions): the elements and the order of
/// revise.Revisions.
pub(crate) fn collect_revisions(container: Node) -> Vec<RevisionEntry> {
    let mut out = Vec::new();
    let boxes = docx_model::find_text_boxes(container);
    for p in docx_revise::paragraphs(container, &boxes) {
        let segs = docx_model::build_segments(p.node);
        let loc = |a: i64, b: i64| format!("p{}:{a}-{b}", p.index);
        let wrappers = docx_revise::own(p.node, &boxes, &mut |n| {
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
        let props = docx_revise::own(p.node, &boxes, &mut |n| {
            revision_kind(n).is_some_and(|k| k.ends_with("Change") && k != "tblPrExChange")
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
        if let Some(m) = docx_revise::numbering_mark(p.node) {
            out.push(entry_for(
                m,
                Some(p.node),
                m.local(),
                p.index,
                "numbering".into(),
                String::new(),
            ));
        }
    }
    for row in docx_revise::shown(container, &boxes, &mut |n| docx_model::is_w(n, "tr")) {
        for m in docx_model::row_revisions(row) {
            let row = "row".to_string();
            out.push(entry_for(m, None, m.local(), 0, row, String::new()));
        }
    }
    for n in docx_revise::structure_revisions(container, &boxes) {
        let locator = structure_locator(n.local()).unwrap_or_default().into();
        out.push(entry_for(n, None, n.local(), 0, locator, String::new()));
    }
    out
}

/// structureLocators are the locators of the changes that belong to no
/// paragraph: what each changes.
fn structure_locator(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "tblPrChange" | "tblGridChange" => "table",
        "tblPrExChange" | "trPrChange" => "row",
        "tcPrChange" | "cellIns" | "cellDel" | "cellMerge" => "cell",
        "sectPrChange" => "section",
        _ => return None,
    })
}

/// structureAddress returns the address of what a change of a body table,
/// row, cell or section applies to (tables: view.TablePositions, made when
/// first asked for), and "" for another change, or for a table outside the
/// body or a row or cell in a content control, which have none.
fn structure_address(
    st: &docx_model::Document,
    tables: &OnceCell<HashMap<Node, String>>,
    rev: Node,
) -> String {
    // The change is in the properties of what it applies to.
    let Some(props) = rev.parent() else {
        return String::new();
    };
    if docx_model::is_w(rev, "sectPrChange") {
        let id =
            boundary_paragraph(props).and_then(|p| st.para_ids().ids.get(&p).map(|a| a.id.clone()));
        return match id {
            Some(id) => format!("section:{id}"),
            None if docx_model::is_w(props.parent(), "body") => "section:final".into(),
            None => String::new(),
        };
    }
    if structure_locator(rev.local()).is_none() && !docx_model::is_w(props, "trPr") {
        return String::new();
    }
    let tables = tables.get_or_init(|| docx_view::table_positions(&st.xml));
    let at = props.parent().and_then(|n| tables.get(&n));
    at.cloned().unwrap_or_default()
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
/// what it listed before. A change of a body table, row, cell or section
/// has the address of what it changed (at, structureAddress), one in a text
/// box the address of its paragraph there (paragraph, box_address).
pub(crate) fn list_revisions(
    st: &Rc<docx_model::Document>,
    opt: &Options,
) -> gostd::Result<Object> {
    let (pkg, x) = (&st.pkg, &st.xml);
    let shown = if notes_have_revisions(pkg) {
        let view_opt = docx_view::Options {
            equation: opt.equation.clone(),
            section_inventory: true,
            ..Default::default()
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
    let tables = OnceCell::new();
    let story = OnceCell::new();
    let entry = |e: RevisionEntry, part: &str, at: String| {
        let mut o = object! {
            "id" => format!("revision:{}", number(e.node)), "kind" => cli::snake(e.kind), "author" => e.author, "date" => e.date,
            "paragraph_index" => e.paragraph, "locator" => e.locator, "text" => e.text,
        };
        if part.is_empty() {
            let at = structure_address(st, &tables, e.node);
            if !at.is_empty() {
                o.insert("at".into(), at.into());
            }
        } else {
            o.insert("part".into(), docx_model::rooted(part).into());
        }
        if !at.is_empty() {
            o.insert("paragraph".into(), at.into());
        }
        Value::Object(o)
    };
    let root = |name: &str| pkg.part(name).and_then(|px| px.root());
    let mut revisions: Vec<Value> = Vec::new();
    if let Some(b) = x.body() {
        revisions.extend(collect_revisions(b).into_iter().map(|e| {
            let at = box_address(st, &story, e.para);
            entry(e, "", at)
        }));
    }
    for name in docx_view::chrome_part_names(pkg, x) {
        let Some(root) = root(&name) else { continue };
        revisions.extend(collect_revisions(root).into_iter().map(|e| {
            let at = box_address(st, &story, e.para);
            entry(e, &name, at)
        }));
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

/// box_address returns the address of a paragraph in a text box of the
/// body, a header or a footer (those of story: docx_view::story_paragraphs,
/// made when first asked for), and "" for another: paragraph_index names
/// the paragraph holding the box.
fn box_address(
    st: &Rc<docx_model::Document>,
    story: &OnceCell<HashMap<Node, String>>,
    para: Option<Node>,
) -> String {
    let boxed = |&p: &Node| {
        std::iter::successors(p.parent(), |a| a.parent())
            .any(|a| docx_model::is_w(a, "txbxContent"))
    };
    let Some(p) = para.filter(boxed) else {
        return String::new();
    };
    if let Some(id) = st.para_ids().ids.get(&p) {
        return id.id.clone();
    }
    let story = story.get_or_init(|| {
        docx_view::story_paragraphs(st)
            .into_iter()
            .map(|p| (p.node, p.id))
            .collect()
    });
    story.get(&p).cloned().unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use crate::testdoc;

    // The listing holds every change of a table, row, cell and section,
    // both of a row inserted and deleted, each with its author and the
    // address of what it changed; a row in a content control has none.
    #[test]
    fn structure_revisions_listed() {
        let b = testdoc::doc_only(concat!(
            r#"<w:p w14:paraId="0A000001"><w:r><w:t>one</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/><w:tblPrChange w:id="1" w:author="Ann"><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr></w:tblPrChange></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:tblGridChange w:id="2"><w:tblGrid><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/></w:tblGrid></w:tblGridChange></w:tblGrid>"#,
            r#"<w:tr><w:trPr><w:tblHeader/><w:trPrChange w:id="3" w:author="Ann"><w:trPr/></w:trPrChange></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="FF0000"/><w:tcPrChange w:id="4" w:author="Ann"><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr></w:tcPrChange></w:tcPr><w:p><w:r><w:t>a1</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellIns w:id="5" w:author="Bob"/></w:tcPr><w:p><w:r><w:t>b1</w:t></w:r></w:p></w:tc></w:tr>"#,
            r#"<w:tr><w:trPr><w:ins w:id="6" w:author="Ann"/><w:del w:id="7" w:author="Bob"/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>a2</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b2</w:t></w:r></w:p></w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellMerge w:id="8" w:author="Ann" w:vMerge="rest"/></w:tcPr><w:p><w:r><w:t>a3</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellDel w:id="9" w:author="Ann"/></w:tcPr><w:p><w:r><w:t>b3</w:t></w:r></w:p></w:tc></w:tr>"#,
            r#"<w:tr><w:tblPrEx><w:jc w:val="right"/><w:tblPrExChange w:id="10" w:author="Ann"><w:tblPrEx/></w:tblPrExChange></w:tblPrEx><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellMerge w:id="11" w:author="Ann" w:vMerge="cont"/></w:tcPr><w:p><w:r><w:t>a4</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b4</w:t></w:r></w:p></w:tc></w:tr><w:sdt><w:sdtContent>"#,
            r#"<w:tr><w:trPr><w:ins w:id="14" w:author="Cy"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl>"#,
            r#"<w:p w14:paraId="0A000002"><w:pPr><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="700" w:header="720" w:footer="720" w:gutter="0"/><w:sectPrChange w:id="12" w:author="Ann"><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:sectPrChange></w:sectPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>"#,
            r#"<w:p w14:paraId="0A000003"><w:r><w:t>three</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="800" w:header="720" w:footer="720" w:gutter="0"/><w:sectPrChange w:id="13" w:author="Ann"><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:sectPrChange></w:sectPr>"#,
        ));
        let st = docx_model::open_document(&b).unwrap();
        let listing = super::list_revisions(&st, &crate::Options::default()).unwrap();
        let got: Vec<String> = listing["revisions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let e = e.as_object().unwrap();
                let f = |key: &str| e.get(key).and_then(|v| v.as_str()).unwrap_or_default();
                format!(
                    "{} {} {} {} {}",
                    f("id"),
                    f("kind"),
                    f("author"),
                    f("locator"),
                    f("at")
                )
            })
            .collect();
        let want = [
            "revision:12 sect_pr_change Ann p11:0-0 section:0A000002",
            "revision:6 ins Ann row table:1/row:2",
            "revision:7 del Bob row table:1/row:2",
            "revision:14 ins Cy row ",
            "revision:1 tbl_pr_change Ann table table:1",
            "revision:2 tbl_grid_change  table table:1",
            "revision:3 tr_pr_change Ann row table:1/row:1",
            "revision:4 tc_pr_change Ann cell table:1/row:1/cell:1",
            "revision:5 cell_ins Bob cell table:1/row:1/cell:2",
            "revision:8 cell_merge Ann cell table:1/row:3/cell:1",
            "revision:9 cell_del Ann cell table:1/row:3/cell:2",
            "revision:10 tbl_pr_ex_change Ann row table:1/row:4",
            "revision:11 cell_merge Ann cell table:1/row:4/cell:1",
            "revision:13 sect_pr_change Ann section section:final",
        ];
        assert_eq!(got, want);
    }
}
