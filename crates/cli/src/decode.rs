use crate::*;
use gostd::fmt::q;
use gostd::json;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Decodes parsed plan values into Rust values, collecting every error with
/// the path and span of the value it is about, so that a plan is refused
/// with all its document-independent faults at once.
pub struct Decoder {
    text: Rc<[u8]>,
    pub(crate) errs: Errors,
    places: Places,
    /// The names of the plan's operations.
    pub(crate) ops: Vec<String>,
    /// The format's operations that do not exist and what to use instead.
    pub(crate) no_ops: &'static [NoOp],
    /// The paths of the lengths that were refused as such.
    pub(crate) refused: std::collections::HashSet<String>,
}

impl Decoder {
    /// Returns a decoder for values parsed from text.
    pub fn new(text: &[u8]) -> Decoder {
        Decoder {
            text: text.into(),
            errs: Errors::default(),
            places: Places::default(),
            ops: Vec::new(),
            no_ops: &[],
            refused: Default::default(),
        }
    }

    /// The errors so far, in the order found.
    pub fn errs(&self) -> &Errors {
        &self.errs
    }

    /// The errors as an error, or Ok when there are none.
    pub fn err(&self) -> gostd::Result<()> {
        if self.errs.is_empty() {
            return Ok(());
        }
        Err(self.errs.clone().into())
    }

    /// The plan's text of `v`.
    pub fn text(&self, v: &Value) -> &[u8] {
        &self.text[v.off as usize..v.end as usize]
    }

    /// The span of `v` in the plan's text.
    pub fn span(&mut self, v: &Value) -> Span {
        self.places.span(&self.text, v.off, v.end)
    }

    /// Records an error about v (None: no span) at path.
    pub fn fail<'a>(
        &mut self,
        code: &str,
        path: &str,
        v: impl Into<Option<&'a Value>>,
        message: impl Into<String>,
    ) {
        let mut e = Error::new(code, path, message);
        e.span = v.into().map(|v| self.span(v));
        self.push(e);
    }

    /// Records e, giving it v's span when it has none.
    pub fn add<'a>(&mut self, mut e: Error, v: impl Into<Option<&'a Value>>) {
        if e.span.is_none() {
            e.span = v.into().map(|v| self.span(v));
        }
        self.push(e);
    }

    /// Records e, which is about the key of the member m.
    pub(crate) fn add_key(&mut self, mut e: Error, m: &Member) {
        let end = m.key_off + m.key.len() as i64 + 2;
        e.span = Some(self.places.span(&self.text, m.key_off, end));
        self.push(e);
    }

    /// Records e. What its suggestions say depends on the operation it is
    /// about, by its path.
    fn push(&mut self, mut e: Error) {
        if !e.suggestions.is_empty()
            && let Some((i, _)) = e.path.strip_prefix("ops[").and_then(|p| p.split_once(']'))
            && let Some(op) = i.parse().ok().and_then(|i: usize| self.ops.get(i))
        {
            e.op = op.clone();
        }
        self.errs.push(e);
    }

    /// Decodes object v into dst. skip names members that are not fields
    /// (an op's "op"). Unknown members and missing required fields are
    /// invalid_plan errors.
    pub fn struct_(&mut self, v: &Value, path: &str, dst: &mut dyn PlanStruct, skip: &[&str]) {
        let fields = dst.plan_fields();
        let short = short_form(v, &fields);
        let v = short.as_ref().unwrap_or(v);
        if v.kind != Kind::Object {
            self.fail(
                CODE_INVALID_PLAN,
                path,
                v,
                format!("expected an object, found {}", v.kind),
            );
            return;
        }
        let mut seen = vec![false; fields.len()];
        for m in &v.members {
            if skip.contains(&m.key.as_str()) {
                continue;
            }
            let at = join(path, &m.key);
            let Some(k) = fields.iter().position(|f| f.name == m.key) else {
                let names: Vec<&str> = fields.iter().map(|f| f.name).collect();
                self.unknown_field(m, &at, &names);
                continue;
            };
            seen[k] = true;
            dst.decode_field(&m.key, &m.value, &at, self);
            if fields[k].tag.get(CHARS_TAG) == "xml" {
                self.xml_text(&m.value, &at, &m.key);
            }
        }
        for (f, seen) in fields.iter().zip(seen) {
            if !seen && f.required {
                self.fail(
                    CODE_INVALID_PLAN,
                    &join(path, f.name),
                    v,
                    format!("missing field {}", q(f.name)),
                );
            }
        }
    }

    /// Decodes v into dst: a null is an error, whatever dst is.
    pub fn value<T: PlanValue>(&mut self, v: &Value, path: &str, dst: &mut T) {
        if v.kind == Kind::Null {
            self.fail(CODE_INVALID_PLAN, path, v, NULL_MSG);
            return;
        }
        dst.decode_value(v, path, self);
    }

    /// Reports whether v has kind k, recording an invalid_plan error otherwise.
    pub fn want(&mut self, v: &Value, path: &str, k: Kind) -> bool {
        if v.kind == k {
            return true;
        }
        if self.refused.contains(path) {
            return false;
        }
        self.fail(
            CODE_INVALID_PLAN,
            path,
            v,
            format!("expected {k}, found {}", v.kind),
        );
        false
    }

    /// v as a plain value, for fields of type any.
    pub(crate) fn generic(&mut self, v: &Value, path: &str) -> Option<json::Value> {
        Some(match v.kind {
            Kind::Bool => json::Value::Bool(v.bool),
            Kind::String => json::Value::String(v.str.clone()),
            Kind::Number => json::Value::Float(types_number(v, path, self)?),
            Kind::Array => {
                let mut out = Vec::with_capacity(v.items.len());
                for (i, it) in v.items.iter().enumerate() {
                    out.push(self.generic(it, &index(path, i as i64))?);
                }
                json::Value::Array(out)
            }
            Kind::Object => {
                let mut out = BTreeMap::new();
                for m in &v.members {
                    out.insert(m.key.clone(), self.generic(&m.value, &join(path, &m.key))?);
                }
                json::Value::Object(out)
            }
            Kind::Null => {
                self.fail(CODE_INVALID_PLAN, path, v, NULL_MSG);
                return None;
            }
        })
    }
}

use crate::types::number as types_number;

/// What refuses a null.
const NULL_MSG: &str = "null is not a value; leave the field out";

/// Appends a field name to a path: an empty name returns path and an empty
/// path returns name.
pub fn join(path: &str, name: &str) -> String {
    if name.is_empty() {
        return path.to_string();
    }
    if path.is_empty() {
        return name.to_string();
    }
    format!("{path}.{name}")
}

/// Appends a list index to a path.
pub fn index(path: &str, i: i64) -> String {
    format!("{path}[{i}]")
}

/// Marks the one field of an object that a string in the object's place
/// stands for: one that starts as the tag says (short = "#").
const SHORT_TAG: &str = "short";

/// The object that v, a string, stands for, None when v is none.
fn short_form(v: &Value, fields: &[Field]) -> Option<Value> {
    if v.kind != Kind::String {
        return None;
    }
    let field = fields.iter().find(|f| {
        let short = f.tag.get(SHORT_TAG);
        !short.is_empty() && v.str.starts_with(short)
    })?;
    Some(Value {
        kind: Kind::Object,
        off: v.off,
        end: v.end,
        members: vec![Member {
            key: field.name.into(),
            key_off: v.off,
            value: Rc::new(v.clone()),
        }],
        ..Value::default()
    })
}
