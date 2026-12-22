use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// LayoutInfo is one slide layout as the deck summary lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayoutInfo {
    /// Part is the layout's part name; its address is ShortName(Part)
    /// (slideLayout2).
    pub part: String,
    /// Name is p:cSld@name, when HasName.
    pub name: String,
    pub has_name: bool,
    /// Type is p:sldLayout@type, when HasType.
    pub type_: String,
    pub has_type: bool,
    /// Master is the part name of the master whose layout list names it.
    pub master: String,
    /// Placeholders are the placeholders a slide slide.add makes from the
    /// layout gets, in order (derive.NewSlidePlaceholders).
    pub placeholders: Vec<pptx_derive::PhRef>,
}

impl Deck {
    /// Layouts lists the deck's slide layouts: for each master of the
    /// presentation's p:sldMasterIdLst, in order, the layouts of its
    /// p:sldLayoutIdLst, in order, each once. A master or layout whose part
    /// is missing or cannot be read is left out, with an omission whose Prop
    /// is the part name (the relationship id when the part is not known).
    pub fn layouts(&self) -> (Vec<LayoutInfo>, Vec<Omission>) {
        todo!()
    }

    /// target resolves relationship id rid of rels, which must be an
    /// internal relationship of type want, to its part and parsed tree. The
    /// returned name is the part name, or the id when the part is not known.
    pub(crate) fn target(&self, rels: &opc::Rels, rid: &str, want: &str) -> std::result::Result<(String, Option<Document>), gostd::Error> {
        todo!()
    }
}
