use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Spec is one decoded operation: a pointer to the operation's struct,
/// whose fields are its plan fields (the json tag is the contract's
/// field name).
pub trait Spec: cli::PlanStruct {
    /// Run applies the operation to env's working copy. It returns nil, a
    /// *Rejection, or another error (a bug: internal).
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error>;
}

/// OpDef is one operation of the table: its noun.verb name, its fields
/// (the struct New returns), its validation rules and its help.
#[derive(Clone, Default)]
pub struct OpDef {
    /// Name is the contract name ("cell.set").
    pub name: String,
    /// Summary is the first paragraph of `xlsx help <op>`.
    pub summary: String,
    /// New returns a zero Spec to decode into.
    pub new: Option<Rc<dyn Fn() -> Box<dyn Spec>>>,
    /// Rules are checked in order after decoding; the first broken one
    /// refuses the operation with invalid_operation.
    pub rules: Vec<Rule>,
    /// Adjusts lists, for a structural op, the references it adjusts
    /// (the closed "rewritten" list) and Refuses the constructs it
    /// refuses (decision 12); `help <op>` prints both.
    pub adjusts: Vec<String>,
    pub refuses: Vec<String>,
}

/// Rule is one validation of an operation's values made without the
/// document.
#[derive(Clone)]
pub struct Rule {
    /// Msg is the message (and the rule's line in help).
    pub msg: String,
    /// Path is the offending field relative to the operation ("" for the
    /// operation itself).
    pub path: String,
    /// Bad reports whether the operation breaks the rule.
    pub bad: Rc<dyn Fn(&dyn Spec) -> bool>,
    /// Example is an operation (JSON, in the contract's grammar) that
    /// breaks this rule and no earlier one (TestRuleExamples).
    pub example: String,
}

/// rule builds a Rule over one op struct type.
pub(crate) fn rule<T: Clone + 'static>(msg: &str, path: &str, bad: &mut dyn FnMut(&mut T) -> bool, example: &str) -> Rule {
    todo!()
}

/// opIndex is the operation table indexed by name and by Spec type,
/// built once on first use.
// PORT: the Go variable opIndex (opdef.go:58); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_index() -> Rc<dyn Fn() -> cli::OpIndex<'static, OpDef>> {
    todo!()
}

/// Lookup returns the operation named name.
pub fn lookup(name: &str) -> Option<OpDef> {
    todo!()
}

/// OpOf returns the table entry of a Spec value, by its type.
pub fn op_of(s: &dyn Spec) -> Option<OpDef> {
    todo!()
}

impl OpDef {
    /// check runs d's rules over s: the first broken rule's message and path.
    pub(crate) fn check(&self, s: &dyn Spec) -> (String, String, bool) {
        todo!()
    }
}
