use crate::*;
use docx_model::StoryKind;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// storyRels are the relationship types of the main document's other
/// stories and what their parts hold.
static STORY_RELS: &[(&str, StoryKind)] = &[
    (ooxml_ctypes::REL_HEADER, StoryKind::Chrome),
    (ooxml_ctypes::REL_FOOTER, StoryKind::Chrome),
    (ooxml_ctypes::REL_FOOTNOTES, StoryKind::Notes),
    (ooxml_ctypes::REL_ENDNOTES, StoryKind::Notes),
    (ooxml_ctypes::REL_COMMENTS, StoryKind::Comments),
];

impl Renderer {
    /// storyParaIDs gives the paragraphs of the main document's other stories
    /// their addresses (docx_model::resolve_story_ids), body holding those of
    /// the main document.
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
/// stories with its address and its part.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StoryParagraph {
    pub node: Node,
    pub id: String,
    pub part: String,
    /// Comment is set for a paragraph of the comments part.
    pub comment: bool,
    /// Repaired is set when the file stores no id for it: a save writes id.
    pub repaired: bool,
    /// Unstable is set when the id the file stores is not one, so that id is
    /// provisional.
    pub unstable: bool,
}

/// StoryParagraphs lists the addressed paragraphs of d's other stories
/// (headers, footers, footnotes, endnotes, comments), in the order their
/// addresses are counted.
pub fn story_paragraphs(d: &Rc<docx_model::Document>) -> Vec<StoryParagraph> {
    list_story_paragraphs(d, &|name| d.pkg.part(name), &d.para_ids().ids)
}

impl Renderer {
    /// storyParagraphs lists addressed paragraphs of other stories with body the main document's.
    pub(crate) fn story_paragraphs(
        &self,
        body: &HashMap<Node, docx_model::ParaID>,
    ) -> Vec<StoryParagraph> {
        list_story_paragraphs(&self.doc, &|name| self.part(name), body)
    }
}

/// listStoryParagraphs lists the addressed paragraphs of the other
/// stories of d, their parts read with part, body holding the addresses of
/// the main document.
fn list_story_paragraphs(
    d: &docx_model::Document,
    part: &dyn Fn(&str) -> Option<Rc<docx_model::XML>>,
    body: &HashMap<Node, docx_model::ParaID>,
) -> Vec<StoryParagraph> {
    let named = story_parts(d);
    let parts: Vec<docx_model::StoryPart<'_>> = named
        .iter()
        .filter_map(|(name, kind)| {
            Some(docx_model::StoryPart {
                name,
                root: part(name)?.root()?,
                kind: *kind,
            })
        })
        .collect();
    docx_model::resolve_story_ids(&parts, body, d.source)
        .into_iter()
        .map(|p| StoryParagraph {
            node: p.node,
            id: p.id,
            part: parts[p.part].name.to_string(),
            comment: parts[p.part].kind == StoryKind::Comments,
            repaired: p.repaired,
            unstable: p.unstable,
        })
        .collect()
}

/// story_parts lists the parts of the other stories of d and what each
/// holds, in the order their addresses are counted.
fn story_parts(d: &docx_model::Document) -> Vec<(String, StoryKind)> {
    let pkg = &d.pkg;
    let main = pkg.document_part_name();
    let rels = pkg.rels(&main);
    let mut listed = HashSet::new();
    let mut parts = Vec::new();
    for &(type_, kind) in STORY_RELS {
        for rel in rels.iter() {
            if rel.external() || !rel.has_target || !ooxml_ctypes::is(&rel.type_, type_) {
                continue;
            }
            let name = docx_model::resolve_rel_target(&main, &rel.target);
            if name != main && !listed.contains(&name) && pkg.has(&name) {
                listed.insert(name.clone());
                parts.push((name, kind));
            }
        }
    }
    let targets = pkg.rel_targets();
    docx_model::order_stories(&d.xml, &mut parts, &|id| {
        Some(docx_model::resolve_rel_target(&main, targets.get(id)?))
    });
    parts
}

/// load_stories reads the parts story_paragraphs reads, which records the
/// notes on those that cannot be read.
pub fn load_stories(d: &docx_model::Document) {
    for (name, _) in story_parts(d) {
        d.pkg.part(&name);
    }
}
