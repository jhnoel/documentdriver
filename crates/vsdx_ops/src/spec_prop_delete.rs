use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// PropDeleteSpec is prop.delete: delete a shape data row; a row the master defines is hidden with Del="1" (the shape stops inheriting it).
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_prop_delete.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PropDeleteSpec {
    #[tag(
        json = "at",
        doc = "A shape data row address ({prop-address}) or $name."
    )]
    pub at: String,
}

impl Runner for PropDeleteSpec {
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

impl PropDeleteSpec {
    /// DecodePlan implements cli.PlanDecoder for prop.delete.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(v, path, d, &[need("at")], &mut |name, v, path, d| {
            self.decode_field(name, v, path, d);
        });
    }
}

impl Checker for PropDeleteSpec {
    /// check reports the first rule prop.delete breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        need_address(
            &self.at,
            "at",
            "a shape data row address",
            &[vsdx_vsd::KIND_PROP],
        )
    }
}

/// propDeleteRules are prop.delete's document-independent checks, in
/// the order its check returns them. Chunk CC7.
pub(crate) static PROP_DELETE_RULES: &[&str] = &["at must be a shape data row address or $name"];

/// propDeleteRefuses are prop.delete's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PROP_DELETE_REFUSES: &[&str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: at must name a page shape data row, not a master shape",
    "a data-linked shape data row",
];
