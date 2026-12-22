use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// GroupCreateSpec is group.create: wrap shapes of one container in a
/// new group, as pptx's group.create does and as Visio's Group command
/// writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct GroupCreateSpec {
    #[tag(json = "at", doc = "The shapes to group: shape addresses as read shows them (page0/s1) or $name, two or more, all in one container (the page or one group).")]
    pub at: Vec<String>,
    #[tag(json = "as,omitempty", plan = "optional", doc = "A name for the new group; later operations write $name for it.")]
    pub as_: String,
    #[tag(json = "name,omitempty", plan = "optional", doc = "The group's name, as read shows name.")]
    pub name: Option<String>,
}

impl Checker for GroupCreateSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for GroupCreateSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// GroupUngroupSpec is group.ungroup: move a group's children into its
/// container and remove the group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct GroupUngroupSpec {
    #[tag(json = "at", doc = "A group address as read shows it (page0/s3), or $name.")]
    pub at: String,
}

impl Checker for GroupUngroupSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for GroupUngroupSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl GroupCreateSpec {
    /// DecodePlan implements cli.PlanDecoder for group.create.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl GroupUngroupSpec {
    /// DecodePlan implements cli.PlanDecoder for group.ungroup.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl GroupCreateSpec {
    /// check reports the first rule group.create breaks (groupCreateRules).
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

impl GroupUngroupSpec {
    /// check reports the first rule group.ungroup breaks.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// groupCreateRules are group.create's document-independent checks, in
/// the order its check returns them ("at[i] must be a shape address or
/// $name" is checked per entry between the first two).
pub(crate) static GROUP_CREATE_RULES: &'static [&'static str] = &[
    "at must list two or more shapes",
    "at must not name a shape twice",
    "as must match [A-Za-z_][A-Za-z0-9_]*",
];

/// groupCreateRefuses are group.create's document-dependent refusals.
pub(crate) static GROUP_CREATE_REFUSES: &'static [&'static str] = &[
    "shapes of different containers: group shapes of one container (the page or one group)",
    "masters and stencils: a master shape or a shape in a stencil cannot be edited",
    "containers/lists/callouts and their members (User.msvStructureType, Relationships)",
    "a sub-shape a master instance inherits",
    "scaled-page geometry: a page with a drawing scale",
    "a shape whose transform is not derived (its box cannot be found)",
    "a page with no free shape ID: the highest ID it holds or names (a Connect row, a Sheet.N! formula reference) is 4294967295, and new IDs are above every ID the page holds or names",
];

/// groupUngroupRules are group.ungroup's document-independent checks.
pub(crate) static GROUP_UNGROUP_RULES: &'static [&'static str] = &["at must be a shape address or $name"];

/// groupUngroupRefuses are group.ungroup's document-dependent refusals.
pub(crate) static GROUP_UNGROUP_REFUSES: &'static [&'static str] = &[
    "a shape that is not a group, or a master instance (its sub-shapes come from the master)",
    "a group that holds text or shape data, which ungrouping would delete",
    "a group a Connect row names (glued to or from): the glue would point at nothing",
    "masters and stencils, containers/lists/callouts, a scaled page, as group.create",
];

// PORT: Go func init here.

/// noFreeShapeID is the refusal of every op that makes a shape when
/// the page has no ID left for it (edit.ShapeIDsExhausted).
pub(crate) const NO_FREE_SHAPE_ID: &str = "a page with no free shape ID: the highest ID it holds or names (a Connect row, a Sheet.N! formula reference) is 4294967295, and new IDs are above every ID the page holds or names";
