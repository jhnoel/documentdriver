use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DocumentSetProperties is document.set_properties: the workbook's core
/// properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DocumentSetProperties {
    #[tag(json = "title", doc = "The title (dc:title in docProps/core.xml), as read's properties show it; \"\" writes an empty one.")]
    pub title: Option<String>,
    #[tag(json = "subject", doc = "The subject (dc:subject).")]
    pub subject: Option<String>,
    #[tag(json = "creator", doc = "The author (dc:creator).")]
    pub creator: Option<String>,
    #[tag(json = "keywords", doc = "The keywords (cp:keywords), one string as read shows it.")]
    pub keywords: Option<String>,
    #[tag(json = "description", doc = "The description, Excel's Comments (dc:description).")]
    pub description: Option<String>,
    #[tag(json = "category", doc = "The category (cp:category).")]
    pub category: Option<String>,
    #[tag(json = "content_status", doc = "The content status (cp:contentStatus).")]
    pub content_status: Option<String>,
}

impl Spec for DocumentSetProperties {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opDocumentSetProperties is document.set_properties's entry in the
/// operation table.
// PORT: the Go variable opDocumentSetProperties (run_document_set_properties.go:24); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_document_set_properties() -> OpDef {
    todo!()
}

/// storableRules are document.set_properties's rules that each property
/// holds only characters XML can store, one per field (its path).
pub(crate) fn storable_rules() -> Vec<Rule> {
    todo!()
}

impl DocumentSetProperties {
    /// values returns the properties the operation sets, by key.
    pub(crate) fn values(&self) -> ooxml_coreprops::Values {
        todo!()
    }

    /// Run sets the core properties it names (coreprops.Set), adding the
    /// core properties part, registered and related from the package, when
    /// the workbook has none. A value the part already holds writes nothing;
    /// a part that cannot be read is the unreadable target. No value,
    /// formula or structure changes, so it asks for no recalculation.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
