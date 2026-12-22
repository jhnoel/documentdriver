use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Plan is a decoded xlsx plan: ops, and the shared base (contract is
/// checked by the envelope and not kept). xlsx plans have no format
/// settings (docs/xlsx-contract-draft.md, §3).
#[derive(Default)]
pub struct Plan {
    /// Base is the plan's base hash ("" when it has none).
    pub base: String,
    pub ops: Vec<Op>,
}

/// Op is one decoded operation.
pub struct Op {
    pub name: String,
    pub spec: Box<dyn Spec>,
}

impl Op {
    /// Def returns the operation's table entry.
    pub fn def(&self) -> OpDef {
        todo!()
    }
}

/// ParsePlan decodes and checks a plan's text: the envelope (cli.ParsePlan:
/// JSON, duplicate keys, ops, base, contract), every op's fields (the
/// shared decoder: unknown and missing fields, types, null, and the
/// address and value forms) and then every op's rules. All the
/// document-independent faults come back together, in plan order, as
/// cli.Errors; nil errors means the plan is valid.
pub fn parse_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    todo!()
}

/// NewPlan builds a plan from Go values, for tests and create: each spec
/// is a pointer to an op struct of the table. The rules are not checked
/// (a test of a rule decodes JSON); a spec that is not in the table
/// panics, as a test's own mistake.
pub fn new_plan(specs: &[Box<dyn Spec>]) -> Plan {
    todo!()
}
