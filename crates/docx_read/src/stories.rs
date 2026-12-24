use crate::*;
use docx_model::View;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The note parts read shows notes from, at docxdriver's fixed names (as
/// the view's).
pub(crate) const FOOTNOTES_PART: &str = "word/footnotes.xml";

pub(crate) const ENDNOTES_PART: &str = "word/endnotes.xml";

/// storyParagraph is a paragraph of a story other than the body that
/// read shows, with the name of its story (header, footer, footnote,
/// endnote, text_box).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoryParagraph {
    pub(crate) node: Node,
    pub(crate) story: &'static str,
    /// The name of its part.
    pub(crate) part: Rc<str>,
}

/// box_paragraphs returns the paragraphs of the text boxes that the
/// paragraphs paras of the story under root hold, as read shows them in
/// view v (docx_view::text_box_paragraphs).
pub(crate) fn box_paragraphs(root: Option<Node>, paras: &[Node], v: View) -> Vec<Node> {
    let shown = match v {
        View::All => docx_view::View::Markup,
        View::Current => docx_view::View::Final,
        View::Baseline => docx_view::View::Original,
    };
    let held = docx_model::find_text_boxes(root).by_host();
    docx_view::text_box_paragraphs(paras, &held, shown)
}

/// nodes_of returns the nodes of paras.
pub(crate) fn nodes_of(paras: Vec<docx_model::Paragraph>) -> Vec<Node> {
    paras.into_iter().map(|p| p.node).collect()
}

/// note_box_copies records a note for each text box of the stories read
/// shows whose stored copy reads differently (docx_model::BoxCopy): Word
/// shows one, an older program the other. So it does for each other form of
/// content that read leaves out (TextBoxes.left), and for each comment
/// with a text box, whose words the comment's text holds.
pub(crate) fn note_box_copies(st: &docx_model::Document) {
    let main = st.pkg.document_part_name();
    let mut names = docx_view::chrome_part_names(&st.pkg, &st.xml);
    names.extend([FOOTNOTES_PART, ENDNOTES_PART].map(String::from));
    let mut roots = vec![(main.clone(), st.xml.root())];
    for name in names {
        if let Some(x) = st.pkg.part(&name)
            && !roots.iter().any(|(seen, _)| *seen == name)
        {
            roots.push((name, x.root()));
        }
    }
    let comments = comment_part_name(&st.pkg, ooxml_ctypes::REL_COMMENTS);
    if let Some(x) = st.pkg.part(&comments) {
        for c in root_children(Some(&x), "comment") {
            if !docx_model::find_text_boxes(c).list.is_empty() {
                let at = format!("comment:{}", docx_model::attr_or(c, "id"));
                st.pkg.note(&at, "the comment holds a text box: its words are in the comment's text, without an address, and no operation changes them");
            }
        }
    }
    let ids = st.para_ids();
    for (name, root) in roots {
        let address = |host: Node| ids.ids.get(&host).map_or(&name, |id| &id.id);
        let boxes = docx_model::find_text_boxes(root);
        for l in boxes.left {
            let at = l.host.map_or(&name, address);
            st.pkg.note(at, "content is stored in several forms for different programs (mc:AlternateContent): read shows the one for older programs, if any, and leaves out another, which holds text; no operation changes that one");
        }
        for c in boxes.copies {
            if c.same() {
                continue;
            }
            st.pkg.note(address(c.host), "a text box is stored twice, and the copy for older programs reads differently from the one shown here; an edit changes the one shown and leaves that copy as it is");
        }
    }
}

/// shownStoryParagraphs lists the paragraphs of the text boxes, headers,
/// footers and notes read shows in view v, in find's order (those of the body's text boxes,
/// then of the headers and footers the sections name, headers default,
/// first, even, then footers, each part once, then of the regular footnotes
/// and endnotes referenced, in the order first referenced, the text boxes
/// of a part after it), as main's sections
/// and references name them.
pub(crate) fn shown_story_paragraphs(
    st: &docx_model::Document,
    main: &docx_model::XML,
    v: View,
) -> Vec<StoryParagraph> {
    let mut out: Vec<StoryParagraph> = Vec::new();
    // add lists the paragraphs of container, but for the body's, and those
    // of their text boxes.
    let mut add = |container: Node, story: &'static str, part: &Rc<str>| {
        let paras = nodes_of(docx_model::paragraphs_in(container));
        let boxed = box_paragraphs(Some(container), &paras, v);
        let own = paras.into_iter().filter(|_| !story.is_empty());
        out.extend(own.map(|node| StoryParagraph {
            node,
            story,
            part: part.clone(),
        }));
        out.extend(boxed.into_iter().map(|node| StoryParagraph {
            node,
            story: "text_box",
            part: part.clone(),
        }));
    };
    if let Some(body) = st.xml.body() {
        add(body, "", &st.pkg.document_part_name().into());
    }
    let mut seen: HashSet<String> = HashSet::new();
    // The main document, then the headers and footers.
    let mut roots = vec![main.doc.node()];
    for slot in docx_view::chrome_map(&st.pkg, main)
        .into_iter()
        .flat_map(|s| s.slots)
    {
        if !slot.explicit || seen.contains(&slot.part) {
            continue;
        }
        if let Some(root) = st.pkg.part(&slot.part).and_then(|x| x.root()) {
            roots.push(root);
            add(
                root,
                if slot.scope == "ftr" {
                    "footer"
                } else {
                    "header"
                },
                &slot.part.as_str().into(),
            );
        }
        seen.insert(slot.part);
    }
    for (part, tag, reference) in [
        (FOOTNOTES_PART, "footnote", "footnoteReference"),
        (ENDNOTES_PART, "endnote", "endnoteReference"),
    ] {
        let notes = regular_notes(&st.pkg, part, tag);
        if notes.is_empty() {
            continue;
        }
        for id in referenced_notes(&roots, reference, v) {
            if let Some(&n) = notes.get(&id) {
                add(n, tag, &part.into());
            }
        }
    }
    out
}

