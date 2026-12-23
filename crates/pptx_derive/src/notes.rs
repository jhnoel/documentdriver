use crate::*;
use ooxml_tree::Node;

/// PlaceholdersOf returns the shapes (p:sp) directly in a shape tree whose
/// placeholder type, as written, is typ: the notes text of a notes slide
/// or notes master is its "body" placeholder, the slide picture its
/// "sldImg". Shapes inside groups or mc:AlternateContent are not
/// placeholders PowerPoint shows as the notes, so they are not listed.
pub fn placeholders_of(sp_tree: impl Into<Option<Node>>, typ: &str) -> Vec<Node> {
    let Some(sp_tree) = sp_tree.into() else {
        return Vec::new();
    };
    sp_tree
        .elements_seq()
        .filter(|&e| is(e, PML, "sp") && read_ph(e).is_some_and(|ph| ph.type_ == typ))
        .collect()
}
