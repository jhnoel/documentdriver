use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// GroupCreateSpec is group.create: wrap shapes of one container in a
/// new group, as pptx's group.create does and as Visio's Group command
/// writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupCreateSpec {
    #[tag(
        json = "at",
        doc = "The shapes to group: shape addresses as read shows them (page0/s1) or $name, two or more, all in one container (the page or one group)."
    )]
    pub at: Vec<String>,
    #[tag(
        json = "as,omitempty",
        plan = "optional",
        doc = "A name for the new group; later operations write $name for it."
    )]
    pub as_: String,
    #[tag(
        json = "name,omitempty",
        plan = "optional",
        doc = "The group's name, as read shows name."
    )]
    pub name: Option<String>,
}

impl Runner for GroupCreateSpec {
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

/// GroupUngroupSpec is group.ungroup: move a group's children into its
/// container and remove the group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupUngroupSpec {
    #[tag(
        json = "at",
        doc = "A group address as read shows it (page0/s3), or $name."
    )]
    pub at: String,
}

impl Runner for GroupUngroupSpec {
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

impl GroupCreateSpec {
    /// DecodePlan implements cli.PlanDecoder for group.create.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), may("as"), may("name").xml()],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl Checker for GroupCreateSpec {
    /// check reports the first rule group.create breaks (groupCreateRules).
    fn check(&self) -> Option<(String, String)> {
        if self.at.len() < 2 {
            return broken(GROUP_CREATE_RULES[0], "at");
        }
        let mut seen = std::collections::HashSet::new();
        for (i, a) in self.at.iter().enumerate() {
            let field = format!("at[{i}]");
            if let Some((msg, _)) =
                need_address(a, &field, "a shape address", &[vsdx_vsd::KIND_SHAPE])
            {
                return Some((msg, field));
            }
            if !seen.insert(a) {
                return broken(GROUP_CREATE_RULES[1], &field);
            }
        }
        if !self.as_.is_empty() && !cli::valid_alias(&self.as_) {
            return broken(GROUP_CREATE_RULES[2], "as");
        }
        None
    }
}

impl GroupUngroupSpec {
    /// DecodePlan implements cli.PlanDecoder for group.ungroup.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(v, path, d, &[need("at")], &mut |name, v, path, d| {
            self.decode_field(name, v, path, d);
        });
    }
}

impl Checker for GroupUngroupSpec {
    /// check reports the first rule group.ungroup breaks.
    fn check(&self) -> Option<(String, String)> {
        need_address(&self.at, "at", "a shape address", &[vsdx_vsd::KIND_SHAPE])
    }
}

/// groupCreateRules are group.create's document-independent checks, in
/// the order its check returns them ("at[i] must be a shape address or
/// $name" is checked per entry between the first two).
pub(crate) static GROUP_CREATE_RULES: &[&str] = &[
    "at must list two or more shapes",
    "at must not name a shape twice",
    "as must match [A-Za-z_][A-Za-z0-9_]*",
];

/// groupCreateRefuses are group.create's document-dependent refusals.
pub(crate) static GROUP_CREATE_REFUSES: &[&str] = &[
    "shapes of different containers: group shapes of one container (the page or one group)",
    "masters and stencils: a master shape or a shape in a stencil cannot be edited",
    "containers/lists/callouts and their members (User.msvStructureType, Relationships)",
    "a sub-shape a master instance inherits",
    "scaled-page geometry: a page with a drawing scale",
    "a shape whose transform is not derived (its box cannot be found)",
    NO_FREE_SHAPE_ID,
];

/// groupUngroupRules are group.ungroup's document-independent checks.
pub(crate) static GROUP_UNGROUP_RULES: &[&str] = &["at must be a shape address or $name"];

/// groupUngroupRefuses are group.ungroup's document-dependent refusals.
pub(crate) static GROUP_UNGROUP_REFUSES: &[&str] = &[
    "a shape that is not a group, or a master instance (its sub-shapes come from the master)",
    "a group that holds text, shape data or a comment, which ungrouping would delete",
    "a group a Connect row names (glued to or from): the glue would point at nothing",
    "masters and stencils, containers/lists/callouts, a scaled page, as group.create",
];

/// noFreeShapeID is the refusal of every op that makes a shape when
/// the page has no ID left for it (edit.ShapeIDsExhausted).
pub(crate) const NO_FREE_SHAPE_ID: &str = "a page with no free shape ID: the highest ID it holds or names (a Connect row, a Sheet.N! formula reference) is 4294967295, and new IDs are above every ID the page holds or names";
