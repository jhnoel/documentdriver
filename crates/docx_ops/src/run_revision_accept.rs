use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// AcceptRevisions is revision.accept (docxdriver's revision_settle with
/// action accept).
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct AcceptRevisions {
    #[tag(json = "at", doc = "One revision (`revision:7`), or the body paragraphs whose revisions are settled. Not with `all`.", default_ = "null")]
    pub at: Option<RevisionScope>,
    #[tag(json = "all,omitzero", doc = "Every revision of the document.", default_ = "false")]
    pub all: bool,
    #[tag(json = "author", doc = "Only this author's revisions (with all or paragraphs).", default_ = "null")]
    pub author: Option<RevisionAuthor>,
}

impl Spec for AcceptRevisions {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRevisionAccept is revision.accept's entry in the operation table.
// PORT: the Go variable opRevisionAccept (run_revision_accept.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_revision_accept() -> OpDef {
    todo!()
}

impl AcceptRevisions {
    /// Run accepts the revisions.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Env {
    /// settle settles revisions (revisions.rs accept_reject_all and
    /// accept_reject_one_typed): the one revision at names (revisionAt: in
    /// the body, a header or footer, or a footnote or endnote read shows; an
    /// id two listed revisions share is refused as ambiguous, where
    /// docxdriver settles the first), or a
    /// selection: every revision of the body, of the header and footer parts
    /// the sections use and of the notes parts (all), or those of the body paragraphs at lists,
    /// narrowed to one author's when author is given. A rejection then drops
    /// the list definitions it orphaned. It writes no revision, so both change
    /// modes run it alike.
    pub(crate) fn settle(&self, at: Option<&RevisionScope>, author: Option<&RevisionAuthor>, accept: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// settleOne settles the one revision revision:id names (revisionAt: the
    /// revision read lists under that number, "N" or "N~k", in the body, a
    /// header or footer the sections use, or a footnote or endnote read
    /// shows; none is not_found, only in notes read does not show
    /// operation_failed).
    pub(crate) fn settle_one(&self, snap: &Rc<docx_model::Package>, main: &str, x: &docx_model::XML, id: &str, accept: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// settleSelected settles every revision of the body and of the other
    /// stories all covers (revisionStoryParts: the header and footer parts
    /// the sections use and the footnotes and endnotes parts, as Word's
    /// Accept All and Reject All do; docxdriver 0.5.2 leaves the notes), or, when at lists paragraphs, those of the listed body
    /// paragraphs (revise.Owners); author narrows either. A header, footer or
    /// notes part is opened as a region only when it has a revision to settle
    /// under a narrowed selection, so that an untouched part stays
    /// undeclared. It returns how many revisions it settled.
    pub(crate) fn settle_selected(&self, snap: &docx_model::Package, main: &str, x: &docx_model::XML, at: Option<&RevisionScope>, author: Option<&RevisionAuthor>, accept: bool) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }

    /// part returns the working tree of a part that exists and parses.
    pub(crate) fn part(&self, name: &str) -> Option<Rc<docx_model::XML>> {
        todo!()
    }

    /// join records a paragraph join of any story (the body, a header, a
    /// footer, the notes) with the workspace (identity and the gone id), before
    /// settling moves the content: one identity rule in every story (ruling
    /// B37).
    pub(crate) fn join(&self, h: &ooxml_edit::Handle, survivor: impl Into<Option<Node>>, absorbed: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
