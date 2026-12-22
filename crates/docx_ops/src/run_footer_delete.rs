use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ClearFooter is footer.delete (docxdriver's clear_footer).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ClearFooter {
    #[tag(json = "at")]
    pub at: SectionAddress,
    #[tag(json = "kind", default_ = "null")]
    pub kind: Option<ChromeKind>,
}

impl Spec for ClearFooter {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opFooterDelete is footer.delete's entry in the operation table.
// PORT: the Go variable opFooterDelete (run_footer_delete.go:10); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_footer_delete() -> OpDef {
    todo!()
}

impl ClearFooter {
    /// Run deletes the section's footer of a kind (deleteStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
