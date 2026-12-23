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
        doc = "A shape address as read shows it (page0/s1), or $name: a shape, group, connector or picture. The copy keeps the glue between shapes that are copied together; glue of a copied connector to any other shape is dropped, its end left where it is."
    )]
    pub at: String,
    #[tag(
        json = "as,omitempty",
        plan = "optional",
        doc = "A name for the copy; later operations write $name for it."
    )]
    pub as_: String,
    #[tag(
        json = "name,omitempty",
        plan = "optional",
        doc = "The copy's name, as read shows name; left out, the original's."
    )]
    pub name: Option<String>,
    #[tag(
        json = "dx",
        type_ = "length",
        plan = "optional",
        doc = "Moves the copy by this much, in points or the plan's units, as object.move's dx (0: the copy lies on the original).",
        default_ = "0"
    )]
    pub dx: f64,
    #[tag(
        json = "dy",
        type_ = "length",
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
            &[need("at"), may("as"), may("name"), may("dx"), may("dy")],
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
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout, or a member of one, the shape or any shape inside it",
    "a shape an instance has from its master: duplicate the instance",
    "an embedded object or ink, the shape or any shape inside it",
    "a shape whose ID another shape on the page has",
    "a formula in the copy that names another shape by its name, which cannot follow the copy",
    "glue from a copied shape to one that is not copied, by anything but a connector's ends",
    "a page on which too few shape IDs above those in use are left",
    "a shape with a defect that would be written twice: invalid_output",
    "with dx or dy, what object.move refuses of the copy (at; the message names the copy)",
];
