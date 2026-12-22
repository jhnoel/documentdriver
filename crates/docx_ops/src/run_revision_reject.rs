use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RejectRevisions is revision.reject (docxdriver's revision_settle with
/// action reject).
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct RejectRevisions {
    #[tag(json = "at", doc = "One revision (`revision:7`), or the body paragraphs whose revisions are settled. Not with `all`.", default_ = "null")]
    pub at: Option<RevisionScope>,
    #[tag(json = "all,omitzero", doc = "Every revision of the document.", default_ = "false")]
    pub all: bool,
    #[tag(json = "author", doc = "Only this author's revisions (with all or paragraphs).", default_ = "null")]
    pub author: Option<RevisionAuthor>,
}

impl Spec for RejectRevisions {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRevisionReject is revision.reject's entry in the operation table.
// PORT: the Go variable opRevisionReject (run_revision_reject.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_revision_reject() -> OpDef {
    todo!()
}

impl RejectRevisions {
    /// Run rejects the revisions (the shared settle is in
    /// run_revision_accept.go).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
