//! `help schema`: the JSON Schema of a format's plans, made of the tables
//! that `help <op>` prints. It holds the standard spellings only.
use crate::*;
use std::collections::BTreeMap;

/// The form of a pptx arrowhead: a kind, then its width and length.
const ARROWHEAD: &str =
    "^(none|triangle|stealth|diamond|oval|arrow)( w=(sm|med|lg))?( len=(sm|med|lg))?$";

/// The schema of the plans of the format of app, one definition or operation
/// a line.
pub fn plan_schema(app: &App) -> String {
    let mut s = Schema::default();
    let mut fields = settings(app);
    fields.extend(plan_fields());
    let ops = app.op_docs.map_or_else(Vec::new, |f| f());
    let ops: Vec<String> = ops.iter().map(|op| s.operation(op)).collect();
    let all = Keys::default()
        .text("type", "array")
        .raw("minItems", "1")
        .raw("items", format!("{{\"anyOf\":[\n{}\n]}}", ops.join(",\n")));
    let properties = s.properties(&fields, "", &|f| (f.name == "ops").then(|| all.clone()));
    let kinds: Vec<String> = (s.kinds.iter())
        .map(|(name, schema)| format!("{}:{schema}", string(name)))
        .collect();
    let mut plan = Keys::default()
        .text("$schema", "https://json-schema.org/draft/2020-12/schema")
        .text("title", &format!("{} plan", app.tool))
        .text(
            "description",
            &format!(
                "What {} takes. The rules of an operation, and what it refuses, are in {}.",
                spell(&app.tool, "apply"),
                spell(&app.tool, "help <op>")
            ),
        );
    plan.0.extend(object(&fields, "", properties).0);
    if !kinds.is_empty() {
        plan = plan.raw("$defs", format!("{{\n{}\n}}", kinds.join(",\n")));
    }
    // One key a line at the top.
    format!("{{\n{}\n}}\n", plan.0.join(",\n"))
}

/// The keys of a JSON object, each with its value as JSON.
#[derive(Clone, Default)]
struct Keys(Vec<String>);

impl Keys {
    /// With a key whose value is JSON.
    fn raw(mut self, key: &str, value: impl AsRef<str>) -> Keys {
        self.0.push(format!("{}:{}", string(key), value.as_ref()));
        self
    }

    /// With a key whose value is a string.
    fn text(self, key: &str, value: &str) -> Keys {
        self.raw(key, string(value))
    }

    /// The object.
    fn json(&self) -> String {
        format!("{{{}}}", self.0.join(","))
    }
}

/// A JSON string.
fn string(s: &str) -> String {
    let text = gostd::json::marshal_with(s, false).unwrap_or_default();
    String::from_utf8(text).unwrap_or_default()
}

/// A JSON list of JSON values.
fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

/// A closed object with properties as [`Schema::properties`] gives them,
/// needing the required ones of fields, whose paths start with prefix.
fn object(fields: &[FieldDoc], prefix: &str, properties: String) -> Keys {
    let needed: Vec<String> = (fields.iter().filter(|f| f.required))
        .map(|f| string(key(f, prefix)))
        .collect();
    let keys = Keys::default()
        .text("type", "object")
        .raw("properties", properties);
    let keys = match needed.is_empty() {
        true => keys,
        false => keys.raw("required", list(needed)),
    };
    keys.raw("additionalProperties", "false")
}

/// The key of a field whose path starts with prefix.
fn key<'a>(f: &'a FieldDoc, prefix: &str) -> &'a str {
    f.name.strip_prefix(prefix).unwrap_or(&f.name)
}

/// The kinds of object several fields hold, by name.
#[derive(Default)]
struct Schema {
    kinds: BTreeMap<&'static str, String>,
}

