use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SlideAdd is slide.add: a new slide part (slideN, numbered as
/// slide.duplicate numbers its copy) made from the layout, holding the
/// layout's placeholders as PowerPoint makes them for a new slide
/// (derive.NewSlidePlaceholders): empty, with no transform, so that they
/// take their position and formatting from the layout. It goes at the
/// end of the slide list and of the last section, or, with To,
/// immediately before or after To and in To's section.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideAdd {
    /// Layout is the layout's address as read lists it (slideLayout2) or
    /// its part name.
    pub layout: String,
    /// To is the slide to place the new slide beside ("" for the end of
    /// the deck); Position is "before" or "after" it.
    pub to: String,
    pub position: String,
    /// Alias is the slide alias the new slide is bound to ("" for none).
    pub alias: String,
}

impl Op for SlideAdd {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl SlideAdd {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }
}

/// Extension URIs PowerPoint writes the creation ids under (the
/// p14:creationId of a slide, the a16:creationId of an object), as in
/// every PowerPoint 16 slide of the corpus.
pub(crate) const EXT_SLIDE_CREATION_ID: &str = "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}";

pub(crate) const EXT_OBJECT_CREATION_ID: &str = "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}";

/// layoutRef is a layout the presentation's masters list: its part, and
/// the type of the master's relationship to it (transitional or strict).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LayoutRef {
    pub(crate) part: String,
    pub(crate) rel_type: String,
}

impl Tx {
    /// layouts returns the layouts the masters of the presentation's
    /// p:sldMasterIdLst list in their p:sldLayoutIdLst, in order, each once.
    /// A master that cannot be read lists none, as read leaves it out.
    pub(crate) fn layouts(&self, root: impl Into<Option<Node>>, prels: &opc::Rels) -> Vec<LayoutRef> {
        todo!()
    }

    /// relPart returns the part relationship rid of rels targets, when it is
    /// an internal relationship of type want to a part the package has.
    pub(crate) fn rel_part(&self, rels: &opc::Rels, rid: &str, want: &str) -> Option<String> {
        todo!()
    }
}

/// layoutAt resolves the layout field: the listed layout whose part name
/// is arg (with or without the leading slash), or whose address (the
/// part's file name without .xml, as read lists it) or file name is. A
/// name two listed layouts share refuses the operation.
pub(crate) fn layout_at(list: &[LayoutRef], arg: &str) -> std::result::Result<LayoutRef, gostd::Error> {
    todo!()
}

impl SlideAdd {
    /// apply makes the slide and places it.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// section lists the new slide id in its section: beside To's entry
    /// (secs, the one entry the sections have for To), or at the end of the
    /// last section.
    pub(crate) fn section(&self, cw: &ooxml_edit::Workspace, pres: &str, root: Node, secs: &[Node], id: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// insertEntry inserts a new slide list entry, p:sldId with the slide id
/// and relationship id, at p, in the prefixes in scope there.
pub(crate) fn insert_entry(cw: &ooxml_edit::Workspace, pres: &str, p: ooxml_edit::Position, id: &str, rid: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// insertSectionEntry inserts a new p14:sldId with the slide id at p, in
/// a section's slide list.
pub(crate) fn insert_section_entry(cw: &ooxml_edit::Workspace, pres: &str, p: ooxml_edit::Position, id: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// parseOne parses frag, one element, as content of c.
pub(crate) fn parse_one(cw: &ooxml_edit::Workspace, c: Node, frag: &str) -> std::result::Result<Node, gostd::Error> {
    todo!()
}

/// relPrefix returns the prefix the relationships namespace has in scope
/// at c, or "r" with the declaration to add when it has none.
pub(crate) fn rel_prefix(c: Node) -> (String, String) {
    todo!()
}

/// qname is local with prefix pfx ("" for the default namespace).
pub(crate) fn qname(pfx: &str, local: &str) -> String {
    todo!()
}

impl Tx {
    /// newSlideName returns the part name of a new slide: slideN.xml in the
    /// folder of the deck's first slide (/ppt/slides/ for a deck without
    /// one), N one more than any slide part name in use, targeted or deleted
    /// by the plan (Tx.newNames).
    pub(crate) fn new_slide_name(&self) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// newSlideXML returns the bytes of a new slide made from the layout (a
/// p:sldLayout root), as PowerPoint writes one (derive.NewSlidePlaceholders
/// cites the corpus): an empty group shape tree holding the layout's
/// placeholders, ids from 2, each with an empty p:spPr, its p:ph's type,
/// orient, sz and idx, an a16:creationId and, where it takes text, an
/// empty text body; the slide's p14:creationId; and the master's colour
/// map. The namespaces are those the layout uses (transitional or
/// strict). guid supplies the creation ids.
pub(crate) fn new_slide_xml(layout: impl Into<Option<Node>>, guid: &mut dyn FnMut() -> String) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// placeholderName is the name PowerPoint gives a new slide's
/// placeholder with id id copied from the layout's placeholder named
/// name: the name without the number after it, then id - 1 ("Title 1"
/// for id 2). An empty name stays empty.
pub(crate) fn placeholder_name(name: &str, id: i64) -> String {
    todo!()
}
