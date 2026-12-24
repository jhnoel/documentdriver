use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// ObjectMoveSpec is object.move: translate an object by dx, dy (points, or the plan's units), as pptx's object.move.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_object_move.go.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ObjectMoveSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name."
    )]
    pub at: String,
    #[tag(
        json = "dx",
        type_ = "length",
        plan = "optional",
        doc = "How far to the right, in points or the plan's units. A connector moves by its ends that are not glued; ends glued to a shape that moves follow it, and those that cannot are reported as a hazard.",
        default_ = "0"
    )]
    pub dx: f64,
    #[tag(
        json = "dy",
        type_ = "length",
        plan = "optional",
        doc = "How far down, in points or the plan's units.",
        default_ = "0"
    )]
    pub dy: f64,
}

impl Runner for ObjectMoveSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

impl ObjectMoveSpec {
    /// DecodePlan implements cli.PlanDecoder for object.move.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), may("dx"), may("dy")],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl Checker for ObjectMoveSpec {
    /// check reports the first rule object.move breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        need_address(&self.at, "at", "a shape address", &[vsdx_vsd::KIND_SHAPE])
    }
}

/// objectMoveRules are object.move's document-independent checks, in
/// the order its check returns them. Chunk CC7.
pub(crate) static OBJECT_MOVE_RULES: &[&str] = &["at must be a shape address or $name"];

/// objectMoveRefuses are object.move's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static OBJECT_MOVE_REFUSES: &[&str] = &[
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout, or a member of one",
    "a page with a drawing scale",
    "a cell bound to a formula the tool does not evaluate, except one of a group member that follows its group's size, which gets the new value in its place; detail lists the cells (at)",
    "a connector glued at both ends: give from_glue or to_glue \"none\" first, with object.set",
    "a connector whose ends coincide",
];
