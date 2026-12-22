use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNotImplemented is what an operation's Run returns until it is
    /// ported.
    pub fn err_not_implemented = "docx: operation not implemented"
}

/// Spec is one decoded operation: a pointer to an op struct, whose fields
/// are the operation's plan fields (the json tag is the contract's field
/// name) in the order the reference lists them.
pub trait Spec: cli::PlanStruct {
    /// Run applies the operation.
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error>;
}

/// OpDef is one operation of the agent contract (docs/contract.md,
/// section 3): its noun.verb name, its fields (the struct New returns),
/// its validation rules, how a tracked edit records it and how its direct
/// mode is made.
#[derive(Clone, Default)]
pub struct OpDef {
    /// Name is the contract name ("text.replace").
    pub name: String,
    /// New returns a zero Spec to decode into.
    pub new: Option<Rc<dyn Fn() -> Box<dyn Spec>>>,
    /// Rules are checked in order after decoding; the first that is Bad
    /// rejects the operation with invalid_operation.
    pub rules: Vec<Rule>,
    /// Normalize rewrites a valid Spec into its canonical form (nil: none).
    pub normalize: Option<Rc<dyn Fn(&mut dyn Spec)>>,
    /// Track is the operation's change-mode class.
    pub track: Track,
    /// Direct is how the operation's direct mode relates to its track
    /// mode.
    pub direct: Direct,
    /// TrackGuards and DirectGuards are the refusals made in one change
    /// mode only, as their messages' gist (refused_in_mode when the mode
    /// refuses the operation outright); the change-mode law expects
    /// refusal parity per mode, not across modes.
    pub track_guards: Vec<String>,
    pub direct_guards: Vec<String>,
    /// Refuses are the refusals the operation makes on the document in
    /// both change modes that no rule names, as help lists them.
    pub refuses: Vec<Refusal>,
}

/// Refusal is one refusal an operation makes on the document: its error
/// code, the field its path names, Gist, the words its message names
/// what it refuses with, and Note, what that is and what to do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Refusal {
    pub code: String,
    pub path: String,
    pub gist: String,
    pub note: String,
}

impl Refusal {
    /// Help is the refusal as one line of the operation's help.
    pub fn help(&self) -> String {
        todo!()
    }
}

pub(crate) static TEXT_GUARD: &'static [&'static str] = &["a selection overlapping a tracked change or a comment range"];

/// refusedInTrack is the guard of operations track mode refuses: Word
/// records no revision for them.
pub(crate) static REFUSED_IN_TRACK: &'static [&'static str] = &["refused_in_mode: Word records no revision for it"];

/// Direct is how an operation's direct mode is made, as table data for the
/// Reviser and the change-mode law.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Direct {
    #[default]
    AcceptAuthored = 0,
    OwnPath = 1,
    Same = 2,
    OnlyDirect = 3,
}

impl Direct {
    /// String returns the class name.
    pub fn string(self) -> String {
        todo!()
    }
}

/// Rule is one validation check of an operation's values, made without
/// the document.
#[derive(Clone)]
pub struct Rule {
    /// Msg is the message. A rule with Explain has several or formatted
    /// messages; Msg then documents them.
    pub msg: String,
    /// Path is the offending field, relative to the operation ("" for the
    /// operation itself, "format.padding.top" for a nested field).
    pub path: String,
    /// Bad reports whether the operation breaks the rule.
    pub bad: Rc<dyn Fn(&dyn Spec) -> bool>,
    /// Explain, when set, returns the message and path for a Spec that is
    /// Bad, for rules whose message or path depends on the values.
    pub explain: Option<Rc<dyn Fn(&dyn Spec) -> (String, String)>>,
    /// Example is an operation (JSON, in the contract's grammar) that
    /// breaks this rule and no earlier one; "" for a rule decoding makes
    /// unreachable.
    pub example: String,
    /// Stored marks a range the operation's target may already lie outside:
    /// read shows such a value as it is stored and sent back it is kept, so
    /// only the target tells it from a new one. ParsePlan does not check
    /// the rule; Run refuses a value that breaks it and is not the stored
    /// one, with the rule's message at its path (beyondStored).
    pub stored: bool,
    /// Missing marks a field the operation needs and the plan leaves out
    /// (one of several, so decoding cannot require it): the plan's shape,
    /// invalid_plan, where any other broken rule is invalid_operation.
    pub missing: bool,
}

