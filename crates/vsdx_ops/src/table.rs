use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// OpDef is one entry of the op table: the contract name, a constructor
/// of its spec and its summary for help. Whether the op is implemented is
/// not stored here: it is whether its spec type has a Run method
/// (Implemented), which the op's own run_<name>.go adds, so an op chunk
/// never edits this file.
#[derive(Clone, Default)]
pub struct OpDef {
    pub name: String,
    pub summary: String,
    pub new: Option<Rc<dyn Fn() -> Rc<dyn Spec>>>,
}

/// Runner is what an implemented op's spec does: run against the edit
/// workspace, given the plan's aliases so far, its units and the id
/// source, and report the address it created (for as), the changed and
/// deleted addresses, and a stale-values detail ("" when it left no value
/// stale). apply calls it inside the transaction.
pub trait Runner: cli::PlanStruct {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error>;
}

impl OpDef {
    /// Implemented reports whether the op has a Run (its spec is a Runner).
    /// apply refuses an op that is not with operation_failed, and help lists
    /// only the implemented ones.
    pub fn implemented(&self) -> bool {
        todo!()
    }
}

/// Ops is the op table: every op of the contract draft (section 3), so
/// that an op not implemented yet is operation_failed, never an unknown
/// op (docs/contract.md, section 2). The specs of the later ops live in
/// spec_<name>.go (designer-owned). An op is
/// implemented when its run_<name>.go gives its spec a Run method; this
/// table does not change when one lands.
// PORT: the Go variable Ops (table.go:45); use a LazyLock or thread_local if building it per call costs.
pub fn ops() -> Vec<OpDef> {
    todo!()
}

/// index is the op table's index, built once.
// PORT: the Go variable index (table.go:68); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn index() -> Rc<dyn Fn() -> cli::OpIndex<'static, OpDef>> {
    todo!()
}

/// Lookup returns the op named name.
pub fn lookup(name: &str) -> Option<OpDef> {
    todo!()
}
