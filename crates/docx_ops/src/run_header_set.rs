use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetHeader is header.set (docxdriver's set_header).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetHeader {
    #[tag(json = "at")]
    pub at: SectionAddress,
    #[tag(json = "kind", default_ = "null")]
    pub kind: Option<ChromeKind>,
    #[tag(json = "html", chars = "xml")]
    pub html: String,
    #[tag(json = "delete", doc = "Addresses of the equations and placeholders of the header that `html` leaves out on purpose, each as read shows it.", default_ = "[]")]
    pub delete: Vec<String>,
}

impl Spec for SetHeader {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opHeaderSet is header.set's entry in the operation table.
// PORT: the Go variable opHeaderSet (run_header_set.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_header_set() -> OpDef {
    todo!()
}

impl SetHeader {
    /// Run sets the section's header of a kind to html's paragraphs (setStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
