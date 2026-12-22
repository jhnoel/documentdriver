use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// idTypes are the relationship types a source part names by id (r:id,
/// r:embed): a relationship of one of them that no attribute of its
/// source holds is unused.
pub(crate) static ID_TYPES: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
];

/// emptyTypes are the relationship types a source relates by type alone:
/// a part this plan made through one is unused when its root holds no
/// element (a comment part whose comments were deleted, a settings part
/// whose setting was turned off again).
pub(crate) static EMPTY_TYPES: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments",
    "http://schemas.microsoft.com/office/2011/relationships/commentsExtended",
    "http://schemas.microsoft.com/office/2016/09/relationships/commentsIds",
    "http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings",
];

/// notesTypes are the notes relationship types: a notes part this plan
/// made is unused when its root holds only the separator notes it was
/// made with (DropUnreferencedNotes removed its notes), and the
/// settings' note properties made with it go too.
pub(crate) static NOTES_TYPES: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes",
];

/// isType reports whether relationship type t is one of types.
pub(crate) fn is_type(t: &str, types: &[String]) -> bool {
    todo!()
}

impl Workspace {
    /// noteMade records part name as one this plan added.
    pub(crate) fn note_made(&self, name: &str) {
        todo!()
    }

    /// DropUnused removes the relationships this plan added that are unused
    /// (see idTypes and emptyTypes), and each part this plan added that is
    /// then no relationship's target, with the relationships part it has
    /// (and, the same way, the parts only it related). It runs after the
    /// last operation, before the changed parts are compared: a plan that
    /// made a comment, a header or a hyperlink and deleted it again then
    /// changes nothing. It declares what it changes.
    pub fn drop_unused(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// dropEmptyNewRels deletes each relationships part this plan added
    /// that no relationship is left in (the main document had none until a
    /// comment was added and deleted again).
    pub(crate) fn drop_empty_new_rels(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// dropUnusedOnce is one pass of DropUnused over the relationships parts
    /// the plan declared; it reports whether it removed anything.
    pub(crate) fn drop_unused_once(&self) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// unusedRels returns the relationships of source that this plan added
    /// (their elements are not in the relationships part's input bytes) and
    /// that are unused. A part of source's that cannot be read keeps them.
    pub(crate) fn unused_rels(&self, source: &str, rels: &opc::Rels, pt: &opc::Part) -> std::result::Result<Vec<opc::Relationship>, gostd::Error> {
        todo!()
    }
}

/// relElement returns the Relationship element of the relationships
/// document doc whose Id is id, or nil.
pub(crate) fn rel_element(doc: Document, id: &str) -> Option<Node> {
    todo!()
}

/// markReferenced sets ids[v] for each attribute value v under n that is
/// a key of ids: a relationship id the part names, in any attribute (a
/// value that only looks like the id keeps the relationship, which is
/// the safe side).
pub(crate) fn mark_referenced(n: Node, ids: &mut std::collections::BTreeMap<String, bool>) {
    todo!()
}

impl Workspace {
    /// targeted reports whether any relationship of a part the plan declared
    /// still targets part name.
    pub(crate) fn targeted(&self, name: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// dropPart deletes part name, which this plan added, with its
    /// relationships part, and then each part this plan added that only name
    /// related (a new header's picture). It declares what it changes.
    pub(crate) fn drop_part(&self, name: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// relsSource returns the source part of relationships part name
/// ("/word/_rels/document.xml.rels" is "/word/document.xml's"), or ""
/// for the package's own relationships or a name that is not one.
pub(crate) fn rels_source(name: &str) -> String {
    todo!()
}
