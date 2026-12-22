use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// noteKind names one kind of note: its notes part's relationship type,
/// its element and its reference element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NoteKind {
    pub(crate) rel: String,
    pub(crate) note: String,
    pub(crate) ref_: String,
}

/// noteKinds are footnotes and endnotes.
// PORT: the Go variable noteKinds (notes_unused.go:31); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn note_kinds() -> [NoteKind; 2] {
    todo!()
}

/// noteRefs are the note ids references name, one set per kind (the
/// index of noteKinds).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NoteRefs(pub [std::collections::BTreeMap<String, bool>; 2]);

impl NoteRefs {
    /// add records reference element n, when it is one, by its kind and id.
    pub(crate) fn add(&mut self, n: impl Into<Option<Node>>, space: &str) {
        todo!()
    }
}

/// refsVisitor is a tree.Visitor that collects the note references of a
/// scanned part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RefsVisitor {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) refs: NoteRefs,
}

impl ooxml_tree::Visitor for RefsVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl RefsVisitor {
    /// Start records n when it is a note reference.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End closes n's namespace scope.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores text and the other leaves.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Workspace {
    /// treeRefs adds the note references in part's working tree to refs.
    pub(crate) fn tree_refs(&self, part: &str, refs: &mut NoteRefs) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// isSeparator reports whether note element n is one of the notes Word
/// keeps in every notes part (a separator, a continuation separator or
/// a continuation notice), which no reference names.
pub(crate) fn is_separator(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// noteCandidate is a note no reference names now.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NoteCandidate {
    pub(crate) part: String,
    pub(crate) kind: i64,
    pub(crate) n: Node,
    pub(crate) made: bool,
}

impl Workspace {
    /// DropUnreferencedNotes removes each footnote and endnote of the main
    /// document that no reference names any more and that a reference of
    /// the input's main document named, or that this plan made. Run after
    /// the last operation, before DropUnused (which then removes a notes
    /// part this plan made and left with its separators only). It does
    /// nothing when the main document was not changed. It declares what it
    /// changes.
    pub fn drop_unreferenced_notes(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// unreferencedNotes returns the notes of the notes parts (parts, by
    /// kind; "" for a kind the document has none of) whose id no reference
    /// of now names, separators left out.
    pub(crate) fn unreferenced_notes(&self, parts: &[String; 2], now: &NoteRefs) -> std::result::Result<Vec<NoteCandidate>, gostd::Error> {
        todo!()
    }

    /// otherRefs adds to refs the note references of the main document's
    /// headers, footers, comments and notes parts (parts).
    pub(crate) fn other_refs(&self, parts: &[String; 2], refs: &mut NoteRefs) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// inputRefs returns the note references of the main document as the
    /// input stored it, read from its original bytes without a tree.
    pub(crate) fn input_refs(&self) -> std::result::Result<NoteRefs, gostd::Error> {
        todo!()
    }
}

/// onlySeparators reports whether the root of a notes part holds no
/// element but separator notes: a part this plan made whose notes were
/// all removed again.
pub(crate) fn only_separators(root: Node) -> bool {
    todo!()
}

impl Workspace {
    /// dropImpliedNoteProps removes the settings' w:footnotePr or
    /// w:endnotePr (for notes relationship type rel) that a note writer
    /// added with the notes part it made (marked implied), when the part
    /// goes again. It declares what it changes.
    pub(crate) fn drop_implied_note_props(&self, rel: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

gostd::sentinel! {
    /// errUnknownRefs is otherRefs' error for a part that may hold note
    /// references and cannot be read (contract section 10).
    pub(crate) fn err_unknown_refs = "docx edit: a part that may hold note references cannot be read"
}
