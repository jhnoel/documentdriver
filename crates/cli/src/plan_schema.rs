//! The JSON Schema of a format's plans, built from the tables its help is
//! generated from.
use crate::*;
use gostd::json::Value as Json;
use std::collections::BTreeMap;

/// The JSON Schema (draft-07) of the plans of `format`, one line of JSON: its
/// `settings`, the members of a plan besides ops, base and contract, and its
/// operations. It names each value in the form results and help show; the
/// decoder also takes the other forms the contract lists.
pub fn plan_schema(format: &str, settings: &[FieldDoc], ops: &[OpDoc]) -> String {
    let schema = schema(format, settings, ops);
    // Text, numbers and lists of them have a JSON form.
    let json = marshal(&schema).unwrap_or_default();
    String::from_utf8_lossy(&json).into_owned() + "\n"
}

fn schema(format: &str, settings: &[FieldDoc], ops: &[OpDoc]) -> Json {
    let mut defs = Defs::new();
    let choices = ops.iter().map(|op| {
        let mut one = object(&op.fields, &mut defs);
        let name = members([("const", text(&op.name))]);
        put(&mut one, "properties", "op", name);
        require(&mut one, "op");
        describe(&mut one, &op.summary);
        one
    });
    let ops = members([
        ("type", text("array")),
        (
            "items",
            members([("oneOf", Json::Array(choices.collect()))]),
        ),
        ("description", text("Applied in order, all or none.")),
    ]);
    let mut plan = object(settings, &mut defs);
    put(&mut plan, "properties", "ops", ops);
    require(&mut plan, "ops");
    let base = members([
        ("type", text("string")),
        ("pattern", text("^sha256:[0-9a-f]{64}$")),
        (
            "description",
            text("The document the plan was written for, as read shows it."),
        ),
    ]);
    put(&mut plan, "properties", "base", base);
    let contract = members([
        ("type", text("integer")),
        ("minimum", Json::Int(1)),
        ("maximum", Json::Int(CONTRACT)),
    ]);
    put(&mut plan, "properties", "contract", contract);
    if let Json::Object(top) = &mut plan {
        let draft = "http://json-schema.org/draft-07/schema#";
        top.insert("$schema".into(), text(draft));
        top.insert("title".into(), text(&format!("{format} plan")));
        if !defs.is_empty() {
            top.insert("definitions".into(), Json::Object(defs));
        }
    }
    plan
}

/// The objects several fields hold, by name.
type Defs = BTreeMap<String, Json>;

fn text(s: &str) -> Json {
    Json::String(s.into())
}

fn members<const N: usize>(of: [(&str, Json); N]) -> Json {
    Json::Object(of.map(|(name, v)| (name.to_string(), v)).into())
}

/// Sets the member `name` of the object that `at` holds in `schema`.
fn put(schema: &mut Json, at: &str, name: &str, v: Json) {
    if let Json::Object(m) = schema
        && let Json::Object(inner) = m.entry(at.into()).or_insert_with(|| members([]))
    {
        inner.insert(name.into(), v);
    }
}

fn require(schema: &mut Json, name: &str) {
    if let Json::Object(m) = schema
        && let Json::Array(names) = m
            .entry("required".into())
            .or_insert_with(|| Json::Array(Vec::new()))
    {
        names.push(text(name));
    }
}

fn describe(schema: &mut Json, doc: &str) {
    if let Json::Object(m) = schema
        && !doc.is_empty()
    {
        m.insert("description".into(), text(doc));
    }
}

/// An object of `fields` and no others.
fn object(fields: &[FieldDoc], defs: &mut Defs) -> Json {
    let mut out = members([
        ("type", text("object")),
        ("additionalProperties", Json::Bool(false)),
    ]);
    for f in fields {
        // A nested field is named by its path.
        let name = f.name.rsplit('.').next().unwrap_or(&f.name);
        put(&mut out, "properties", name, field(f, defs));
        if f.required {
            require(&mut out, name);
        }
    }
    out
}

