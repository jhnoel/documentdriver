use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// storyRels are the relationship types of the main document's other
/// stories, in the order their paragraphs are counted (the edit layer's
/// StoryParts).
pub(crate) static STORY_RELS: &[&str] = &[
    ooxml_ctypes::REL_HEADER,
    ooxml_ctypes::REL_FOOTER,
    ooxml_ctypes::REL_FOOTNOTES,
    ooxml_ctypes::REL_ENDNOTES,
    ooxml_ctypes::REL_COMMENTS,
];

impl Renderer {
    /// storyParaIDs gives the paragraphs of the main document's other stories
    /// (headers, footers, footnotes, endnotes, comments) the addresses the
    /// text and bookmark operations resolve them by: the stored w14:paraId in
    /// upper case, "~n" for the n-th paragraph of those stories sharing it
    /// (counted across the parts in storyRels order, each in document order).
    /// A paragraph whose address a body paragraph holds has none here: the
    /// body paragraph wins. One in a stored copy of a text box
    /// (docx_model::TextBoxes) is counted and has none. A paragraph without a stored id has no address.
    /// Ord is -1: the markup gives such a paragraph no data-ord.
    pub(crate) fn story_para_ids(
        &self,
        body: &HashMap<Node, docx_model::ParaID>,
    ) -> HashMap<Node, docx_model::ParaID> {
        self.story_paragraphs(body)
            .into_iter()
            .map(|p| (p.node, docx_model::ParaID { id: p.id, ord: -1 }))
            .collect()
    }
}

/// StoryParagraph is a paragraph of one of the main document's other
/// stories with its address (storyParaIDs) and its part.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StoryParagraph {
    pub node: Node,
    pub id: String,
    pub part: String,
    /// Comment is set for a paragraph of the comments part.
    pub comment: bool,
}

/// StoryParagraphs lists the addressed paragraphs of d's other stories
/// (headers, footers, footnotes, endnotes, comments), in the order their
/// addresses are counted.
pub fn story_paragraphs(d: &Rc<docx_model::Document>) -> Vec<StoryParagraph> {
    list_story_paragraphs(&d.pkg, &|name| d.pkg.part(name), &d.para_ids().ids)
}

impl Renderer {
    /// storyParagraphs lists addressed paragraphs of other stories excluding body addresses.
    pub(crate) fn story_paragraphs(
        &self,
        body: &HashMap<Node, docx_model::ParaID>,
    ) -> Vec<StoryParagraph> {
        list_story_paragraphs(&self.pkg, &|name| self.part(name), body)
    }
}

/// listStoryParagraphs lists the addressed paragraphs of the other
/// stories of pkg's main document, their parts read with part, excluding
/// the addresses of body.
fn list_story_paragraphs(
    pkg: &docx_model::Package,
    part: &dyn Fn(&str) -> Option<Rc<docx_model::XML>>,
    body: &HashMap<Node, docx_model::ParaID>,
) -> Vec<StoryParagraph> {
    let taken: HashSet<&str> = body.values().map(|id| id.id.as_str()).collect();
    let mut out = Vec::new();
    let mut seen: HashMap<String, i64> = HashMap::new();
    for (name, comment) in story_parts(pkg) {
        let Some(root) = part(&name).and_then(|x| x.root()) else {
            continue;
        };
        let boxes = docx_model::find_text_boxes(root);
        let mut copied = HashSet::new(); // what the stored copies hold
        root.walk(&mut |n| {
            if boxes.is_copy(n) || n.parent().is_some_and(|p| copied.contains(&p)) {
                copied.insert(n);
            }
            if !docx_model::is_w(n, "p") {
                return true;
            }
            let Some(v) = docx_model::attr(n, "paraId") else {
                return true;
            };
            let mut id = gostd::strings::to_upper(&v);
            let k = seen.entry(id.clone()).or_default();
            *k += 1;
            if *k > 1 {
                id += &format!("~{k}");
            }
            if !taken.contains(id.as_str()) && !copied.contains(&n) {
                out.push(StoryParagraph {
                    node: n,
                    id,
                    part: name.clone(),
                    comment,
                });
            }
            true
        });
    }
    out
}

/// story_parts lists the parts of the other stories of pkg's main document
/// and whether each is the comments part, in the order their addresses are
/// counted.
fn story_parts(pkg: &docx_model::Package) -> Vec<(String, bool)> {
    let main = pkg.document_part_name();
    let rels = pkg.rels(&main);
    let mut listed = HashSet::new();
    let mut parts = Vec::new();
    for &kind in STORY_RELS {
        for rel in rels.iter() {
            if rel.external() || !rel.has_target || !ooxml_ctypes::is(&rel.type_, kind) {
                continue;
            }
            let name = docx_model::resolve_rel_target(&main, &rel.target);
            if name != main && !listed.contains(&name) && pkg.has(&name) {
                listed.insert(name.clone());
                parts.push((name, kind == ooxml_ctypes::REL_COMMENTS));
            }
        }
    }
    parts
}

/// load_stories reads the parts story_paragraphs reads, which records the
/// notes on those that cannot be read.
pub fn load_stories(pkg: &docx_model::Package) {
    for (name, _) in story_parts(pkg) {
        pkg.part(&name);
    }
}
