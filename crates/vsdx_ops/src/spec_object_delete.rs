use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ObjectDeleteSpec is object.delete: remove an object (a group with its children) and every Connect row that names it.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_object_delete.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ObjectDeleteSpec {
    #[tag(json = "at", doc = "A shape address as read shows it (page0/s1), or $name.")]
    pub at: String,
}

impl Checker for ObjectDeleteSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for ObjectDeleteSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl ObjectDeleteSpec {
    /// DecodePlan implements cli.PlanDecoder for object.delete.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule object.delete breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// objectDeleteRules are object.delete's document-independent checks,
/// in the order its check returns them. Chunk CC7.
pub(crate) static OBJECT_DELETE_RULES: &'static [&'static str] = &["at must be a shape address or $name"];

/// objectDeleteRefuses are object.delete's document-dependent
/// refusals, one per line. Chunk CC7.
pub(crate) static OBJECT_DELETE_REFUSES: &'static [&'static str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "a member of a container or list (Relationships DEPENDSON): its geometry and membership are not edited in v1",
    "masters and stencils: a master shape or a shape in a stencil cannot be edited",
    "a sub-shape a master instance inherits",
];

// PORT: Go func init here.
