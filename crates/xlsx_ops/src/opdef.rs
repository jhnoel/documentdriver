use crate::*;
use std::any::Any;
use std::rc::Rc;

/// Spec is one decoded operation: a pointer to the operation's struct,
/// whose fields are its plan fields (the json tag is the contract's
/// field name).
pub trait Spec: cli::PlanStruct {
    /// Run applies the operation to env's working copy. It returns nil, a
    /// *Rejection, or another error (a bug: internal).
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error>;

    /// respell puts another spelling of a decoded value in its standard
    /// form, before the rules are checked.
    fn respell(&mut self) {}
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
    pub refuses: Vec<Refusal>,
}

/// Breaks reports whether an operation breaks a rule.
pub type Breaks = Rc<dyn Fn(&dyn Spec) -> bool>;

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
    pub bad: Breaks,
    /// Example is an operation (JSON, in the contract's grammar) that
    /// breaks this rule and no earlier one (TestRuleExamples).
    pub example: String,
    /// Why says what is wrong with the values that break the rule, and what
    /// to write; None when Msg says it.
    pub why: Option<Why>,
}

/// Why gives the message and the hint for an operation that breaks a rule.
pub(crate) type Why = Rc<dyn Fn(&dyn Spec) -> Option<(String, String)>>;

impl Rule {
    /// because has a refusal say why the operation breaks the rule instead
    /// of the rule: its message and hint.
    pub(crate) fn because<T: Spec>(
        self,
        why: impl Fn(&T) -> Option<(String, String)> + 'static,
    ) -> Rule {
        let why = move |s: &dyn Spec| (s as &dyn Any).downcast_ref::<T>().and_then(&why);
        Rule {
            why: Some(Rc::new(why)),
            ..self
        }
    }
}

/// rule builds a Rule over one op struct type.
pub(crate) fn rule<T: Spec>(
    msg: &str,
    path: &str,
    bad: impl Fn(&T) -> bool + 'static,
    example: &str,
) -> Rule {
    let bad = move |s: &dyn Spec| (s as &dyn Any).downcast_ref::<T>().is_some_and(&bad);
    Rule {
        msg: msg.into(),
        path: path.into(),
        bad: Rc::new(bad),
        example: example.into(),
        why: None,
    }
}

/// new_op is the table entry of the operation `name` whose Spec is T,
/// without rules, Adjusts and Refuses.
pub(crate) fn new_op<T: Spec + Default>(name: &str, summary: &str) -> OpDef {
    OpDef {
        name: name.into(),
        summary: summary.into(),
        new: Some(Rc::new(|| Box::new(T::default()))),
        ..OpDef::default()
    }
}

/// texts are the lines of a help list (Adjusts, Refuses) as OpDef holds
/// them.
pub(crate) fn texts(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|s| s.to_string()).collect()
}

thread_local! {
    static OP_INDEX: Rc<cli::OpIndex<'static, OpDef>> = Rc::new(cli::OpIndex::new(ops(), |d| d.name.clone(), |d| d.zero().plan_type_id()));
}

/// opIndex is the operation table indexed by name and by Spec type,
/// built once on first use.
pub(crate) fn op_index() -> Rc<cli::OpIndex<'static, OpDef>> {
    OP_INDEX.with(Rc::clone)
}

/// Lookup returns the operation named name.
pub fn lookup(name: &str) -> Option<&'static OpDef> {
    op_index().lookup(name)
}

/// The names of the operations, in the table's order.
pub fn op_names() -> Vec<&'static str> {
    ops().iter().map(|d| d.name.as_str()).collect()
}

/// OpOf returns the table entry of a Spec value, by its type.
pub fn op_of(s: &dyn Spec) -> Option<&'static OpDef> {
    op_index().of(s)
}

impl OpDef {
    /// zero is a zero Spec to decode into (New). An entry made by Op::def
    /// for a name outside the table has none.
    pub fn zero(&self) -> Box<dyn Spec> {
        let new = self
            .new
            .as_ref()
            .expect("an operation of the table has a Spec");
        new()
    }

    /// check runs d's rules over s: the first broken rule, whose message
    /// and path refuse the operation.
    pub(crate) fn check(&self, s: &dyn Spec) -> Option<&Rule> {
        self.rules.iter().find(|r| (r.bad)(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_entries_are_distinct() {
        let mut seen = HashSet::new();
        for d in ops() {
            assert!(d.name.contains('.') && !d.summary.is_empty(), "{}", d.name);
            assert!(
                seen.insert(d.zero().plan_type_id()),
                "{} shares a Spec type",
                d.name
            );
            assert_eq!(op_of(&*d.zero()).unwrap().name, d.name);
        }
        assert_eq!(ops().len(), 36);
    }

    /// The names, required fields and [optional fields] of `help ops`.
    #[test]
    fn fields_are_the_recorded_ones() {
        let got = ops().iter().map(|d| {
            let fields = d.zero().plan_fields();
            let names = |required| {
                fields
                    .iter()
                    .filter(|f| f.required == required)
                    .map(|f| f.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut parts = vec![names(true), names(false)];
            if !parts[1].is_empty() {
                parts[1] = format!("[{}]", parts[1]);
            }
            parts.retain(|p| !p.is_empty());
            format!("{:<31}  {}", d.name, parts.join(" "))
        });
        let want: Vec<&str> = include_str!("../testdata/help_ops.txt")
            .lines()
            .take(36)
            .collect();
        assert_eq!(got.collect::<Vec<_>>(), want);
    }

    /// Each rule's example breaks that rule: it is refused with
    /// invalid_operation at the rule's path, and says the rule or why it is
    /// broken.
    #[test]
    fn rule_examples_break_their_rule() {
        for (d, r) in ops()
            .iter()
            .flat_map(|d| d.rules.iter().map(move |r| (d, r)))
        {
            let (_, errs) = parse_plan(format!(r#"{{"ops":[{}]}}"#, r.example).as_bytes());
            let first = errs
                .first()
                .unwrap_or_else(|| panic!("{}: {} is accepted", d.name, r.example));
            let got = (first.code.as_str(), first.path.clone());
            let want = (cli::CODE_INVALID_OPERATION, cli::join("ops[0]", &r.path));
            assert_eq!(got, want, "{}", r.example);
            // A rule with a why refuses with that, not with the rule.
            assert_eq!(first.message == r.msg, r.why.is_none(), "{}", r.example);
        }
    }
}
