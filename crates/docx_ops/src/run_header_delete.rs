use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ClearHeader is header.delete (docxdriver's clear_header).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ClearHeader {
    #[tag(json = "at")]
    pub at: SectionAddress,
    #[tag(json = "kind", default_ = "null")]
    pub kind: Option<ChromeKind>,
}

impl Spec for ClearHeader {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opHeaderDelete is header.delete's entry in the operation table.
// PORT: the Go variable opHeaderDelete (run_header_delete.go:10); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_header_delete() -> OpDef {
    todo!()
}

impl ClearHeader {
    /// Run deletes the section's header of a kind (deleteStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
