use crate::*;
use std::rc::Rc;
use std::sync::LazyLock;

/// OpDef is one entry of the op table: the contract name, a constructor
/// of its spec and its summary for help. Whether the op is implemented is
/// not stored here: it is whether its spec type has a Run method
/// (Implemented), which the op's own run_<name>.go adds, so an op chunk
/// never edits this file.
#[derive(Clone, Copy)]
pub struct OpDef {
    pub name: &'static str,
    pub summary: &'static str,
    pub new: fn() -> Box<dyn Spec>,
}

/// Runner is what an implemented op's spec does: run against the edit
/// workspace, given the plan's aliases so far, its units and the id
/// source, and report the address it created (for as), the changed and
/// deleted addresses, and a stale-values detail ("" when it left no value
/// stale). apply calls it inside the transaction.
pub trait Runner: cli::PlanStruct {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error>;
}

impl OpDef {
    /// Implemented reports whether the op has a Run (its spec is a Runner).
    /// apply refuses an op that is not with operation_failed, and help lists
    /// only the implemented ones.
    pub fn implemented(&self) -> bool {
        (self.new)().runner().is_some()
    }
}

/// Ops is the op table: every op of the contract draft (section 3), so
/// that an op not implemented yet is operation_failed, never an unknown
/// op (docs/contract.md, section 2). The specs of the later ops live in
/// spec_<name>.go (designer-owned). An op is
/// implemented when its run_<name>.go gives its spec a Run method; this
/// table does not change when one lands.
pub static OPS: [OpDef; 19] = [
    OpDef {
        name: "object.add",
        summary: "add a shape (from a master, or a rect, ellipse, polyline or curve), a straight connector or a picture",
        new: || Box::<ObjectAddSpec>::default(),
    },
    OpDef {
        name: "object.set",
        summary: "set an object's box, rotation, flips, name, fill, line, ends or glue",
        new: || Box::<ObjectSetSpec>::default(),
    },
    OpDef {
        name: "text.set",
        summary: "replace a shape's text with HTML",
        new: || Box::<TextSetSpec>::default(),
    },
    OpDef {
        name: "prop.add",
        summary: "add a shape data row",
        new: || Box::<PropAddSpec>::default(),
    },
    OpDef {
        name: "prop.set",
        summary: "set a shape data row's value",
        new: || Box::<PropSetSpec>::default(),
    },
    OpDef {
        name: "page.add",
        summary: "add a page",
        new: || Box::<PageAddSpec>::default(),
    },
    OpDef {
        name: "page.rename",
        summary: "rename a page",
        new: || Box::<PageRenameSpec>::default(),
    },
    OpDef {
        name: "page.set",
        summary: "set a page's size, orientation, background or layers",
        new: || Box::<PageSetSpec>::default(),
    },
    OpDef {
        name: "object.move",
        summary: "translate an object by dx, dy",
        new: || Box::<ObjectMoveSpec>::default(),
    },
    OpDef {
        name: "object.delete",
        summary: "delete an object and the Connect rows that name it",
        new: || Box::<ObjectDeleteSpec>::default(),
    },
    OpDef {
        name: "object.duplicate",
        summary: "copy an object (a group with its children) in front of it on the same page, with new IDs, offset by dx, dy",
        new: || Box::<ObjectDuplicateSpec>::default(),
    },
    OpDef {
        name: "object.reorder",
        summary: "move an object in paint order within its parent",
        new: || Box::<ObjectReorderSpec>::default(),
    },
    OpDef {
        name: "object.group",
        summary: "group shapes of one container into a new group",
        new: || Box::<ObjectGroupSpec>::default(),
    },
    OpDef {
        name: "object.ungroup",
        summary: "move a group's children into its container and remove the group",
        new: || Box::<ObjectUngroupSpec>::default(),
    },
    OpDef {
        name: "text.replace",
        summary: "replace exact text in a shape or in every shape of a page",
        new: || Box::<TextReplaceSpec>::default(),
    },
    OpDef {
        name: "prop.delete",
        summary: "delete a shape data row (hide a master's with Del)",
        new: || Box::<PropDeleteSpec>::default(),
    },
    OpDef {
        name: "page.delete",
        summary: "delete a page",
        new: || Box::<PageDeleteSpec>::default(),
    },
    OpDef {
        name: "page.reorder",
        summary: "move a page before or after another",
        new: || Box::<PageReorderSpec>::default(),
    },
    OpDef {
        name: "document.set_properties",
        summary: "set the drawing's core properties (title, subject, creator, keywords, description, category, content_status), as read's properties show them; \"\" writes an empty value",
        new: || Box::<DocumentSetPropertiesSpec>::default(),
    },
];

/// index is the op table's index, built once.
static INDEX: LazyLock<cli::OpIndex<'static, OpDef>> =
    LazyLock::new(|| cli::OpIndex::new(&OPS, |d| d.name.to_string(), |d| (d.new)().plan_type_id()));

/// Lookup returns the op named name.
pub fn lookup(name: &str) -> Option<&'static OpDef> {
    INDEX.lookup(name)
}

/// The names of the operations, in the table's order.
pub fn op_names() -> Vec<&'static str> {
    OPS.iter().map(|d| d.name).collect()
}

/// Implements Spec for an op's spec type, a Runner; `check` marks one whose
/// rules are its own (a Checker).
macro_rules! spec {
    ($($name:ident $($check:ident)?;)*) => {$(
        impl Spec for $name {
            fn decode(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
                d.value(v, path, self);
            }
            fn runner(&self) -> Option<&dyn Runner> {
                Some(self)
            }
            $(fn $check(&self) -> Option<&dyn Checker> {
                Some(self)
            })?
        }
    )*};
}

spec! {
    ObjectAddSpec;
    ObjectSetSpec;
    TextSetSpec;
    PropAddSpec;
    PropSetSpec;
    PageAddSpec;
    PageRenameSpec;
    PageSetSpec;
    ObjectMoveSpec checker;
    ObjectDeleteSpec checker;
    ObjectDuplicateSpec checker;
    ObjectReorderSpec checker;
    TextReplaceSpec checker;
    PropDeleteSpec checker;
    PageDeleteSpec checker;
    PageReorderSpec checker;
    ObjectGroupSpec checker;
    ObjectUngroupSpec checker;
    DocumentSetPropertiesSpec;
}