impl Schema {
    /// The schema of an operation.
    fn operation(&mut self, op: &OpDoc) -> String {
        let name = FieldDoc {
            required: true,
            enum_: vec![op.name.clone()],
            ..field_doc("op", "string", "")
        };
        let fields: Vec<FieldDoc> = [name].into_iter().chain(op.fields.clone()).collect();
        let properties = self.properties(&fields, "", &|f| {
            (f.name == "as").then(|| {
                Keys::default()
                    .text("type", "string")
                    .text("pattern", ALIAS_PATTERN)
            })
        });
        let mut keys = Keys::default().text("description", op.summary.trim());
        keys.0.extend(object(&fields, "", properties).0);
        keys.json()
    }

    /// The properties of an object with fields, whose paths start with
    /// prefix. own gives the schema of a field that its type does not say.
    fn properties(
        &mut self,
        fields: &[FieldDoc],
        prefix: &str,
        own: &dyn Fn(&FieldDoc) -> Option<Keys>,
    ) -> String {
        let mut keys = Keys::default();
        for f in fields {
            let word = word(f).unwrap_or(Word::Json);
            let mut s = own(f).unwrap_or_else(|| self.word(f, &word));
            if !f.doc.is_empty() {
                s = s.text("description", f.doc.trim());
            }
            if !f.default.is_empty() {
                let text = matches!(word, Word::Str | Word::Names(_)) && f.default != "\"\"";
                s = match text {
                    true => s.text("default", &f.default),
                    false => s.raw("default", &f.default),
                };
            }
            keys = keys.raw(key(f, prefix), s.json());
        }
        keys.json()
    }

    /// The schema of what a type word of the field f says.
    fn word(&mut self, f: &FieldDoc, word: &Word) -> Keys {
        let one = Keys::default();
        match word {
            Word::Str => one.text("type", "string"),
            Word::Names(names) => one
                .text("type", "string")
                .raw("enum", list(names.iter().map(|n| string(n)))),
            Word::Arrowhead => one.text("type", "string").text("pattern", ARROWHEAD),
            Word::Bool => one.text("type", "boolean"),
            Word::Int => one.text("type", "integer"),
            Word::Num => one.text("type", "number"),
            Word::Json => one,
            Word::List(item, n) => {
                let items = self.word(f, item).json();
                let one = one.text("type", "array").raw("items", items);
                match n {
                    Some(n) => one
                        .raw("minItems", n.to_string())
                        .raw("maxItems", n.to_string()),
                    None => one,
                }
            }
            Word::Map(item) => {
                let item = self.word(f, item).json();
                one.text("type", "object").raw("additionalProperties", item)
            }
            Word::Any(all) => {
                let all: Vec<String> = all.iter().map(|w| self.word(f, w).json()).collect();
                one.raw("anyOf", list(all))
            }
            Word::Object if f.fields.is_empty() => one.text("type", "object"),
            Word::Object if f.object.is_empty() => {
                let prefix = format!("{}{}", f.name, separator(f));
                let properties = self.properties(&f.fields, &prefix, &|_| None);
                object(&f.fields, &prefix, properties)
            }
            Word::Object => {
                if !self.kinds.contains_key(f.object) {
                    // Named before it is made: it may hold one of its kind.
                    self.kinds.insert(f.object, String::new());
                    let made = self.kind(f).json();
                    self.kinds.insert(f.object, made);
                }
                one.text("$ref", &format!("#/$defs/{}", f.object))
            }
        }
    }

    /// The schema of the kind of object f holds: one object, or any of its
    /// forms.
    fn kind(&mut self, f: &FieldDoc) -> Keys {
        let fields = held(f);
        let mut one = |fields: &[FieldDoc]| {
            let properties = self.properties(fields, "", &|_| None);
            object(fields, "", properties)
        };
        if f.forms.is_empty() {
            return one(&fields);
        }
        let forms = (f.forms.iter())
            .map(|form| form_fields(&fields, form).unwrap_or_else(|_| fields.clone()))
            .map(|fields| one(&fields).json());
        Keys::default().raw("anyOf", list(forms))
    }
}
