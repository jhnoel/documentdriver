use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetProperties is document.set_properties, a contract-only operation
/// (docxdriver 0.5.2 has none): the document's core properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetProperties {
    #[tag(json = "title", doc = "The title (dc:title in docProps/core.xml), as read's properties show it; \"\" writes an empty one.")]
    pub title: Option<String>,
    #[tag(json = "subject", doc = "The subject (dc:subject).")]
    pub subject: Option<String>,
    #[tag(json = "creator", doc = "The author (dc:creator).")]
    pub creator: Option<String>,
    #[tag(json = "keywords", doc = "The keywords (cp:keywords), one string as read shows it.")]
    pub keywords: Option<String>,
    #[tag(json = "description", doc = "The description, Word's Comments (dc:description).")]
    pub description: Option<String>,
    #[tag(json = "category", doc = "The category (cp:category).")]
    pub category: Option<String>,
    #[tag(json = "content_status", doc = "The content status (cp:contentStatus).")]
    pub content_status: Option<String>,
}

impl Spec for SetProperties {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opDocumentSetProperties is document.set_properties's entry in the
/// operation table.
// PORT: the Go variable opDocumentSetProperties (run_document_set_properties.go:24); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_document_set_properties() -> OpDef {
    todo!()
}

impl SetProperties {
    /// values returns the properties the operation sets, by key.
    pub(crate) fn values(&self) -> ooxml_coreprops::Values {
        todo!()
    }

    /// Run sets the core properties it names (coreprops.Set), adding the core
    /// properties part, registered and related from the package, when the
    /// document has none. A value the part already holds writes nothing; a
    /// part that cannot be read is its unreadable target. Word records no
    /// revision for a document property, so it is applied directly in both
    /// change modes, as comments are. It never touches last_modified_by,
    /// revision or modified.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
