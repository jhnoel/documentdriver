use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetEvenAndOddHeaders is document.set_even_odd_headers (docxdriver's set_even_and_odd_headers).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetEvenAndOddHeaders {
    #[tag(json = "even_and_odd", doc = "Whether even and odd pages have their own headers and footers (w:evenAndOddHeaders in the document settings).")]
    pub even_and_odd: bool,
}

impl Spec for SetEvenAndOddHeaders {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opDocumentSetEvenOddHeaders is document.set_even_odd_headers's entry in the operation table.
// PORT: the Go variable opDocumentSetEvenOddHeaders (run_document_set_even_odd_headers.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_document_set_even_odd_headers() -> OpDef {
    todo!()
}

impl SetEvenAndOddHeaders {
    /// Run turns the document's distinct even-page headers on or off
    /// (headers.rs set_even_and_odd_headers_typed): a w:evenAndOddHeaders in
    /// the settings part where the schema puts it (and the settings part
    /// itself, related and registered, when the document has none), or none.
    /// Word records no revision for a document setting, so track mode refuses
    /// it. A document already so writes nothing; a settings part that cannot
    /// be read is its unreadable target.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
