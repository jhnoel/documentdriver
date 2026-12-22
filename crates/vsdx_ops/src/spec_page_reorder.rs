use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PageReorderSpec is page.reorder: move a page before or after another page in pages.xml order.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_page_reorder.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct PageReorderSpec {
    #[tag(json = "at", doc = "A page address as read shows it (page0), or $name.")]
    pub at: String,
    #[tag(json = "to", doc = "Another page address as read shows it (page1), or $name.")]
    pub to: String,
    #[tag(json = "position", doc = "Before or after to.", enum_ = "before,after")]
    pub position: String,
}

impl Checker for PageReorderSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for PageReorderSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl PageReorderSpec {
    /// DecodePlan implements cli.PlanDecoder for page.reorder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule page.reorder breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// pageReorderRules are page.reorder's document-independent checks,
/// in the order its check returns them. Chunk CC7.
pub(crate) static PAGE_REORDER_RULES: &'static [&'static str] = &["at must be a page address or $name", "to must be a page address or $name"];

/// pageReorderRefuses are page.reorder's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PAGE_REORDER_REFUSES: &'static [&'static str] = &["masters and stencils: at or to names a master, not a page"];

// PORT: Go func init here.
