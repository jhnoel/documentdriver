use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ConvertRevisionsToFormatting is revision.convert_to_formatting (docxdriver's convert_revisions_to_formatting).
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct ConvertRevisionsToFormatting {
    #[tag(json = "at", doc = "One revision (`revision:7`), or the paragraphs whose revisions are converted. Not with `all`.", default_ = "null")]
    pub at: Option<RevisionScope>,
    #[tag(json = "all,omitzero", doc = "Every revision of the document.", default_ = "false")]
    pub all: bool,
    #[tag(json = "author", doc = "Only this author's revisions (with all or paragraphs).", default_ = "null")]
    pub author: Option<RevisionAuthor>,
}

impl Spec for ConvertRevisionsToFormatting {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRevisionConvertToFormatting is revision.convert_to_formatting's entry in the operation table.
// PORT: the Go variable opRevisionConvertToFormatting (run_revision_convert_to_formatting.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_revision_convert_to_formatting() -> OpDef {
    todo!()
}

impl ConvertRevisionsToFormatting {
    /// Run settles the selected revisions into amendment formatting
    /// (revisions.rs convert_to_formatting): insertions underlined, deletions
    /// struck through and live again, paragraph marks and rows kept unmarked,
    /// property changes accepted (revise.Convert). A revision address converts
    /// the one revision it names (revisionAt, as revision.accept and
    /// revision.reject resolve it: the revision read lists under that number,
    /// "N" or "N~k", in the body, a header or footer, or a footnote or
    /// endnote read shows; none is not_found, only in notes read does not
    /// show operation_failed; docxdriver
    /// converts every revision with the id and writes the file when there is
    /// none). With all (or an author alone), the other stories all covers
    /// are converted too, as revision.accept and revision.reject settle them
    /// (revisionStoryParts: the headers and footers the sections use, the
    /// footnotes and endnotes; docxdriver 0.5.2 leaves the notes). It writes
    /// no revision, so both change modes run it alike.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// hasRevision reports whether scope holds a revision element sel picks.
pub(crate) fn has_revision(scope: Node, sel: Option<&mut dyn FnMut(Node) -> bool>) -> bool {
    todo!()
}

pub(crate) static REVISION_LOCAL: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("cellDel", true),
    ("cellIns", true),
    ("cellMerge", true),
    ("del", true),
    ("ins", true),
    ("moveFrom", true),
    ("moveTo", true),
    ("numberingChange", true),
    ("pPrChange", true),
    ("rPrChange", true),
    ("sectPrChange", true),
    ("tblGridChange", true),
    ("tblPrChange", true),
    ("tcPrChange", true),
    ("trPrChange", true),
]));
