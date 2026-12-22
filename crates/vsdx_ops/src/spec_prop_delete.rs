use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PropDeleteSpec is prop.delete: delete a shape data row; a row the master defines is hidden with Del="1" (the shape stops inheriting it).
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_prop_delete.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct PropDeleteSpec {
    #[tag(json = "at", doc = "A shape data row address ({prop-address}) or $name.")]
    pub at: String,
}

impl Checker for PropDeleteSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for PropDeleteSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl PropDeleteSpec {
    /// DecodePlan implements cli.PlanDecoder for prop.delete.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule prop.delete breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// propDeleteRules are prop.delete's document-independent checks, in
/// the order its check returns them. Chunk CC7.
pub(crate) static PROP_DELETE_RULES: &'static [&'static str] = &["at must be a shape data row address or $name"];

/// propDeleteRefuses are prop.delete's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PROP_DELETE_REFUSES: &'static [&'static str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: at must name a page shape data row, not a master shape",
    "a data-linked shape data row",
];

// PORT: Go func init here.
