use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DrawingLink is one internal hyperlink of a drawing: the drawing part
/// whose relationships hold it, the relationship id, and Location, the
/// relationship's target after "#" ("Budget!A1"). Shadowed marks a
/// relationship whose id an earlier relationship of the same part also
/// has, so that the id does not address it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DrawingLink {
    pub drawing: String,
    pub id: String,
    pub location: String,
    pub shadowed: bool,
}

/// RenameDrawingLinks returns the links whose location the rename of
/// sheet old to name changes, each with its new Location (RenameChecked:
/// quotes added or removed only as the new name requires). A location
/// that names old and does not lex cleanly refuses, as does a shadowed
/// link that names old (its id would rewrite another relationship): both
/// operation_failed at at, the detail naming the link. A link that names
/// nothing the rename changes is left out.
pub fn rename_drawing_links(links: &[DrawingLink], old: &str, name: &str) -> std::result::Result<Vec<DrawingLink>, gostd::Error> {
    todo!()
}
