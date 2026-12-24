use crate::*;
use gostd::fmt::q;
use std::collections::BTreeMap;
use std::io::Read;
use std::rc::Rc;

/// A plan's shared part: the fields every format has. The format decodes
/// its own top-level fields and the operations from the values kept here.
#[derive(Clone, Default)]
pub struct Envelope {
    /// The plan's base hash, "" when it has none.
    pub base: String,
    /// The operation objects, each with a string "op" member.
    pub ops: Vec<Rc<Value>>,
    /// The operations' names, by index.
    pub names: Vec<String>,
    /// The format's top-level fields that the plan wrote.
    pub settings: BTreeMap<String, Rc<Value>>,
    /// The plan object.
    pub root: Rc<Value>,
}

/// The fields every plan has, for the reference.
pub fn plan_fields() -> Vec<FieldDoc> {
    vec![
        field_doc(
            "ops",
            "!list of object",
            "The operations, in order: at least one.",
        ),
        field_doc(
            "base",
            "string",
            "The base read printed: the plan is refused when the document has changed since.",
        ),
    ]
}

/// The units setting of a plan: pt, the default, or other.
pub fn units_setting(other: &str) -> Vec<FieldDoc> {
    vec![FieldDoc {
        default: "pt".into(),
        enum_: vec!["pt".into(), other.into()],
        ..field_doc(
            "units",
            "string",
            "The unit of lengths in the plan and in its result.",
        )
    }]
}

/// Reads the plan text from a file, or from stdin when name is "-".
pub fn read_plan(name: &str, stdin: &mut dyn Read) -> gostd::Result<Vec<u8>> {
    if name == "-" {
        let mut b = Vec::new();
        return match stdin.read_to_end(&mut b) {
            Ok(_) => Ok(b),
            Err(e) => Err(err!(
                CODE_IO,
                "",
                "read the plan from stdin: {}",
                gostd::errors::io_text(&e)
            )
            .into()),
        };
    }
    std::fs::File::open(gostd::os::path(name))
        .map_err(|e| gostd::errors::path_error("open", name, e))
        .and_then(|mut f| {
            let mut b = Vec::new();
            f.read_to_end(&mut b)
                .map_err(|e| gostd::errors::path_error("read", name, e))?;
            Ok(b)
        })
        .map_err(|e| err!(CODE_IO, "", "read the plan: {e}").into())
}

