use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SlideDelete is slide.delete: remove the slide from the slide list
/// (p:sldIdLst), the custom shows (p:custShowLst) and the sections
/// (p14:sectionLst), remove the presentation's relationships to it, and
/// delete the slide part with every part only it reaches (its notes
/// slide, comments, tags, charts, embeddings and media no other part
/// uses), each with its relationships part. Parts the rest of the deck
/// reaches (layouts, masters, the notes master, comment authors, shared
/// media) stay. It refuses the only slide, a slide another part links to
/// (a hyperlink or action on another slide, a zoom), and a slide the
/// presentation part names from anything but its slide list and custom
/// shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideDelete {
    pub slide: String,
}

impl Op for SlideDelete {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl SlideDelete {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }
}

/// SlideReorder is slide.reorder: move the slide immediately before or
/// after another slide in the slide list. When the deck has sections the
/// slide also moves into the other slide's section, beside it; a section
/// left empty stays. A move that leaves the slide order as it was
/// changes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideReorder {
    pub slide: String,
    pub to: String,
    /// Position is "before" or "after".
    pub position: String,
}

impl Op for SlideReorder {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl SlideReorder {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }
}

/// refuse returns the operation_failed error of a slide operation at
/// field, which the edit result reports at that field of the operation.
pub(crate) fn refuse(field: &str, hint: &str, msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Tx {
    /// slideAt resolves a slide address of field: not_found at the field
    /// when the deck's slide list has no such slide (or an earlier operation
    /// deleted it).
    pub(crate) fn slide_at(&self, field: &str, slide: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// sldEntry is one p:sldId of the slide list whose relationship resolves
/// to a slide part of the package.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct SldEntry {
    pub(crate) el: Option<Node>,
    pub(crate) part: String,
    /// p:sldId@id, which sections refer to
    pub(crate) id: String,
}

impl Tx {
    /// slideEntries returns the p:sldId elements of the presentation root's
    /// p:sldIdLst whose relationship resolves to a part the package has, in
    /// order, with the part each names.
    pub(crate) fn slide_entries(&self, root: impl Into<Option<Node>>, prels: &opc::Rels) -> Vec<SldEntry> {
        todo!()
    }
}

/// entryOf returns the one slide list entry of part, or an
/// operation_failed at field when the list names the slide more than
/// once.
pub(crate) fn entry_of(entries: &[SldEntry], part: &str, field: &str) -> std::result::Result<SldEntry, gostd::Error> {
    todo!()
}

/// sectionSlides returns the p14:sldId elements of the presentation's
/// sections (p14:sectionLst/p14:section/p14:sldIdLst) that name slide id,
/// and whether the presentation has sections at all.
pub(crate) fn section_slides(root: Node, id: &str) -> Option<Vec<Node>> {
    todo!()
}

impl SlideDelete {
    /// apply deletes the slide and what only it reaches.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// relEdge is one internal relationship of the package: the keys of its
/// source ("/" for the package) and target parts, the source's name and
/// the relationship's id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RelEdge {
    pub(crate) src: String,
    pub(crate) target: String,
    pub(crate) name: String,
    pub(crate) rid: String,
}

impl Tx {
    /// heldBy returns the slide part and every part only it holds, sorted:
    /// the parts the slide reaches through internal relationships that no
    /// relationship from a part outside that set targets (the rule media
    /// release follows: a part goes only when nothing else in the package,
    /// reached or not, refers to it). It also returns the relationships to
    /// the slide from parts outside the set other than the presentation. A
    /// relationships part that cannot be read refuses the operation: what it
    /// refers to is unknown.
    pub(crate) fn held_by(&self, part: &str, pres: &str) -> std::result::Result<(Vec<String>, Vec<InLink>), gostd::Error> {
        todo!()
    }
}

/// inLink is a relationship rid of part src to the slide being deleted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct InLink {
    pub(crate) src: String,
    pub(crate) rid: String,
}

impl Tx {
    /// unusedLinks returns the relationships to the slide that nothing in
    /// their part refers to any more (left by an object.delete of the shape
    /// whose action used it), which slide.delete removes with the slide. A
    /// relationship an attribute still uses is a link (a hyperlink or action
    /// that jumps to the slide, a zoom): it refuses the operation, as does a
    /// part that cannot be read to tell.
    pub(crate) fn unused_links(&self, name: &str, in_: &[InLink]) -> std::result::Result<Vec<InLink>, gostd::Error> {
        todo!()
    }
}

/// isRelAttr reports whether attribute a of element n is in the
/// relationships namespace (r:id, r:embed, r:link), whose value names a
/// relationship of the part.
pub(crate) fn is_rel_attr(n: Node, a: &ooxml_tree::Attribute) -> bool {
    todo!()
}

/// linkSource names the part a link comes from: a slide by its address,
/// anything else by its part name.
pub(crate) fn link_source(part: &str) -> String {
    todo!()
}

/// namesOf returns the elements of the presentation part that name the
/// slide through one of the relationship ids rids (its p:sldId entries
/// and the p:sld entries of custom shows), and the p:sldId@id of each
/// slide list entry. Any other element holding one of the ids is an
/// error: the tool does not know what removing the slide would do to it.
pub(crate) fn names_of(root: Node, rids: &std::collections::BTreeMap<String, bool>) -> std::result::Result<(Vec<Node>, std::collections::BTreeMap<String, bool>), gostd::Error> {
    todo!()
}

impl SlideReorder {
    /// apply moves the slide beside the other one, in the slide list and,
    /// when the deck has sections, into the other slide's section.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// reslot moves n immediately before or after ref. When both are entries
/// of one list, the whitespace between the entries stays where it is:
/// each entry whose place changes is replaced, in its place, by a copy
/// of the one that goes there (an entry is one empty element, p:sldId or
/// p14:sldId, so the copy is its bytes), and moves that end where they
/// started leave the list's bytes as they were. Entries of two lists (a
/// slide joining another section) move as put moves them.
pub(crate) fn reslot(h: &ooxml_edit::Handle, n: impl Into<Option<Node>>, ref_: impl Into<Option<Node>>, position: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// put moves n immediately before or after ref through the region h.
pub(crate) fn put(h: &ooxml_edit::Handle, n: impl Into<Option<Node>>, ref_: impl Into<Option<Node>>, position: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// moved returns the slide order with part moved immediately before or
/// after to.
pub(crate) fn moved(slides: &[String], part: &str, to: &str, position: &str) -> Vec<String> {
    todo!()
}

impl Tx {
    /// DeletedSlides returns the addresses (slide3) of the slides the plan
    /// deleted so far, in the order deleted.
    pub fn deleted_slides(&self) -> Vec<String> {
        todo!()
    }

    /// MovedSlides returns the addresses of the slides whose index a
    /// slide.reorder changed so far (the moved slide and those it passed),
    /// each once, in the order first changed.
    pub fn moved_slides(&self) -> Vec<String> {
        todo!()
    }
}