/// regularNotes returns the regular notes (w:footnote or w:endnote, named
/// by tag, without a w:type) of the notes part by id; of several sharing
/// an id the last, as read shows it.
pub(crate) fn regular_notes(
    pkg: &docx_model::Package,
    part: &str,
    tag: &str,
) -> HashMap<String, Node> {
    let Some(root) = pkg.part(part).and_then(|x| x.root()) else {
        return HashMap::new();
    };
    root.children_seq()
        .filter(|&n| docx_model::is_w(n, tag) && docx_model::attr(n, "type").is_none())
        .map(|n| (docx_model::attr_or(n, "id").into_owned(), n))
        .filter(|(id, _)| !id.is_empty())
        .collect()
}

/// referencedNotes returns the ids of the note references (w:footnoteReference
/// or w:endnoteReference, named by ref) under roots that view v shows, each
/// once, in the order first referenced: the final view leaves out a
/// reference inside a tracked deletion, the original view one inside a
/// tracked insertion.
pub(crate) fn referenced_notes(roots: &[Node], ref_: &str, v: View) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for root in roots {
        root.walk(&mut |n| {
            if !docx_model::is_w(n, ref_) {
                return true;
            }
            let hidden = std::iter::successors(n.parent(), |p| p.parent()).any(|p| {
                v == View::Current && docx_model::is_rev_del(p)
                    || v == View::Baseline && docx_model::is_rev_ins(p)
            });
            if !hidden {
                let id = docx_model::attr_or(n, "id").into_owned();
                if seen.insert(id.clone()) {
                    out.push(id);
                }
            }
            true
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// noted is a document whose header and footnote hold
    /// paragraphs without a stored id; the header's first goes with the final
    /// view and joins none.
    fn noted() -> Vec<u8> {
        let ns = format!(
            r#"xmlns:w="{}" xmlns:w14="{}""#,
            docx_model::NSW,
            docx_model::NSW14
        );
        let run = |t: &str| format!("<w:r><w:t>{t}</w:t></w:r>");
        let gone = r#"<w:p><w:pPr><w:rPr><w:del w:id="1" w:author="A"/></w:rPr></w:pPr><w:del w:id="2" w:author="A"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>"#;
        let header = format!(
            r#"<w:hdr {ns}>{gone}<w:p>{}</w:p><w:p w14:paraId="0000000A">{}</w:p><w:p w14:paraId="00000001">{}</w:p></w:hdr>"#,
            run("Acme header"),
            run("stored"),
            run("Acme shared")
        );
        let notes = format!(
            r#"<w:footnotes {ns}><w:footnote w:id="1"><w:p>{}</w:p></w:footnote></w:footnotes>"#,
            run("Acme note")
        );
        let rel = |id: &str, type_: &str, target: &str| {
            format!(r#"<Relationship Id="{id}" Type="{type_}" Target="{target}"/>"#)
        };
        let rels = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}{}</Relationships>"#,
            rel("rH", ooxml_ctypes::REL_HEADER, "header1.xml"),
            rel("rN", ooxml_ctypes::REL_FOOTNOTES, "footnotes.xml")
        );
        let body = format!(
            r#"<w:p w14:paraId="00000001">{}<w:r><w:footnoteReference w:id="1"/></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rH" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/></w:sectPr>"#,
            run("body")
        );
        testdoc::doc(
            &body,
            &[
                ("word/_rels/document.xml.rels", &rels),
                ("word/header1.xml", &header),
                ("word/footnotes.xml", &notes),
            ],
        )
    }

    /// id_before is the id of the paragraph of markup that holds text.
    fn id_before(markup: &str, text: &str) -> String {
        let at = markup
            .find(text)
            .unwrap_or_else(|| panic!("{text}: {markup}"));
        let p = &markup[markup[..at].rfind("<p id=\"").expect("an id") + 7..];
        p[..p.find('"').expect("its end")].to_string()
    }

    /// A paragraph of a header or note without a stored id has one address,
    /// the same in every view and in find, and is counted as a repair; one
    /// with the stored id of a body paragraph has that id with ~2.
    #[test]
    fn every_story_paragraph_has_an_address() {
        let b = noted();
        let mut ids = Vec::new();
        for view in ["markup", "final", "original"] {
            let res = read(&b, "document", view, &Options::default()).expect("reads");
            let o = res.object();
            assert_eq!(o["id_repairs_needed"], 3i64.into(), "{view}");
            let markup = o["markup"].as_str().expect("markup");
            assert_eq!(id_before(markup, "stored"), "0000000A", "{view}");
            ids.push([
                id_before(markup, "Acme header"),
                id_before(markup, "Acme shared"),
                id_before(markup, "Acme note"),
            ]);
        }
        assert!(ids[0] == ids[1] && ids[0] == ids[2], "{ids:?}");
        assert_eq!(ids[0][1], "00000001~2");
        let req = FindRequest {
            query: "Acme".into(),
            ..Default::default()
        };
        let res = find(&b, &req, &Options::default()).expect("finds");
        let found = res.object()["matches"]
            .as_array()
            .expect("matches")
            .to_vec();
        let found: Vec<&str> = found.iter().filter_map(|m| m.get("at")?.as_str()).collect();
        assert_eq!(found, ids[0]);
    }
}
