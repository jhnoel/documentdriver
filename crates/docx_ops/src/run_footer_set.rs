use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetFooter is footer.set (docxdriver's set_footer).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetFooter {
    #[tag(json = "at")]
    pub at: SectionAddress,
    #[tag(json = "kind", default_ = "null")]
    pub kind: Option<ChromeKind>,
    #[tag(json = "html", chars = "xml")]
    pub html: String,
    #[tag(json = "delete", doc = "Addresses of the equations and placeholders of the footer that `html` leaves out on purpose, each as read shows it.", default_ = "[]")]
    pub delete: Vec<String>,
}

impl Spec for SetFooter {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opFooterSet is footer.set's entry in the operation table.
// PORT: the Go variable opFooterSet (run_footer_set.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_footer_set() -> OpDef {
    todo!()
}

impl SetFooter {
    /// Run sets the section's footer of a kind to html's paragraphs (setStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
