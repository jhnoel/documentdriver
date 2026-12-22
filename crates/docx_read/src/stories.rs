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
/// endnote).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoryParagraph {
    pub(crate) node: Node,
    pub(crate) story: &'static str,
}

/// storyEntries returns the find entries of the paragraphs of the other
/// stories read shows, after the body's: those of the headers and footers
/// the sections name (in section order, headers default, first, even, then
/// footers, each part once), then those of the regular footnotes and then
/// endnotes whose references the view shows, each in the order first
/// referenced. An entry is paragraphEntry's with the story's name; its
/// id is the address the text operations resolve it by (view's
/// StoryParagraphs, given in ids), absent when it has none. match gives each
/// paragraph's text as read shows it and whether to list it. main is
/// the main document read renders the view from (the settled copy in the
/// final and original views, view.Visibility.Settled): its sections name
/// the headers and footers and its references the notes.
pub(crate) fn story_entries(
    st: &docx_model::Document,
    main: &docx_model::XML,
    ids: &dyn Fn() -> Rc<HashMap<Node, String>>,
    v: View,
    opt: &Options,
    match_: &mut dyn FnMut(Node) -> Option<String>,
) -> gostd::Result<Vec<Object>> {
    let mut out = Vec::new();
    for p in shown_story_paragraphs(st, main, v) {
        let Some(text) = match_(p.node) else { continue };
        let mut e = paragraph_entry(p.node, text, ids().get(&p.node).map(String::as_str), opt)?;
        e.insert("story".into(), p.story.into());
        out.push(e);
    }
    Ok(out)
}

/// shownStoryParagraphs lists the paragraphs of the headers, footers and
/// notes read shows in view v, in storyEntries' order, as main's sections
/// and references name them.
pub(crate) fn shown_story_paragraphs(
    st: &docx_model::Document,
    main: &docx_model::XML,
    v: View,
) -> Vec<StoryParagraph> {
    let mut out: Vec<StoryParagraph> = Vec::new();
    let mut add = |container: Node, story: &'static str| {
        out.extend(
            docx_model::paragraphs_in(container)
                .into_iter()
                .map(|p| StoryParagraph {
                    node: p.node,
                    story,
                }),
        );
    };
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
                add(n, tag);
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
