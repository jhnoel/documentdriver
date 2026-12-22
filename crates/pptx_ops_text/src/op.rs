use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Object is what the text operations need from an edit.Handle, which
/// implements it (ReplaceParagraphs is the mutator the text operations
/// added to it).
pub trait Object {
    /// Branches returns the number of mc:AlternateContent branch elements
    /// of the object (1 outside mc:AlternateContent).
    fn branches(&self) -> i64;
    /// Elem returns the element of branch i (0 is the projected branch)
    /// for reading.
    fn elem(&self, i: i64) -> Node;
    /// Ensure makes sure the element at parent has a child named c, in
    /// every branch, placed in schema order (edit.Handle.Ensure).
    fn ensure(&self, parent: &ooxml_edit::Path, c: &ooxml_edit::Name) -> std::result::Result<(), gostd::Error>;
    /// OriginalTextBody returns branch i's text body as the input held
    /// it, detached, for reading; nil when the input had none (the
    /// object or its text body is the plan's).
    fn original_text_body(&self, i: i64) -> std::result::Result<Option<Node>, gostd::Error>;
    /// ReplaceParagraphs replaces, in each branch i with frags[i] not nil,
    /// the children of the text body (TextBody) from its first a:p to its
    /// last a:p inclusive (whatever lies between them included) with the
    /// nodes parsed from frags[i]: a sequence of a:p elements whose
    /// prefixes are in scope at the p:txBody or declared on the elements
    /// themselves. When the p:txBody has no a:p, the nodes go after
    /// a:lstStyle, else after a:bodyPr. a:bodyPr and a:lstStyle are never
    /// touched. A nil frags[i] leaves branch i as it is. Nothing changes
    /// unless every listed branch can be changed: each must have a
    /// p:txBody with an a:bodyPr and each fragment must parse as one or
    /// more a:p elements.
    fn replace_paragraphs(&self, frags: &[Option<Vec<u8>>]) -> std::result::Result<(), gostd::Error>;
    /// TextBody returns branch i's text body for reading (the object's
    /// p:txBody, or a table cell's a:txBody), nil when it has none.
    fn text_body(&self, i: i64) -> Option<Node>;
}

impl Object for pptx_ops_edit::Handle {
    fn branches(&self) -> i64 {
        todo!() // PORT: call the method of the same name
    }
    fn elem(&self, i: i64) -> Node {
        todo!() // PORT: call the method of the same name
    }
    fn ensure(&self, parent: &ooxml_edit::Path, c: &ooxml_edit::Name) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn original_text_body(&self, i: i64) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn replace_paragraphs(&self, frags: &[Option<Vec<u8>>]) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn text_body(&self, i: i64) -> Option<Node> {
        todo!() // PORT: call the method of the same name
    }
}

/// Rels is what text.set needs of the relationships of the object's part:
/// reading hyperlink targets (Ctx; colours are not displayed, so Color
/// returns ("", true)), finding or adding an external hyperlink
/// relationship, and removing relationships nothing refers to any more.
pub trait Rels {
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String>;
    /// Hyperlink returns the id of an external hyperlink relationship to
    /// target: an existing one with the same target (PowerPoint shares one
    /// among the runs of a link), else a new one with the next free id.
    fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error>;
    fn link(&self, rid: &str) -> Option<(String, bool)>;
    /// Prune removes each of the relationships rids that nothing in the
    /// part refers to any more.
    fn prune(&self, rids: &[String]) -> std::result::Result<(), gostd::Error>;
}

impl Rels for pptx_ops_edit::PartRels {
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        todo!() // PORT: call the method of the same name
    }
    fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!() // PORT: call the method of the same name
    }
    fn prune(&self, rids: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// linkIDs returns the relationship ids of the click hyperlinks in body.
pub(crate) fn link_ids(body: impl Into<Option<Node>>) -> Vec<String> {
    todo!()
}

/// txBody returns the p:txBody of an object element, or nil.
pub(crate) fn tx_body(e: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// Set is text.set: it makes the object's text body show html. The
/// object's a:bodyPr and a:lstStyle are kept as they are; a shape without
/// a text body gets one with an empty a:bodyPr. When the body read shows
/// (the projected mc:AlternateContent branch) already shows html (colours
/// compared as written, not as displayed), nothing is touched, in any
/// branch. After writing it reads every branch back and fails with
/// ErrInexpressible unless each shows html. Without the part's
/// relationships, hyperlinks show as unresolved and none can be created:
/// see SetWith.
pub fn set(o: &dyn Object, html: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// SetWith is Set with the relationships of the object's part (an
/// edit.PartRels from Handle.Rels), through which hyperlinks are read,
/// reused or added; relationships of links the body no longer holds are
/// removed when nothing else in the part refers to them. Equations are
/// addressed as equation:n (see SetAt).
pub fn set_with(o: &dyn Object, html: &str, rels: Option<Rc<dyn Rels>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// SetAt is SetWith for the text of the address at (as RenderAt shows
/// it), with the equations the html leaves out listed in del. Each
/// equation of the projected branch must be sent back, as the placeholder
/// read shows (data-ref at/equation:n), exactly once, or listed in del,
/// which deletes it; anything else is a *RefError or a *MissingError, and
/// writes nothing. A placeholder keeps its equation's bytes wherever the
/// html places it.
///
/// Another branch holding the same equations follows every edit. One
/// that does not (PowerPoint's picture fallback, whose picture shows the
/// equations) is written with the html's text alone, provided every
/// equation stays, in its order; a delete or a reorder, which would leave
/// the picture showing what the choice no longer holds, fails with
/// ErrUnsupported.
///
/// also are other names of the text (an alias, $d, of an object the plan
/// made), which data-refs and del entries may use in place of at.
pub fn set_at(o: &dyn Object, html: &str, rels: Option<Rc<dyn Rels>>, at: &str, del: &[String], also: &[&str]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// ReplaceText is text.replace on an object: Replace in every branch,
/// which must hold the same number of matches. It returns the number of
/// matches found (per branch). occurrence picks one match, counting from 1
/// (0: the only one). Replacing a text with itself checks the
/// matches and touches nothing.
pub fn replace_text(o: &dyn Object, find: &str, with: &str, all: bool, occurrence: i64) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

gostd::sentinel! {
    /// ErrNoBody is returned by text.replace on an object with no text body.
    pub fn err_no_body = "the object has no text body"
}

/// inVersion returns err for the projected mc:AlternateContent version
/// of an object (i 0, the one read shows) as it is, and for another
/// version i with that said, in the plan's terms (no branch number).
pub(crate) fn in_version(i: i64, err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}
