use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// ObjectReorderSpec is object.reorder: move an object in paint order within its parent: to "front", "back", or before or after another object of the same parent (to and position), as pptx's object.reorder.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_object_reorder.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ObjectReorderSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name."
    )]
    pub at: String,
    #[tag(
        json = "to",
        doc = "front, back, or a shape address of the same parent, as read shows paint order."
    )]
    pub to: String,
    #[tag(
        json = "position",
        plan = "optional",
        doc = "Before or after the shape in to; with front or back it is refused.",
        enum_ = "before,after"
    )]
    pub position: String,
}

impl Runner for ObjectReorderSpec {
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

impl ObjectReorderSpec {
    /// DecodePlan implements cli.PlanDecoder for object.reorder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), need("to"), may("position")],
            &mut |name, v, path, d| match name {
                "position" => {
                    cli::decode_enum(d, v, path, &["before", "after"], &mut self.position);
                }
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl Checker for ObjectReorderSpec {
    /// check reports the first rule object.reorder breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        if !address_ok(&self.at, &[vsdx_vsd::KIND_SHAPE]) {
            return broken("at must be a shape address or $name", "at");
        }
        let end = self.to == "front" || self.to == "back";
        if !end && !address_ok(&self.to, &[vsdx_vsd::KIND_SHAPE]) {
            return broken("to must be front, back or a shape address", "to");
        }
        if end && !self.position.is_empty() {
            return broken(
                "position goes with a shape in to, not front or back",
                "position",
            );
        }
        if !end && self.position.is_empty() {
            return broken(
                "position (before or after) is needed with a shape in to",
                "position",
            );
        }
        None
    }
}

/// objectReorderRules are object.reorder's document-independent
/// checks, in the order its check returns them. Chunk CC7.
pub(crate) static OBJECT_REORDER_RULES: &[&str] = &[
    "at must be a shape address or $name",
    "to must be front, back or a shape address",
    "position goes with a shape in to, not front or back",
    "position (before or after) is needed with a shape in to",
];

/// objectReorderRefuses are object.reorder's document-dependent
/// refusals, one per line. Chunk CC7.
pub(crate) static OBJECT_REORDER_REFUSES: &[&str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: a master shape (masters cannot be edited) or a shape in a stencil cannot be edited",
    "reorder relative to an object of another parent",
    "reorder relative to itself",
];
