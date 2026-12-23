use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// ObjectDeleteSpec is object.delete: remove an object (a group with its children) and every Connect row that names it.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_object_delete.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ObjectDeleteSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name."
    )]
    pub at: String,
}

impl Runner for ObjectDeleteSpec {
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

impl ObjectDeleteSpec {
    /// DecodePlan implements cli.PlanDecoder for object.delete.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(v, path, d, &[need("at")], &mut |name, v, path, d| {
            self.decode_field(name, v, path, d);
        });
    }
}

impl Checker for ObjectDeleteSpec {
    /// check reports the first rule object.delete breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        need_address(&self.at, "at", "a shape address", &[vsdx_vsd::KIND_SHAPE])
    }
}

/// objectDeleteRules are object.delete's document-independent checks,
/// in the order its check returns them. Chunk CC7.
pub(crate) static OBJECT_DELETE_RULES: &[&str] = &["at must be a shape address or $name"];

/// objectDeleteRefuses are object.delete's document-dependent
/// refusals, one per line. Chunk CC7.
pub(crate) static OBJECT_DELETE_REFUSES: &[&str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "a member of a container or list (Relationships DEPENDSON): its geometry and membership are not edited in v1",
    "masters and stencils: a master shape or a shape in a stencil cannot be edited",
    "a sub-shape a master instance inherits",
];
