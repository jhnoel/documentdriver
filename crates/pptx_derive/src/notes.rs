use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PlaceholdersOf returns the shapes (p:sp) directly in a shape tree whose
/// placeholder type, as written, is typ: the notes text of a notes slide
/// or notes master is its "body" placeholder, the slide picture its
/// "sldImg". Shapes inside groups or mc:AlternateContent are not
/// placeholders PowerPoint shows as the notes, so they are not listed.
pub fn placeholders_of(sp_tree: impl Into<Option<Node>>, typ: &str) -> Vec<Node> {
    todo!()
}