impl Rule {
    /// code is the contract's code for an operation that breaks the rule.
    pub(crate) fn code(&self) -> String {
        todo!()
    }
}

/// missing marks r a rule about a field left out (Rule.Missing).
pub(crate) fn missing(mut r: Rule) -> Rule {
    r.missing = true;
    r
}

/// Track is how an operation behaves in track mode, which the change-mode
/// law (internal/laws) checks.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Track {
    #[default]
    Exact = 0,
    KeepsAdditions = 1,
    EmptiesStory = 2,
    ComplexField = 3,
    DirectOnly = 4,
    Untracked = 5,
}

impl Track {
    /// String returns the class name.
    pub fn string(self) -> String {
        todo!()
    }
}

/// opIndex is the operation table indexed by name and by Spec type,
/// built once on first use.
// PORT: the Go variable opIndex (opdef.go:192); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_index() -> Rc<dyn Fn() -> cli::OpIndex<'static, OpDef>> {
    todo!()
}

/// Lookup returns the operation named name.
pub fn lookup(name: &str) -> Option<OpDef> {
    todo!()
}

/// OpOf returns the table entry of a Spec value, by its type: each
/// operation has its own Spec type.
pub fn op_of(s: &dyn Spec) -> Option<OpDef> {
    todo!()
}

/// spec_as is s as the operation struct T its table entry belongs to.
pub(crate) fn spec_as<T: 'static>(s: &dyn Spec) -> &T {
    (s as &dyn std::any::Any).downcast_ref::<T>().expect("a rule is checked on its own operation's Spec")
}

/// rule builds a Rule over one op struct type.
pub(crate) fn rule<T: Clone + 'static>(msg: &str, path: &str, bad: impl Fn(&T) -> bool + 'static, example: &str) -> Rule {
    Rule {
        msg: msg.into(),
        path: path.into(),
        bad: Rc::new(move |s| bad(spec_as::<T>(s))),
        explain: None,
        example: example.into(),
        stored: false,
        missing: false,
    }
}

/// ruleX builds a Rule whose message or path depends on the values:
/// explain returns them and whether the rule is broken.
pub(crate) fn rule_x<T: Clone + 'static>(doc: &str, explain: impl Fn(&T) -> (String, String, bool) + 'static, example: &str) -> Rule {
    let explain = Rc::new(explain);
    let broken = explain.clone();
    Rule {
        msg: doc.into(),
        path: String::new(),
        bad: Rc::new(move |s| broken(spec_as::<T>(s)).2),
        explain: Some(Rc::new(move |s| {
            let (msg, path, _) = explain(spec_as::<T>(s));
            (msg, path)
        })),
        example: example.into(),
        stored: false,
        missing: false,
    }
}

/// stored marks r as a rule Run checks against the target (Rule.Stored).
pub(crate) fn stored(mut r: Rule) -> Rule {
    r.stored = true;
    r
}

/// beyondStored refuses v, the twips the plan gives field, when it lies
/// outside lo to hi and is not cur, the value the target holds (nil: none).
pub(crate) fn beyond_stored(v: i64, lo: i64, hi: i64, cur: Option<&i64>, field: &str, msg: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl OpDef {
    /// check runs def's rules over s and returns the first broken rule's code,
    /// message and path. A Stored rule needs the target: Run checks it.
    pub(crate) fn check(&self, s: &dyn Spec) -> (String, String, String, bool) {
        todo!()
    }
}