/// What one field holds.
fn field(f: &FieldDoc, defs: &mut Defs) -> Json {
    let mut out = typed(&f.type_, f, defs);
    // Members beside a $ref are ignored in this draft.
    if matches!(&out, Json::Object(m) if m.contains_key("$ref")) {
        out = members([("allOf", Json::Array(vec![out]))]);
    }
    describe(&mut out, &f.doc);
    // A default of null means left out, which a plan cannot say as null.
    if let Json::Object(m) = &mut out
        && !matches!(&*f.default, "" | "null")
    {
        let v = gostd::json::parse(f.default.as_bytes()).unwrap_or_else(|_| text(&f.default));
        m.insert("default".into(), v);
    }
    out
}

/// The object whose fields f lists: by its kind's name where others hold the
/// same, and one of its forms where not every field goes with every other.
fn held(f: &FieldDoc, defs: &mut Defs) -> Json {
    if f.fields.is_empty() {
        return members([("type", text("object"))]);
    }
    let whole = |defs: &mut Defs| {
        if f.forms.is_empty() {
            return object(&f.fields, defs);
        }
        let last = |f: &FieldDoc| f.name.rsplit('.').next().unwrap_or(&f.name).to_string();
        let forms = f.forms.iter().map(|(needs, may)| {
            let with = f.fields.iter().filter_map(|part| {
                let name = last(part);
                let required = needs.contains(&&*name);
                (required || may.contains(&&*name)).then(|| FieldDoc {
                    required,
                    ..part.clone()
                })
            });
            object(&with.collect::<Vec<_>>(), defs)
        });
        members([("anyOf", Json::Array(forms.collect()))])
    };
    if f.object.is_empty() {
        return whole(defs);
    }
    if !defs.contains_key(f.object) {
        let v = whole(defs);
        defs.insert(f.object.into(), v);
    }
    members([("$ref", text(&format!("#/definitions/{}", f.object)))])
}

/// What a type word of help says. A word it does not know is any value.
fn typed(word: &str, f: &FieldDoc, defs: &mut Defs) -> Json {
    let word = match word {
        "html, or a list of html" => "string or list of string",
        "rows of values" => "list of list of value",
        r#"object|"none""# => r#""none" or object"#,
        _ => word,
    };
    let (mut depth, mut from, mut any) = (0, 0, Vec::new());
    for (i, c) in word.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ' ' if depth == 0 && i >= from && word[i..].starts_with(" or ") => {
                any.push(typed(&word[from..i], f, defs));
                from = i + " or ".len();
            }
            _ => {}
        }
    }
    if from > 0 {
        any.push(typed(&word[from..], f, defs));
        return members([("anyOf", Json::Array(any))]);
    }
    if let Some(inner) = word.strip_prefix('(').and_then(|w| w.strip_suffix(')')) {
        return typed(inner, f, defs);
    }
    if let Some(item) = word.strip_prefix("list of ") {
        let counted = item
            .split_once(' ')
            .and_then(|(n, rest)| Some((n.parse::<i64>().ok()?, rest)));
        let mut out = members([("type", text("array"))]);
        if let Json::Object(m) = &mut out {
            m.insert(
                "items".into(),
                typed(counted.map_or(item, |(_, rest)| rest), f, defs),
            );
            if let Some((n, _)) = counted {
                m.insert("minItems".into(), Json::Int(n));
                m.insert("maxItems".into(), Json::Int(n));
            }
        }
        return out;
    }
    if let Some(value) = word.strip_prefix("object of ") {
        return members([
            ("type", text("object")),
            ("additionalProperties", typed(value, f, defs)),
        ]);
    }
    let of = |name: &str| members([("type", text(name))]);
    let names =
        |values: Vec<Json>| members([("type", text("string")), ("enum", Json::Array(values))]);
    match word {
        "string" | "strings" if !f.enum_.is_empty() => {
            names(f.enum_.iter().map(|v| text(v)).collect())
        }
        "string" | "strings" | "address" | "addresses" | "arrowhead" | "workbook|sheet:Name" => {
            of("string")
        }
        "boolean" | "booleans" => of("boolean"),
        "integer" | "integers" => of("integer"),
        "number" | "numbers" | "points" | "point" => of("number"),
        "object" | "objects" => held(f, defs),
        r#""none""# => names(vec![text("none")]),
        _ if word.contains('|') => names(word.split('|').map(text).collect()),
        _ => members([]),
    }
}
