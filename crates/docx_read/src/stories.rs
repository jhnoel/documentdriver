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
}

/// storyEntries returns the find entries of the paragraphs of the other
/// stories read shows, after the body's: those of the body's text boxes,
/// then those of the headers and footers
/// the sections name (in section order, headers default, first, even, then
/// footers, each part once), then those of the regular footnotes and then
/// endnotes whose references the view shows, each in the order first
/// referenced, the text boxes of a header, footer or note after it. An entry is paragraphEntry's with the story's name; its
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
/// footers and notes read shows in view v, in storyEntries' order, as main's sections
/// and references name them.
pub(crate) fn shown_story_paragraphs(
    st: &docx_model::Document,
    main: &docx_model::XML,
    v: View,
) -> Vec<StoryParagraph> {
    let mut out: Vec<StoryParagraph> = Vec::new();
    // add lists the paragraphs of container, but for the body's, and those
    // of their text boxes.
    let mut add = |container: Node, story: &'static str| {
        let paras = nodes_of(docx_model::paragraphs_in(container));
        let boxed = box_paragraphs(Some(container), &paras, v);
        let own = paras.into_iter().filter(|_| !story.is_empty());
        out.extend(own.map(|node| StoryParagraph { node, story }));
        out.extend(boxed.into_iter().map(|node| StoryParagraph {
            node,
            story: "text_box",
        }));
    };
    if let Some(body) = st.xml.body() {
        add(body, "");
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
