use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PageDeleteSpec is page.delete: delete a page: its pages.xml entry, its part, Override and relationship.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_page_delete.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct PageDeleteSpec {
    #[tag(json = "at", doc = "A page address as read shows it (page0), or $name.")]
    pub at: String,
}

impl Checker for PageDeleteSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for PageDeleteSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl PageDeleteSpec {
    /// DecodePlan implements cli.PlanDecoder for page.delete.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule page.delete breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// pageDeleteRules are page.delete's document-independent checks, in
/// the order its check returns them. Chunk CC7.
pub(crate) static PAGE_DELETE_RULES: &'static [&'static str] = &["at must be a page address or $name"];

/// pageDeleteRefuses are page.delete's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PAGE_DELETE_REFUSES: &'static [&'static str] = &[
    "deleting the last foreground page",
    "deleting a page another page uses as its background",
];

// PORT: Go func init here.
