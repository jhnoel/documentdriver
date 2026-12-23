use crate::*;
use cli::Encoded;
use gostd::strconv::quote;

/// Plan is a decoded, validated and normalised docx plan.
#[derive(Default, godrive::Plan)]
pub struct Plan {
    /// Base is the hash of the document the plan was written against.
    #[tag(json = "base")]
    pub base: SourceHash,
    /// Author is the name revisions and comments are recorded under.
    #[tag(json = "author")]
    pub author: String,
    /// ChangeMode is track or direct.
    #[tag(json = "change_mode")]
    pub change_mode: ChangeMode,
    /// Redline is how a replacement is marked in track mode; an
    /// operation's own overrides it.
    #[tag(json = "redline,omitzero", plan = "optional")]
    pub redline: Redline,
    /// Styles declares new styles before the operations.
    #[tag(json = "styles,omitzero", plan = "optional")]
    pub styles: Vec<StyleDefinition>,
    /// Ops are the operations, in order.
    #[tag(json = "ops")]
    pub ops: Vec<Op>,
}

/// Op is one operation of a plan.
#[derive(Default, godrive::Plan)]
pub struct Op {
    /// Name is the op tag; Spec is its fields.
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Spec")]
    pub spec: Option<Box<dyn Spec>>,
}

impl Op {
    /// Def returns the operation's table entry.
    pub fn def(&self) -> OpDef {
        lookup(&self.name).cloned().unwrap_or_else(|| OpDef {
            name: self.name.clone(),
            ..Default::default()
        })
    }

    /// DecodePlan implements cli.PlanDecoder: the op member names the
    /// operation, the others are its fields.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind != cli::Kind::Object {
            bad(
                d,
                v,
                path,
                format!("an operation is an object, found {}", v.kind),
            );
            return;
        }
        let at = cli::join(path, "op");
        let Some(t) = v.get("op") else {
            bad(d, v, &at, "missing field \"op\"");
            return;
        };
        let Some(name) = plan_string(d, t, &at) else {
            return;
        };
        let Some(def) = lookup(&name) else {
            bad(
                d,
                t,
                &at,
                format!(
                    "unknown operation {} ({} lists them)",
                    quote(&name),
                    cli::spell("docx", "help ops")
                ),
            );
            return;
        };
        let mut spec = def.new_spec();
        decode_spec(d, v, path, &mut *spec);
        *self = Op {
            name,
            spec: Some(spec),
        };
    }

    /// encode_plan (Go's encodeJSON) returns the operation with its op name as an object.
    pub fn encode_plan(&self) -> Encoded {
        let mut members = match self.spec.as_ref().map(|s| s.encode_struct()) {
            Some(Encoded::Object(members)) => members,
            _ => Vec::new(),
        };
        members.push(("op".into(), Encoded::String(self.name.clone())));
        Encoded::Object(members)
    }
}

/// Diagnostic is why a plan built from Go values was rejected.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct Diagnostic {
    /// Code is empty_plan, invalid_author, refused_in_mode, invalid_plan or
    /// invalid_operation.
    #[tag(json = "code")]
    pub code: String,
    /// Message says what is wrong.
    #[tag(json = "message")]
    pub message: String,
    /// Path names the offending value ("ops[2].format.width"), if any.
    #[tag(json = "path,omitempty")]
    pub path: String,
}

impl gostd::ErrorValue for Diagnostic {
    fn message(&self) -> String {
        self.message.clone()
    }
}

/// validate checks a plan built from Go values: empty plan, empty author,
/// styles, then each operation's rules; it normalises the operations it
/// accepts.
pub(crate) fn validate(p: &mut Plan) -> Option<Diagnostic> {
    let fault = |code: &str, message: &str, path: &str| {
        Some(Diagnostic {
            code: code.into(),
            message: message.into(),
            path: path.into(),
        })
    };
    if p.ops.is_empty() {
        return fault(
            "empty_plan",
            "plan must contain at least one operation",
            "ops",
        );
    }
    if p.author.is_empty() {
        return fault("invalid_author", "author must not be empty", "author");
    }
    if let Some(d) = p.style_errors().into_iter().next() {
        return Some(d);
    }
    for (i, op) in p.ops.iter_mut().enumerate() {
        let (Some(d), Some(spec)) = (lookup(&op.name), op.spec.as_deref_mut()) else {
            continue;
        };
        if let Some((code, message, path)) = d.check(spec) {
            return Some(Diagnostic {
                code,
                message,
                path: cli::join(&format!("ops[{i}]"), &path),
            });
        }
        if let Some(normalize) = &d.normalize {
            normalize(spec);
        }
    }
    None
}
