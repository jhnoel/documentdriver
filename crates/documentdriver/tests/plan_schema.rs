//! `help schema`: the JSON Schema of a format's plans.
use gostd::json::{Value, parse};
use std::path::Path;

type Tables = (
    &'static str,
    Vec<cli::FieldDoc>,
    Vec<cli::OpDoc>,
    &'static str,
);

/// Each format's plan settings, operations and examples.
fn formats() -> [Tables; 4] {
    let units = |other: &str| {
        let mut f = cli::field_doc("units", "string", "");
        f.enum_ = vec!["pt".into(), other.into()];
        vec![f]
    };
    [
        (
            "docx",
            docx_cli::plan_settings(),
            docx_cli::op_docs(),
            docs::DOCX_EXAMPLES,
        ),
        (
            "pptx",
            units("emu"),
            pptx_cli::op_docs(),
            docs::PPTX_EXAMPLES,
        ),
        (
            "vsdx",
            units("in"),
            vsdx_cli::op_docs(),
            docs::VSDX_EXAMPLES,
        ),
        ("xlsx", Vec::new(), xlsx_cli::op_docs(), docs::XLSX_EXAMPLES),
    ]
}

fn schema(of: &Tables) -> Value {
    let text = cli::plan_schema(of.0, &of.1, &of.2);
    parse(text.as_bytes()).unwrap_or_else(|e| panic!("{}: {e}", of.0))
}

/// Why `v` is not what `schema` describes, by the keywords plan_schema
/// writes.
fn fault(root: &Value, schema: &Value, v: &Value) -> Option<String> {
    let of = |name: &str| schema.get(name);
    if let Some(name) = of("$ref").and_then(|r| r.as_str()) {
        let name = name.strip_prefix("#/definitions/").unwrap();
        return fault(root, root.get("definitions")?.get(name).unwrap(), v);
    }
    let all = of("allOf").and_then(|a| a.as_array()).unwrap_or_default();
    if let Some(f) = all.iter().find_map(|s| fault(root, s, v)) {
        return Some(f);
    }
    for (word, most) in [("anyOf", usize::MAX), ("oneOf", 1)] {
        let Some(any) = of(word).and_then(|a| a.as_array()) else {
            continue;
        };
        let fit = any.iter().filter(|s| fault(root, s, v).is_none()).count();
        if fit == 0 || fit > most {
            let why: Vec<_> = any.iter().filter_map(|s| fault(root, s, v)).collect();
            return Some(format!("{v:?} fits {fit} of {word}: {why:?}"));
        }
    }
    let kind = match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        _ if v.as_f64().is_some_and(|n| n.fract() == 0.0) => "integer",
        _ => "number",
    };
    let want = of("type").and_then(|t| t.as_str());
    if want.is_some_and(|w| w != kind && (w, kind) != ("number", "integer")) {
        return Some(format!("{v:?} is not {want:?}"));
    }
    let same = |a: &Value| a.as_str() == v.as_str();
    if of("const").is_some_and(|c| !same(c)) {
        return Some(format!("{v:?} is not {:?}", of("const")));
    }
    let names = of("enum").and_then(|e| e.as_array());
    if names.is_some_and(|names| !names.iter().any(same)) {
        return Some(format!("{v:?} is none of {names:?}"));
    }
    if let Some(items) = v.as_array() {
        let count = |name: &str| of(name).and_then(|n| n.as_f64());
        let n = items.len() as f64;
        if count("minItems").is_some_and(|m| n < m) || count("maxItems").is_some_and(|m| n > m) {
            return Some(format!("{n} items"));
        }
        return items.iter().find_map(|i| fault(root, of("items")?, i));
    }
    let given = v.as_object()?;
    let required = of("required")
        .and_then(|r| r.as_array())
        .unwrap_or_default();
    let missing = required
        .iter()
        .find(|r| !given.contains_key(r.as_str().unwrap()));
    if missing.is_some() {
        return Some(format!("{given:?} lacks {missing:?}"));
    }
    given.iter().find_map(|(name, v)| {
        match of("properties")
            .and_then(|p| p.get(name))
            .or(of("additionalProperties"))
        {
            Some(Value::Bool(false)) => Some(format!("no field {name}")),
            Some(s) => fault(root, s, v).map(|f| format!("{name}: {f}")),
            None => None,
        }
    })
}

/// Each operation's example is a plan the schema of its format takes, and one
/// with a field of no operation is not.
#[test]
fn examples_fit_the_schema() {
    for f in formats() {
        let schema = schema(&f);
        let mode = if f.0 == "docx" {
            r#""change_mode":"direct","#
        } else {
            ""
        };
        for op in f.3.lines() {
            let plan = |op: &str| parse(format!("{{{mode}\"ops\":[{op}]}}").as_bytes()).unwrap();
            assert_eq!(fault(&schema, &schema, &plan(op)), None, "{}: {op}", f.0);
            let wrong = op.replacen('{', r#"{"zz":1,"#, 1);
            assert!(fault(&schema, &schema, &plan(&wrong)).is_some(), "{wrong}");
        }
    }
}

/// The plans the conformance gate applies are plans the docx schema takes.
#[test]
fn conformance_plans_fit_the_schema() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lines = std::fs::read_to_string(root.join("tools/conformance/docx-plans.jsonl")).unwrap();
    let schema = schema(&formats()[0]);
    for line in lines.lines().filter(|l| !l.is_empty()) {
        let case = parse(line.as_bytes()).unwrap();
        let mut plan = case.as_object().unwrap().clone();
        plan.retain(|name, _| ["ops", "styles", "redline"].contains(&&**name));
        plan.insert("change_mode".into(), Value::String("direct".into()));
        assert_eq!(
            fault(&schema, &schema, &Value::Object(plan)),
            None,
            "{line}"
        );
    }
}

/// Only a field help calls "value" takes any value: every other type word is
/// one the schema knows.
#[test]
fn every_type_word_is_known() {
    fn walk(at: &str, fields: &[cli::FieldDoc]) {
        for f in fields {
            let doc = cli::FieldDoc {
                fields: Vec::new(),
                ..f.clone()
            };
            let any = cli::plan_schema("", &[doc], &[]).contains("{}");
            let named = f.type_.contains("value") || f.type_ == "object";
            assert!(!any || named, "{at} {}: {}", f.name, f.type_);
            walk(at, &f.fields);
        }
    }
    for (format, settings, ops, _) in formats() {
        walk(format, &settings);
        ops.iter().for_each(|op| walk(&op.name, &op.fields));
    }
}
