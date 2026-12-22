use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ObjectReorderSpec is object.reorder: move an object in paint order within its parent: to "front", "back", or before or after another object of the same parent (to and position), as pptx's object.reorder.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_object_reorder.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ObjectReorderSpec {
    #[tag(json = "at", doc = "A shape address as read shows it (page0/s1), or $name.")]
    pub at: String,
    #[tag(json = "to", doc = "front, back, or a shape address of the same parent, as read shows paint order.")]
    pub to: String,
    #[tag(json = "position", plan = "optional", doc = "Before or after the shape in to; with front or back it is refused.", enum_ = "before,after")]
    pub position: String,
}

impl Checker for ObjectReorderSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for ObjectReorderSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl ObjectReorderSpec {
    /// DecodePlan implements cli.PlanDecoder for object.reorder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule object.reorder breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// objectReorderRules are object.reorder's document-independent
/// checks, in the order its check returns them. Chunk CC7.
pub(crate) static OBJECT_REORDER_RULES: &'static [&'static str] = &[
    "at must be a shape address or $name",
    "to must be front, back or a shape address",
    "position goes with a shape in to, not front or back",
    "position (before or after) is needed with a shape in to",
];

/// objectReorderRefuses are object.reorder's document-dependent
/// refusals, one per line. Chunk CC7.
pub(crate) static OBJECT_REORDER_REFUSES: &'static [&'static str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: a master shape (masters cannot be edited) or a shape in a stencil cannot be edited",
    "reorder relative to an object of another parent",
    "reorder relative to itself",
];

// PORT: Go func init here.