/// Parses a plan's text and checks its envelope: one object, only the
/// shared fields (ops, base) and the format's settings at the top level, a
/// non-empty ops list of objects that each name an op. A list alone is
/// the plan with those ops. A contract, which
/// plans had once, says nothing and is passed over. Aliases are replaced by
/// the standard names of the grammar. It returns
/// the envelope and the decoder the format goes on decoding with; envelope
/// faults are already in the decoder. The envelope is None when the text is
/// not a JSON object.
pub fn parse_plan(text: &[u8], grammar: &Grammar<'_>) -> (Option<Envelope>, Decoder) {
    let mut d = Decoder::new(text);
    d.no_ops = grammar.no_ops;
    let root = match parse_json(text) {
        Ok(v) => v,
        Err(e) => {
            d.errs.push(e);
            return (None, d);
        }
    };
    let root = match root.kind {
        Kind::Array => listed(root),
        _ => root,
    };
    if root.kind != Kind::Object {
        d.fail(
            CODE_INVALID_PLAN,
            "",
            &*root,
            format!("a plan is a JSON object, found {}", root.kind),
        );
        return (None, d);
    }
    let mut env = Envelope {
        root: root.clone(),
        ..Envelope::default()
    };
    let mut ops: Option<&Rc<Value>> = None;
    let mut standards = Standards::new(*grammar);
    let mut given: BTreeMap<&str, &str> = BTreeMap::new();
    for m in &root.members {
        let v = &m.value;
        let key = standards.setting(&m.key).unwrap_or(&m.key);
        if let Some(first) = given.insert(key, &m.key) {
            let both = [first, &m.key].map(q);
            let message = format!("{} and {} are the same field: give one", both[0], both[1]);
            d.fail(CODE_INVALID_PLAN, key, &**v, message);
            continue;
        }
        match key {
            "ops" => ops = Some(v),
            "base" => {
                if d.want(v, "base", Kind::String) {
                    if valid_base(&v.str) {
                        env.base = v.str.clone();
                    } else {
                        d.fail(
                            CODE_INVALID_PLAN,
                            "base",
                            &**v,
                            "base is sha256: and 64 hex digits, as read shows it",
                        );
                    }
                }
            }
            "contract" => {}
            key if grammar.settings.iter().any(|s| s.0 == key) => {
                let v = standards.setting_value(key, v);
                env.settings.insert(key.to_string(), v);
            }
            key => {
                let settings = grammar.settings.iter().map(|s| s.0);
                let known: Vec<&str> = ["ops", "base"].into_iter().chain(settings).collect();
                d.unknown_field(m, key, &known)
            }
        }
    }
    match ops {
        None => d.fail(CODE_INVALID_PLAN, "ops", &*root, "missing field \"ops\""),
        Some(v) if v.kind != Kind::Array => {
            d.fail(
                CODE_INVALID_PLAN,
                "ops",
                &**v,
                format!("expected a list, found {}", v.kind),
            );
        }
        Some(v) if v.items.is_empty() => d.fail(
            CODE_INVALID_PLAN,
            "ops",
            &**v,
            "a plan needs at least one operation",
        ),
        _ => {}
    }
    let units = env.settings.get("units");
    standards.unit = unit_emu(units.map_or("", |v| &v.str));
    for (i, op) in ops.iter().flat_map(|v| &v.items).enumerate() {
        let path = index("ops", i as i64);
        let mut name = String::new();
        if op.kind != Kind::Object {
            d.fail(
                CODE_INVALID_PLAN,
                &path,
                &**op,
                format!("an operation is an object, found {}", op.kind),
            );
        } else {
            match op.get("op") {
                None => d.fail(
                    CODE_INVALID_PLAN,
                    &join(&path, "op"),
                    &**op,
                    "missing field \"op\"",
                ),
                Some(t) if t.kind != Kind::String => {
                    d.fail(
                        CODE_INVALID_PLAN,
                        &join(&path, "op"),
                        &**t,
                        format!("expected a string, found {}", t.kind),
                    );
                }
                Some(t) => name = standard_op(grammar.aliases, &t.str),
            }
        }
        d.ops.push(name.clone());
        env.ops.push(standards.op(&mut d, op, &path, &name));
        env.names.push(name);
    }
    (Some(env), d)
}

/// The plan whose ops are the list v.
fn listed(v: Rc<Value>) -> Rc<Value> {
    let (off, end) = (v.off, v.end);
    let ops = Member {
        key: "ops".into(),
        key_off: off,
        value: v,
    };
    Rc::new(Value {
        kind: Kind::Object,
        members: vec![ops],
        off,
        end,
        ..Value::default()
    })
}

/// Reports whether s is a sha256: hash with 64 lowercase hex digits.
fn valid_base(s: &str) -> bool {
    s.strip_prefix("sha256:")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')))
}

impl Decoder {
    /// Records the error for an operation name the format does not have;
    /// names are those it has.
    pub fn unknown_op(&mut self, i: i64, op: &Value, tool: &str, names: &[&str]) {
        let v = op.get("op");
        let name = v.map_or("", |v| v.str.as_str());
        let e = err!(
            CODE_INVALID_PLAN,
            join(&index("ops", i), "op"),
            "unknown operation {}",
            q(name)
        );
        let e = answer_no_op(&e, self.no_ops, name).unwrap_or_else(|| {
            let e = e.with_hint(list_hint(tool));
            e.with_suggestions(self.near(name, names))
        });
        self.add(e, v.map(|v| &**v));
    }
}

/// The staleness guard: None when the plan has no base or it is the hash of
/// data.
pub fn check_base(base: &str, data: &[u8]) -> Option<Error> {
    if base.is_empty() {
        None
    } else {
        check_hash(base, &hash(data))
    }
}

/// [`check_base`] for a document whose hash is known.
pub fn check_hash(base: &str, hash: &str) -> Option<Error> {
    if base.is_empty() || base == hash {
        return None;
    }
    let e = err!(
        CODE_STALE_BASE,
        "base",
        "the document is not the one the plan was written for"
    );
    Some(e.with_hint("read the document again and rewrite the plan against it"))
}
