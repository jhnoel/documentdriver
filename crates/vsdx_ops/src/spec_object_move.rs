use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ObjectMoveSpec is object.move: translate an object by dx, dy (points, or the plan's units), as pptx's object.move.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_object_move.go.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct ObjectMoveSpec {
    #[tag(json = "at", doc = "A shape address as read shows it (page0/s1), or $name.")]
    pub at: String,
    #[tag(json = "dx", plan = "optional", doc = "Translation in points, or the plan's units, as read's box moves.", default_ = "0")]
    pub dx: f64,
    #[tag(json = "dy", plan = "optional", doc = "Translation in points, or the plan's units, as read's box moves.", default_ = "0")]
    pub dy: f64,
}

impl Checker for ObjectMoveSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for ObjectMoveSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl ObjectMoveSpec {
    /// DecodePlan implements cli.PlanDecoder for object.move.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule object.move breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// objectMoveRules are object.move's document-independent checks, in
/// the order its check returns them. Chunk CC7.
pub(crate) static OBJECT_MOVE_RULES: &'static [&'static str] = &["at must be a shape address or $name"];

/// objectMoveRefuses are object.move's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static OBJECT_MOVE_REFUSES: &'static [&'static str] = &[
    "formula-bound cells: a cell bound to a formula vsdx does not evaluate (a group member's cell bound to its own group's size, Sheet.<group>!Width*k or Height*k, is not refused: it gets its new value and the formula goes)",
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "a member of a container or list (Relationships DEPENDSON): its geometry and membership are not edited in v1",
    "scaled-page geometry: geometry is not edited on a page with a drawing scale",
    "masters and stencils: a master shape or a shape in a stencil cannot be edited",
    "both-ends-glued move: a connector glued at both ends cannot be moved (set from_glue or to_glue to none first)",
    "a connector whose ends coincide",
];

// PORT: Go func init here.
