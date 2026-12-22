use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RevisionNumber is the number read shows the kth listed revision (k
/// from 1) with the stored w:id id under (docs/contract.md, section 6;
/// ruling B46): the id for the first, "id~k" for each later one, as a
/// repeated paragraph id is numbered.
pub fn revision_number(id: &str, k: i64) -> String {
    todo!()
}

/// RevisionNumbers are the numbers of the revisions whose id an earlier
/// listed revision holds: the kth with an id (k from 2) maps to "id~k".
/// A revision it does not hold is shown under its stored id. Nil when no
/// listed id repeats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevisionNumbers(pub std::collections::HashMap<Node, String>);

impl RevisionNumbers {
    /// Of returns the number read shows revision rev under.
    pub fn of(&self, rev: impl Into<Option<Node>>) -> String {
        todo!()
    }
}

/// numberRevisions numbers revs, read --kind revisions' list in order:
/// the first revision with an id keeps it, the kth after it is "id~k".
/// It returns nil when no id repeats.
pub(crate) fn number_revisions(revs: &[Node]) -> RevisionNumbers {
    todo!()
}

/// storyRevisions lists, in read --kind revisions' order, the revisions
/// of the main document x and of the header and footer parts the
/// sections use (ChromePartNames), read with part: per part
/// revise.Revisions, the one walk the list and the revision address
/// resolver share.
pub(crate) fn story_revisions(pkg: &docx_model::Package, x: &docx_model::XML, part: &mut dyn FnMut(&str) -> Option<Rc<docx_model::XML>>) -> Vec<Node> {
    todo!()
}

/// noteRevisions lists the revisions of the footnotes and endnotes parts,
/// read with part, in read --kind revisions' order (each part's
/// revise.Revisions from its root), keeping those keep accepts.
pub(crate) fn note_revisions(part: &mut dyn FnMut(&str) -> Option<Rc<docx_model::XML>>, keep: &mut dyn FnMut(Node) -> bool) -> Vec<Node> {
    todo!()
}

/// StoryRevisionNumbers numbers the revisions of the body and of the
/// header and footer parts the sections use, as read's markup shows them
/// when the footnotes and endnotes hold no revision (with note revisions,
/// NotesShownOf's Number). Nil when no id repeats.
pub fn story_revision_numbers(pkg: &docx_model::Package, x: &Rc<docx_model::XML>) -> RevisionNumbers {
    todo!()
}

/// partsOf returns the parsed parts of names that part finds.
pub(crate) fn parts_of(part: &mut dyn FnMut(&str) -> Option<Rc<docx_model::XML>>, names: &[String]) -> Vec<Rc<docx_model::XML>> {
    todo!()
}

/// idsRepeat reports whether two revision-like elements of xs (an
/// insertion, deletion or move wrapper, or an element whose local name
/// ends in "Change") carry the same w:id: a cheap test, over a superset
/// of the listed revisions, that numbering can find no repeat when it is
/// false. One walk of each tree; no list of paragraphs is built.
pub(crate) fn ids_repeat(xs: &[Rc<docx_model::XML>]) -> bool {
    todo!()
}

impl Renderer {
    /// revisionNumbers returns the numbers the markup shows revisions under
    /// (ruling B46): read --kind revisions' list (the body, the header and
    /// footer parts the sections use, then the revisions inside the
    /// footnotes and endnotes the asides show) numbered by numberRevisions.
    /// It is nil, after one walk of those parts, when no id repeats; it
    /// renders the document once more (to learn which notes are shown) only
    /// when a note revision's id repeats.
    pub(crate) fn revision_numbers(&self, ids: &std::collections::HashMap<Node, docx_model::ParaID>) -> RevisionNumbers {
        todo!()
    }
}

/// idsRepeatIn reports whether a revision of notes repeats the id of a
/// revision of stories or of another of notes: whether the notes' numbers
/// depend on which notes are shown.
pub(crate) fn ids_repeat_in(stories: &[Node], notes: &[Node]) -> bool {
    todo!()
}

impl Renderer {
    /// number is the escaped number revision rev shows in the markup
    /// (RevisionNumbers.Of over the render's numbers).
    pub(crate) fn number(&self, rev: impl Into<Option<Node>>) -> String {
        todo!()
    }
}
