use crate::*;
use std::rc::Rc;

/// NormalizeFn rewrites a valid Spec into its canonical form.
pub type NormalizeFn = Rc<dyn Fn(&mut dyn Spec)>;

/// BadFn reports whether an operation breaks a rule.
pub type BadFn = Rc<dyn Fn(&dyn Spec) -> bool>;

/// ExplainFn gives the message and path of a broken rule.
pub type ExplainFn = Rc<dyn Fn(&dyn Spec) -> (String, String)>;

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
    pub normalize: Option<NormalizeFn>,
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
        format!(
            "refused ({} at {}) when the target contains {}: {}",
            self.code, self.path, self.gist, self.note
        )
    }
}

pub(crate) static TEXT_GUARD: &[&str] =
    &["a selection overlapping a tracked change or a comment range"];

/// refusedInTrack is the guard of operations track mode refuses: Word
/// records no revision for them.
pub(crate) static REFUSED_IN_TRACK: &[&str] = &["refused_in_mode: Word records no revision for it"];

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
        match self {
            Direct::AcceptAuthored => "AcceptAuthored".into(),
            Direct::OwnPath => "OwnPath".into(),
            Direct::Same => "Same".into(),
            Direct::OnlyDirect => "OnlyDirect".into(),
        }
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
    pub bad: BadFn,
    /// Explain, when set, returns the message and path for a Spec that is
    /// Bad, for rules whose message or path depends on the values.
    pub explain: Option<ExplainFn>,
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
        if self.missing {
            cli::CODE_INVALID_PLAN.into()
        } else {
            cli::CODE_INVALID_OPERATION.into()
        }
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
        match self {
            Track::Exact => "Exact".into(),
            Track::KeepsAdditions => "KeepsAdditions".into(),
            Track::EmptiesStory => "EmptiesStory".into(),
            Track::ComplexField => "ComplexField".into(),
            Track::DirectOnly => "DirectOnly".into(),
            Track::Untracked => "Untracked".into(),
        }
    }
}

/// opIndex is the operation table indexed by name and by Spec type,
/// built once on first use.
pub(crate) fn op_index() -> &'static cli::OpIndex<'static, OpDef> {
    thread_local!(static INDEX: &'static cli::OpIndex<'static, OpDef> = Box::leak(Box::new(cli::OpIndex::new(ops(), |d| d.name.clone(), |d| d.new_spec().plan_type_id()))));
    INDEX.with(|x| *x)
}

/// Lookup returns the operation named name.
pub fn lookup(name: &str) -> Option<&'static OpDef> {
    op_index().lookup(name)
}

/// The names of the operations, in the table's order.
pub fn op_names() -> Vec<&'static str> {
    ops().iter().map(|d| d.name.as_str()).collect()
}

/// OpOf returns the table entry of a Spec value, by its type: each
/// operation has its own Spec type.
pub fn op_of(s: &dyn Spec) -> Option<&'static OpDef> {
    op_index().of(s)
}

/// rule builds a Rule over one op struct type.
pub(crate) fn rule<T: 'static>(
    msg: impl Into<String>,
    path: &str,
    bad: impl Fn(&T) -> bool + 'static,
    example: &str,
) -> Rule {
    Rule {
        msg: msg.into(),
        path: path.into(),
        bad: Rc::new(move |s| spec_as::<T>(s).is_some_and(&bad)),
        explain: None,
        example: example.into(),
        stored: false,
        missing: false,
    }
}

/// spec_as is s as its operation's struct (Go's `any(s).(*T)`).
pub(crate) fn spec_as<T: 'static>(s: &dyn Spec) -> Option<&T> {
    (s as &dyn std::any::Any).downcast_ref()
}

/// spec_as_mut is s as its operation's struct, to change
/// (OpDef.normalize).
pub(crate) fn spec_as_mut<T: 'static>(s: &mut dyn Spec) -> Option<&mut T> {
    (s as &mut dyn std::any::Any).downcast_mut()
}

/// ruleX builds a Rule whose message or path depends on the values:
/// explain returns the message and path of a broken rule, else None.
pub(crate) fn rule_x<T: 'static>(
    doc: impl Into<String>,
    explain: impl Fn(&T) -> Option<(String, String)> + 'static,
    example: &str,
) -> Rule {
    let explain = Rc::new(explain);
    let bad = explain.clone();
    Rule {
        msg: doc.into(),
        path: String::new(),
        bad: Rc::new(move |s| spec_as::<T>(s).is_some_and(|t| bad(t).is_some())),
        explain: Some(Rc::new(move |s| {
            spec_as::<T>(s).and_then(|t| explain(t)).unwrap_or_default()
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
pub(crate) fn beyond_stored(
    v: i64,
    lo: i64,
    hi: i64,
    cur: Option<i64>,
    field: &str,
    msg: &str,
) -> std::result::Result<(), gostd::Error> {
    if (lo..=hi).contains(&v) || cur == Some(v) {
        return Ok(());
    }
    Err(reject("invalid_operation", field, msg))
}

impl OpDef {
    /// check runs def's rules over s and returns the first broken rule's code,
    /// message and path, or None. A Stored rule needs the target: Run checks it.
    pub(crate) fn check(&self, s: &dyn Spec) -> Option<(String, String, String)> {
        let r = self.rules.iter().find(|r| !r.stored && (r.bad)(s))?;
        let (msg, path) = match &r.explain {
            Some(explain) => explain(s),
            None => (r.msg.clone(), r.path.clone()),
        };
        Some((r.code(), msg, path))
    }

    /// new_spec returns a zero Spec to decode into (New).
    pub fn new_spec(&self) -> Box<dyn Spec> {
        (self.new.as_ref().expect("every table entry has new"))()
    }
}
