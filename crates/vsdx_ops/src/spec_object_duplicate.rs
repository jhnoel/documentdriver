use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// ObjectDuplicateSpec is object.duplicate: copy an object (a group
/// with its children) on the same page, in front of the original, with
/// new IDs, then move the copy by dx, dy, as pptx's object.duplicate.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ObjectDuplicateSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name: a shape, group, connector or picture."
    )]
    pub at: String,
    #[tag(
        json = "as,omitempty",
        plan = "optional",
        doc = "A name for the copy; later operations write $name for it."
    )]
    pub as_: String,
    #[tag(
        json = "dx",
        plan = "optional",
        doc = "Moves the copy by this much, in points or the plan's units, as object.move's dx (0: the copy lies on the original).",
        default_ = "0"
    )]
    pub dx: f64,
    #[tag(
        json = "dy",
        plan = "optional",
        doc = "Moves the copy by this much, in points or the plan's units, y down, as object.move's dy.",
        default_ = "0"
    )]
    pub dy: f64,
}

impl Runner for ObjectDuplicateSpec {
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

impl ObjectDuplicateSpec {
    /// DecodePlan implements cli.PlanDecoder for object.duplicate.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), may("as"), may("dx"), may("dy")],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl Checker for ObjectDuplicateSpec {
    /// check reports the first rule object.duplicate breaks: its message
    /// and its field relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        if let Some(bad) = need_address(&self.at, "at", "a shape address", &[vsdx_vsd::KIND_SHAPE])
        {
            return Some(bad);
        }
        if !self.as_.is_empty() && !cli::valid_alias(&self.as_) {
            return broken(OBJECT_DUPLICATE_RULES[1], "as");
        }
        None
    }
}

/// objectDuplicateRules are object.duplicate's document-independent
/// checks, in the order its check returns them.
pub(crate) static OBJECT_DUPLICATE_RULES: &[&str] = &[
    "at must be a shape address or $name",
    "as must match [A-Za-z_][A-Za-z0-9_]*",
];

/// objectDuplicateRefuses are object.duplicate's document-dependent
/// refusals, one per line.
pub(crate) static OBJECT_DUPLICATE_REFUSES: &[&str] = &[
    "masters and stencils: a master shape or a shape in a stencil cannot be edited",
    "containers/lists/callouts and their members (User.msvStructureType, Relationships), the copied shape or any shape inside it",
    "a sub-shape a master instance inherits: duplicate the instance",
    "an OLE object or ink (a Foreign shape that is not a picture), the copied shape or any shape inside it",
    "a copied shape whose ID another shape on the page shares: references to it are ambiguous",
    "a formula in the copy that names another shape by its name, not Sheet.N!: it cannot follow the copy",
    "glue from a copied shape to a shape outside the copy by a cell other than a connector's begin or end (a control handle)",
    "a page whose highest shape ID, held or named, leaves too few above it for the copy and everything inside it (new IDs are above every ID the page holds or names, to 4294967295)",
    "with dx or dy, the refusals of object.move on the copy (scaled-page geometry, formula-bound cells)",
];
