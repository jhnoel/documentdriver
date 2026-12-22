use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// NotesBody returns the address of the body placeholder of a notes slide
    /// part (the one p:sp directly in its p:cSld/p:spTree whose p:ph type is
    /// body, as derive.PlaceholdersOf finds it for the read model), and how
    /// many such placeholders the part has; the address is zero unless there
    /// is exactly one. Target on the address declares the placeholder, so
    /// its text may change and nothing else in the part.
    pub fn notes_body(&self, part: &str) -> std::result::Result<(Ref, i64), gostd::Error> {
        todo!()
    }
}
