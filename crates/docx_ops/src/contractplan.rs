use crate::*;
use gostd::strconv::quote;

/// ParsePlan decodes, validates and normalises a plan in the agent
/// contract's envelope (docs/contract.md, section 3), through the shared
/// plan decoder (internal/cli): ops is required and not empty; base and
/// contract are optional; change_mode is required; author is required
/// when the plan tracks changes or has a comment operation. Unknown and
/// duplicate keys and null are errors.
///
/// Every fault that can be found without the document is returned
/// together: the envelope's, then per operation its decoding faults
/// (invalid_plan, or invalid_operation for a malformed address), its
/// first broken rule or what is wrong with its html (invalid_operation), each with the path of the value
/// at fault.
///
/// A plan without a base has an empty Base: the caller fills in the
/// document's hash, which is what "the file as it is" means.
pub fn parse_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    parse(text, false)
}

/// parse_create_plan is parse_plan for the plan of a new document: one
/// without change_mode is direct, since there is nothing to track against,
/// and one with a base is refused, since the document has none.
pub fn parse_create_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    parse(text, true)
}

/// The hint for a plan that is a list of operations alone.
const BARE_LIST_HINT: &str = r#"put the list in an object: {"change_mode":"direct","ops":[...]}, or for tracked changes {"author":"Your Name","change_mode":"track","ops":[...]}"#;

/// parse is parse_plan, or with create parse_create_plan.
fn parse(text: &[u8], create: bool) -> (Option<Plan>, cli::Errors) {
    let (env, mut d) = cli::parse_plan(
        text,
        &cli::Grammar {
            settings: &[
                ("author", &[]),
                ("change_mode", unit_enum("ChangeMode")),
                ("redline", unit_enum("Redline")),
                ("styles", &[]),
            ],
            aliases: ALIASES,
            no_ops: NO_OPS,
            fields: &|op| lookup(op).map(|d| field_docs(&*d.new_spec(), None)),
        },
    );
    let Some(env) = env else {
        return (None, d.errs().clone());
    };
    let mut p = Plan {
        base: SourceHash(env.base.clone()),
        ..Default::default()
    };
    if create && !env.base.is_empty() {
        let msg = "a new document has no base: leave base out";
        d.fail(cli::CODE_INVALID_PLAN, "base", &*env.root, msg);
    }
    match env.settings.get("change_mode") {
        None if create => p.change_mode = ChangeMode(MODE_DIRECT.into()),
        None => {
            let msg = "missing field \"change_mode\" (track or direct)";
            let mut e = cli::Error::new(cli::CODE_INVALID_PLAN, "change_mode", msg);
            // A bare list of operations has no place for it.
            if text.trim_ascii_start().starts_with(b"[") {
                e = e.with_hint(BARE_LIST_HINT);
            }
            d.add(e, &*env.root);
        }
        Some(m) => {
            let mut mode = String::new();
            d.value(m, "change_mode", &mut mode);
            if mode == MODE_TRACK || mode == MODE_DIRECT {
                p.change_mode = ChangeMode(mode);
            } else if m.kind == cli::Kind::String {
                d.fail(
                    cli::CODE_INVALID_PLAN,
                    "change_mode",
                    &**m,
                    format!("change_mode is track or direct, not {}", quote(&mode)),
                );
            }
        }
    }
    let author = env.settings.get("author");
    if let Some(author) = author {
        d.value(author, "author", &mut p.author);
        if author.kind == cli::Kind::String && p.author.is_empty() {
            d.fail(
                cli::CODE_INVALID_PLAN,
                "author",
                &**author,
                "author must not be empty",
            );
        }
        d.xml_text(author, "author", "author");
    }
    if let Some(v) = env.settings.get("redline") {
        d.value(v, "redline", &mut p.redline);
        tracked_only(&mut d, &p.change_mode, v, "redline");
    }
    if let Some(v) = env.settings.get("styles") {
        let n = d.errs().len();
        d.value(v, "styles", &mut p.styles);
        if d.errs().len() == n {
            for dg in p.style_errors() {
                d.fail(&dg.code, &dg.path, &**v, dg.message);
            }
        }
    }
    let mut comments = false;
    for (i, op) in env.ops.iter().enumerate() {
        let name = env.names.get(i).cloned().unwrap_or_default();
        if name.is_empty() {
            continue; // the envelope reported it
        }
        let Some(def) = lookup(&name) else {
            d.unknown_op(i as i64, op, "docx", &op_names());
            continue;
        };
        comments = comments || name.starts_with("comment.");
        let at = cli::index("ops", i as i64);
        let mut spec = def.new_spec();
        if !decode_spec(&mut d, op, &at, &mut *spec) {
            continue;
        }
        if let Some(v) = op.get("redline") {
            tracked_only(&mut d, &p.change_mode, v, &cli::join(&at, "redline"));
        }
        if let Some((code, msg, path)) = def.check(&*spec) {
            d.fail(&code, &cli::join(&at, &path), &**op, msg);
            continue;
        }
        if !fail_html(&mut d, &name, op, &at) {
            continue;
        }
        if let Some(normalize) = &def.normalize {
            normalize(&mut *spec);
        }
        p.ops.push(Op {
            name,
            spec: Some(spec),
        });
    }
    if author.is_none() && (p.change_mode.0 == MODE_TRACK || comments) {
        let msg =
            "missing field \"author\": a plan that tracks changes or comments names who made them";
        let e = cli::Error::new(cli::CODE_INVALID_PLAN, "author", msg)
            .with_hint("add this line to the plan, before \"ops\", with the name the reader is to see: \"author\": \"Your Name\",");
        d.add(e, &*env.root);
    }
    if !d.errs().is_empty() {
        let mut errs = d.errs().clone();
        field_hints::hint_text_fields(&mut errs, &env.names);
        return (None, errs);
    }
    (Some(p), cli::Errors::default())
}

/// field_docs are cli::field_docs of an operation, a field of one of the
/// plan's own enumerated types with its values. Lengths are points here:
/// their decoders read a unit themselves and round to what a document
/// stores.
pub fn field_docs(
    spec: &dyn cli::PlanStruct,
    names: Option<&dyn Fn(&cli::Type) -> String>,
) -> Vec<cli::FieldDoc> {
    let named = |t: &cli::Type| {
        let own = t.deref().name();
        match names {
            _ if !unit_enum(own).is_empty() => own.into(),
            Some(names) => names(t),
            None => cli::type_name(t),
        }
    };
    let mut fields = cli::field_docs(spec, Some(&named));
    for f in &mut fields {
        let values = unit_enum(&f.type_);
        if !values.is_empty() {
            f.enum_ = values.iter().map(|v| v.to_string()).collect();
            f.type_ = "string".into();
        }
    }
    fields
}

/// tracked_only refuses v, the redline at path, in a direct plan.
fn tracked_only(d: &mut cli::Decoder, mode: &ChangeMode, v: &cli::Value, path: &str) {
    if mode.0 == MODE_DIRECT {
        let msg = "redline is how tracked changes are marked, and change_mode direct tracks none: leave redline out";
        d.fail(cli::CODE_INVALID_PLAN, path, v, msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// faults are the code and path of each fault of a plan.
    fn faults(plan: &str) -> Vec<String> {
        parse_plan(plan.as_bytes())
            .1
            .iter()
            .map(|e| format!("{} {}", e.code, e.path))
            .collect()
    }

    /// check parses each operation in a tracked plan and compares its first
    /// fault's code and path, "" for none.
    fn check(rows: &[(&str, &str)]) {
        for (op, want) in rows {
            let got = faults(&format!(
                r#"{{"author":"Ann","change_mode":"track","ops":[{op}]}}"#
            ));
            assert_eq!(got.first().map_or("", String::as_str), *want, "{op}");
        }
    }

    /// redline is diff or exact, on a tracked plan and on an operation of
    /// one that replaces text; it moves no id (SeedJSON). A direct plan has
    /// none.
    #[test]
    fn redlines() {
        let plan = |mode: &str, plan: &str, op: &str| {
            format!(
                r#"{{"author":"Ann","change_mode":"{mode}"{plan},"ops":[{{"op":"text.replace","at":"0000000A","select":"x","with":"redline"{op}}}]}}"#
            )
        };
        let without = parse_plan(plan("track", "", "").as_bytes()).0.unwrap();
        for (value, code) in [
            (r#""diff""#, ""),
            (r#""exact""#, ""),
            (r#""auto""#, ""),
            (r#""exactly""#, "invalid_operation"),
            ("true", "invalid_plan"),
            ("null", "invalid_plan"),
        ] {
            let field = format!(r#","redline":{value}"#);
            for (on_plan, on_op, path) in
                [(&field[..], "", "redline"), ("", &field, "ops[0].redline")]
            {
                let direct = faults(&plan("direct", on_plan, on_op));
                let refused = format!("invalid_plan {path}");
                let bad = format!("{code} {path}");
                assert!(
                    direct.contains(&refused) || direct.contains(&bad),
                    "{field}: {direct:?}"
                );
                let text = plan("track", on_plan, on_op);
                if !code.is_empty() {
                    assert_eq!(faults(&text), [format!("{code} {path}")], "{text}");
                    continue;
                }
                let p = parse_plan(text.as_bytes()).0.expect("a plan");
                assert!(p.canonical_json().contains(r#""redline":""#), "{text}");
                assert_eq!(p.seed_json(), without.canonical_json(), "{text}");
            }
        }
        check(&[(
            r#"{"op":"text.insert","at":"0000000A","position":"after","with":"x","redline":"exact"}"#,
            "invalid_plan ops[0].redline",
        )]);
    }

    /// A row or column operation without count means one row or column,
    /// with cells or without.
    #[test]
    fn count_default() {
        for op in [
            r#""op":"row.insert","at":"table:1/row:1","position":"after""#,
            r#""op":"row.insert","at":"table:1/row:1","position":"after","cells":["a"]"#,
            r#""op":"row.delete","at":"table:1/row:1""#,
            r#""op":"column.insert","at":"table:1/column:1","position":"after""#,
            r#""op":"column.insert","at":"table:1/column:1","position":"after","cells":["a"]"#,
            r#""op":"column.delete","at":"table:1/column:1""#,
        ] {
            let canonical = |count: &str| {
                let text = format!(r#"{{"change_mode":"direct","ops":[{{{op}{count}}}]}}"#);
                assert_eq!(faults(&text), Vec::<String>::new(), "{text}");
                parse_plan(text.as_bytes())
                    .0
                    .expect("a plan")
                    .canonical_json()
            };
            assert_eq!(canonical(""), canonical(r#","count":1"#));
        }
    }

    #[test]
    fn plan_values() {
        check(&[
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1.5}"#,
                "invalid_plan ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1e-7}"#,
                "invalid_plan ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":"1"}"#,
                "invalid_plan ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":null}"#,
                "invalid_plan ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":-1}"#,
                "invalid_operation ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":0}"#,
                "invalid_operation ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":-0.0}"#,
                "invalid_operation ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1.0}"#,
                "",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":4294967296}"#,
                "",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":9007199254740991}"#,
                "",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":9007199254740992}"#,
                "invalid_operation ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1e20}"#,
                "invalid_operation ops[0].occurrence",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1e400}"#,
                "invalid_operation ops[0].occurrence",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":0.01}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":-1}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":12.000000000001}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":0.05}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":0.5}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1.15}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":-0}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":0}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1638.5}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1e15}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1e300}"#,
                "invalid_operation ops[0].font_size",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1}"#,
                "",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1.5}"#,
                "",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":12.5}"#,
                "",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","font_size":1638}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","indent_left":0.01}"#,
                "invalid_operation ops[0].indent_left",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","indent_left":1e9}"#,
                "",
            ),
            (
                r#"{"op":"row.format","at":"table:1/row:1","height":0.07}"#,
                "invalid_operation ops[0].height",
            ),
            (
                r#"{"op":"table.format","at":"table:1","padding":{"top":-1}}"#,
                "invalid_operation ops[0].padding.top",
            ),
            (
                r#"{"op":"table.format","at":"table:1","width":"1e400%"}"#,
                "invalid_plan ops[0].width",
            ),
            (
                r#"{"op":"table.format","at":"table:1","width":{"unit":"auto"}}"#,
                "invalid_plan ops[0].width",
            ),
            (
                r#"{"op":"table.format","at":"table:1","width":"150%"}"#,
                "invalid_operation ops[0].width",
            ),
            (
                r#"{"op":"table.format","at":"table:1","width":"33.3%"}"#,
                "",
            ),
            (r#"{"op":"table.format","at":"table:1","width":"12pt"}"#, ""),
            (
                r#"{"op":"table.format","at":"table:1","width":"12px"}"#,
                "invalid_plan ops[0].width",
            ),
            (
                r#"{"op":"table.format","at":"table:1","padding":"2mm","column_widths":[72,"2cm"]}"#,
                "",
            ),
            (
                r#"{"op":"row.format","at":"table:1/row:1","height":"-1cm"}"#,
                "invalid_operation ops[0].height",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_before":"12"}"#,
                "invalid_operation ops[0].space_before",
            ),
            (r#"{"op":"table.format","at":"table:1","width":"auto"}"#, ""),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_before":0.15}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_before":0.35}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_before":1584}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_before":1584.05}"#,
                "invalid_operation ops[0].space_before",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_before":0.1500000000001}"#,
                "invalid_operation ops[0].space_before",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","space_after":"5pt"}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"exact","value":-1}}"#,
                "invalid_operation ops[0].line_spacing.value",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"multiple","value":-1.5}}"#,
                "invalid_operation ops[0].line_spacing.value",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"multiple","value":-1e-7}}"#,
                "invalid_operation ops[0].line_spacing.value",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"multiple","value":1.15}}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"multiple","value":132}}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","line_spacing":["multiple",2]}"#,
                "invalid_plan ops[0].line_spacing",
            ),
            (r#"{"op":"list.set","at":["0000000A"],"level":9}"#, ""),
            (
                r#"{"op":"list.set","at":["0000000A"],"level":10}"#,
                "invalid_operation ops[0].level",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"level":0}"#,
                "invalid_operation ops[0].level",
            ),
            (r#"{"op":"list.set","at":["0000000A"],"start":0}"#, ""),
            (
                r#"{"op":"list.set","at":["0000000A"],"start":2147483647}"#,
                "",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"start":2147483648}"#,
                "invalid_operation ops[0].start",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","restart_after":256}]}"#,
                "invalid_operation ops[0].levels[0].restart_after",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1."},{"format":"decimal","label":"%2.","restart_after":0}]}"#,
                "invalid_operation ops[0].levels[1].restart_after",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1."},{"format":"decimal","label":"%2.","restart_after":1}]}"#,
                "",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","start":2147483647}]}"#,
                "",
            ),
            (
                r#"{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","start":2147483648}]}"#,
                "invalid_operation ops[0].levels[0].start",
            ),
            (
                r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":100}"#,
                "",
            ),
            (
                r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":101}"#,
                "invalid_operation ops[0].count",
            ),
            (
                r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":0}"#,
                "invalid_operation ops[0].count",
            ),
            (
                r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":["a",""]}"#,
                "",
            ),
            (
                r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":2,"cells":["a"]}"#,
                "invalid_operation ops[0].count",
            ),
            (
                r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"cells":["a",""]}"#,
                "",
            ),
            (
                r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":2,"cells":["a"]}"#,
                "invalid_operation ops[0].count",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","alignment":"middle"}"#,
                "invalid_operation ops[0].alignment",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","alignment":"centred"}"#,
                "invalid_operation ops[0].alignment",
            ),
            (
                r#"{"op":"paragraph.format","at":"0000000A","alignment":"center"}"#,
                "",
            ),
            (
                r#"{"op":"text.format","at":"0000000A","select":"x","highlight":{"red":null}}"#,
                "invalid_plan ops[0].highlight",
            ),
        ]);
    }

    #[test]
    fn address_numbers() {
        check(&[
            (
                r#"{"op":"paragraph.insert","at":"table:7","position":"after","html":"x"}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table:007","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table:+5","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"0000000a","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"0000000G","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"$","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"$1 x","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"1","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"ID","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table:0","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table:","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table:-1","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table: 1","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.insert","at":"table:4294967296","position":"after","html":"x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.format","at":"00000000","alignment":"center"}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"80000000","alignment":"center"}"#,
                "",
            ),
            (
                r#"{"op":"paragraph.format","at":"FFFFFFFF","alignment":"center"}"#,
                "",
            ),
            (
                r#"{"op":"row.format","at":"table:1/row:10","height":20}"#,
                "",
            ),
            (
                r#"{"op":"row.format","at":"table:1/row:01","height":20}"#,
                "invalid_operation ops[0].at",
            ),
            (r#"{"op":"row.format","at":"$t/row:1","height":20}"#, ""),
            (
                r#"{"op":"row.format","at":"$t/row:+1","height":20}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"row.format","at":"table:01/row:1","height":20}"#,
                "invalid_operation ops[0].at",
            ),
            (r#"{"op":"comment.delete","at":"comment:7"}"#, ""),
            (r#"{"op":"comment.delete","at":"comment:0"}"#, ""),
            (
                r#"{"op":"comment.delete","at":"comment:007"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"comment.delete","at":"comment:+7"}"#,
                "invalid_operation ops[0].at",
            ),
            (r#"{"op":"revision.accept","at":"revision:42"}"#, ""),
            (r#"{"op":"revision.accept","at":"0000000A"}"#, ""),
            (r#"{"op":"revision.accept","at":["0000000A"]}"#, ""),
            (r#"{"op":"revision.accept","at":"revision:0"}"#, ""),
            (r#"{"op":"revision.accept","at":"revision:0~2"}"#, ""),
            (
                r#"{"op":"revision.accept","at":"revision:0042"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"revision.accept","at":"revision:00"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"revision.accept","at":"revision:+42"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"revision.accept","at":"revision:42~02"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"revision.accept","at":"revision:42~1"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"section.set_margins","at":"section:2","top":72}"#,
                "",
            ),
            (
                r#"{"op":"section.set_margins","at":"section:final","top":72}"#,
                "",
            ),
            (
                r#"{"op":"section.set_margins","at":"section:0","top":72}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"section.set_margins","at":"section:02","top":72}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"section.set_margins","at":"section:+2","top":72}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"section.set_margins","at":"section:00000002","top":72}"#,
                "",
            ),
            (r#"{"op":"equation.delete","at":"0000000A/equation:2"}"#, ""),
            (
                r#"{"op":"equation.delete","at":"0000000A/equation:0"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"equation.delete","at":"0000000A/equation:02"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"equation.delete","at":"0000000A/equation:+2"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"equation.delete","at":"0000000A/equation:x"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"equation.delete","at":"0000000a/equation:2"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"paragraph.delete","at":["1"]}"#,
                "invalid_operation ops[0].at[0]",
            ),
        ]);
    }

    #[test]
    fn targets_and_shape() {
        check(&[
            (
                r#"["paragraph.delete",["0000000A"]]"#,
                "invalid_plan ops[0]",
            ),
            (
                r#"{"op":"table.format","at":"table:1","format":{"layout":"fixed"}}"#,
                "invalid_plan ops[0].format",
            ),
            (
                r#"{"op":"table.delete","at":"table:1","x":1}"#,
                "invalid_plan ops[0].x",
            ),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x"}"#,
                "invalid_plan ops[0].with",
            ),
            (r#"{"op":0}"#, "invalid_plan ops[0].op"),
            (
                r#"{"op":"text.replace","at":"0000000A","select":"x","select":"z","with":"y"}"#,
                "invalid_json ",
            ),
            (
                r#"{"op":"header.set","html":"x"}"#,
                "invalid_plan ops[0].at",
            ),
            (
                r#"{"op":"header.set","at":"section:final","html":"<p>x</p>"}"#,
                "",
            ),
            (r#"{"op":"revision.accept"}"#, "invalid_operation ops[0].at"),
            (
                r#"{"op":"revision.accept","author":"Ann"}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"revision.accept","at":[]}"#,
                "invalid_operation ops[0].at",
            ),
            (
                r#"{"op":"revision.reject","at":"revision:1","all":true}"#,
                "invalid_operation ops[0].all",
            ),
            (
                r#"{"op":"revision.convert_to_formatting"}"#,
                "invalid_operation ops[0]",
            ),
            (
                r#"{"op":"text.revise","edits":[{"select":"a","with":"b"}]}"#,
                "invalid_plan ops[0]",
            ),
            (
                r#"{"op":"text.revise","all":true,"edits":[{"select":"a","with":"b"}]}"#,
                "",
            ),
            (
                r#"{"op":"text.revise","at":"0000000A","all":true,"edits":[{"select":"a","with":"b"}]}"#,
                "invalid_operation ops[0].all",
            ),
            (
                r#"{"op":"text.revise","at":"0000000A","edits":[["a","b"]]}"#,
                "invalid_plan ops[0].edits[0]",
            ),
        ]);
    }

    /// A list of operations alone is a whole plan for a new document; for
    /// one that exists it lacks change_mode, and the hint shows the object.
    #[test]
    fn bare_list() {
        let op = r#"{"op":"document.set_properties","title":"T"}"#;
        let list = format!("[{op}]");
        let (_, errs) = parse_plan(list.as_bytes());
        assert_eq!(faults(&list), ["invalid_plan change_mode"]);
        let hint = &errs[0].hint;
        for form in [
            r#"{"change_mode":"direct","ops":[...]}"#,
            r#"{"author":"Your Name","change_mode":"track","ops":[...]}"#,
        ] {
            assert!(hint.contains(form), "{hint}");
            assert_eq!(faults(&form.replace("[...]", &list)), [""; 0]);
        }
        let (_, errs) = parse_plan(format!(r#"{{"ops":{list}}}"#).as_bytes());
        assert_eq!(errs[0].hint, "");
        let (plan, errs) = parse_create_plan(list.as_bytes());
        assert!(errs.is_empty());
        assert_eq!(plan.unwrap().change_mode.0, MODE_DIRECT);
    }

    #[test]
    fn envelope() {
        for (plan, want) in [
            (
                r#"{"change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}"#,
                &[][..],
            ),
            (
                r#"{"change_mode":"track","ops":[{"op":"revision.accept","all":true}]}"#,
                &["invalid_plan author"],
            ),
            (
                r#"{"change_mode":"direct","ops":[{"op":"comment.add","at":"0000000A","text":"t"}]}"#,
                &["invalid_plan author"],
            ),
            (
                r#"{"author":"","change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}"#,
                &["invalid_plan author"],
            ),
            (
                r#"{"author":"Ann","ops":[]}"#,
                &["invalid_plan ops", "invalid_plan change_mode"],
            ),
            (
                r#"{"author":"Ann","change_mode":"suggest","ops":[{"op":"revision.accept","all":true}]}"#,
                &["invalid_plan change_mode"],
            ),
            (
                r#"{"author":"Ann","change_mode":"direct","contract":2,"ops":[{"op":"revision.accept","all":1}]}"#,
                &["invalid_plan ops[0].all"],
            ),
            (
                r##"{"author":"Ann","change_mode":"direct","ops":[
                {"op":"text.swap","at":"0000000A","select":"a","with":"b"},
                {"op":"text.replace","at":"0000000A","select":"","with":"b"},
                {"op":"row.insert","at":"table:1/row:1","position":"sideways","count":1},
                {"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":1,"column_span":1},
                {"op":"text.format","at":"0000000A","select":"x","bold":true,"colour":"#FF0000"},
                {"op":"revision.accept","all":true}]}"##,
                &[
                    "invalid_plan ops[0].op",
                    "invalid_operation ops[1].select",
                    "invalid_operation ops[2].position",
                    "invalid_operation ops[3].column_span",
                    "invalid_plan ops[4].colour",
                ],
            ),
        ] {
            assert_eq!(faults(plan), want, "{plan}");
        }
    }

    #[test]
    fn nesting_limit() {
        for (depth, want) in [
            (128, "invalid_plan ops[0]"),
            (129, "invalid_json "),
            (100_000, "invalid_json "),
        ] {
            assert_eq!(
                faults(&("[".repeat(depth) + &"]".repeat(depth)))[0],
                want,
                "{depth} levels"
            );
        }
    }

    /// Each rule's example breaks that rule and no earlier one, and gets
    /// its code, message and path; a stored rule is left to the document.
    #[test]
    fn rule_examples() {
        for d in ops() {
            for (i, r) in d
                .rules
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.example.is_empty())
            {
                let what = format!("{} rule {i}: {}", d.name, r.example);
                let mut spec = d.new_spec();
                let v =
                    cli::parse_json(r.example.as_bytes()).unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(
                    decode_spec(
                        &mut cli::Decoder::new(r.example.as_bytes()),
                        &v,
                        "",
                        &mut *spec
                    ),
                    "{what}: does not decode"
                );
                let broken: Vec<usize> = (0..=i).filter(|&j| (d.rules[j].bad)(&*spec)).collect();
                assert_eq!(broken, [i], "{what}");
                let plan = format!(
                    r#"{{"author":"Ann","change_mode":"track","ops":[{}]}}"#,
                    r.example
                );
                let (_, errs) = parse_plan(plan.as_bytes());
                if r.stored {
                    assert!(errs.is_empty(), "{what}: refused with the plan");
                    continue;
                }
                assert!(!errs.is_empty(), "{what}: {plan} is accepted");
                assert_eq!(
                    (errs.len(), errs[0].code.as_str()),
                    (1, r.code().as_str()),
                    "{what}"
                );
                if r.explain.is_none() {
                    assert_eq!(
                        (&errs[0].message, &errs[0].path),
                        (&r.msg, &cli::join("ops[0]", &r.path)),
                        "{what}"
                    );
                }
            }
        }
    }

    /// Every form that can only mean one colour is taken; anything else is
    /// refused with the forms.
    #[test]
    fn colors() {
        let op = |op: &str, color: &str| {
            let plan = format!(r#"{{"change_mode":"direct","ops":[{{{op}{color}}}]}}"#);
            parse_plan(plan.as_bytes()).1
        };
        for (member, end) in [
            (
                r#""op":"text.format","at":"0000000A","select":"x","color":"#,
                "",
            ),
            (
                r#""op":"table.format","at":"table:1","borders":{"top":{"style":"single","color":"#,
                "}}",
            ),
            (
                r#""op":"cell.format","at":"table:1/row:1/cell:1","fill":"#,
                "",
            ),
        ] {
            for c in ["red", "F00", "##FF0000", "FF00000"] {
                let errs = op(member, &format!(r#""{c}"{end}"#));

                assert_eq!(
                    errs.iter().map(|e| &e.message[..]).collect::<Vec<_>>(),
                    [format!(
                        "\"{c}\" is not a colour: want {}",
                        cli::COLOR_FORMS
                    )]
                );
            }
            for c in ["#FF0000", "#ff0000", "ff0000", "#F00"] {
                let errs = op(member, &format!(r#""{c}"{end}"#));
                assert!(errs.is_empty(), "{member} {c}");
            }
        }
    }

    /// An enumerated value is given as shown, in snake_case, or as OOXML
    /// spells it, and is one plan either way.
    #[test]
    fn enumerated_values() {
        let canonical = |op: &str| {
            let plan = format!(r#"{{"change_mode":"direct","ops":[{{{op}}}]}}"#);
            let (plan, errs) = parse_plan(plan.as_bytes());
            plan.map(|p| p.canonical_json()).ok_or(errs)
        };
        for (op, shown, stored) in [
            (
                r#""op":"list.set","at":["0000000A"],"format":"#,
                "lower_letter",
                "lowerLetter",
            ),
            (
                r#""op":"section.set_boundary","at":"0000000A","break_type":"#,
                "next_page",
                "nextPage",
            ),
            (
                r#""op":"section.set_layout","page_number_format":"#,
                "upper_roman",
                "upperRoman",
            ),
            (
                r#""op":"row.format","at":"table:1/row:1","height":9,"height_rule":"#,
                "at_least",
                "atLeast",
            ),
            (
                r#""op":"text.format","at":"0000000A","select":"x","highlight":"#,
                "dark_blue",
                "darkBlue",
            ),
        ] {
            let plan = |value: &str| canonical(&format!(r#"{op}"{value}""#));
            let got = plan(shown).expect(shown);
            assert!(got.contains(&format!(r#""{shown}""#)), "{got}");
            assert_eq!(plan(stored).expect(stored), got);
            let errs = plan("Next").expect_err("no such value");
            assert_eq!(errs[0].code, cli::CODE_INVALID_OPERATION);
            assert!(errs[0].message.contains(shown), "{}", errs[0].message);
        }
    }

    /// One number is the padding of all four sides.
    #[test]
    fn padding() {
        let canonical = |padding: &str| {
            let plan = format!(
                r#"{{"change_mode":"direct","ops":[{{"op":"table.format","at":"table:1","padding":{padding}}}]}}"#
            );
            parse_plan(plan.as_bytes()).0.map(|p| p.canonical_json())
        };
        let all = canonical(r#"{"top":4,"right":4,"bottom":4,"left":4}"#);
        assert!(all.is_some());
        assert_eq!(canonical("4"), all);
        assert_eq!(canonical("{}"), None);
    }

    /// Equivalent LaTeX spellings are one plan, held in canonical form.
    #[test]
    fn equation_replace_la_te_x() {
        let canonical = |latex: &str| {
            let plan = format!(
                r#"{{"author":"Ann","change_mode":"track","ops":[{{"op":"equation.replace","at":"0000000A","latex":"{latex}"}}]}}"#
            );
            parse_plan(plan.as_bytes()).0.map(|p| p.canonical_json())
        };
        let got = canonical("x^2+\\\\dfrac12").expect("LaTeX the grammar reads");
        assert!(got.contains(r#""latex":"x^{2}+\\frac{1}{2}""#), "{got}");
        assert_eq!(canonical("x^2"), canonical("x^{2}"));
        assert_eq!(canonical("\\\\frac{a}"), None);
    }

    /// A target keeps the form, one address or a list, it was written in.
    #[test]
    fn paragraph_targets() {
        for (at, want) in [
            (r#"[]"#, "ops[0].at"),
            (r#"["0000000A","bad"]"#, "ops[0].at[1]"),
            (r#"["0000000A"]"#, ""),
            (r#""0000000A""#, ""),
        ] {
            let plan = format!(
                r#"{{"change_mode":"direct","ops":[{{"op":"paragraph.format","at":{at},"alignment":"right"}}]}}"#
            );
            let (p, errs) = parse_plan(plan.as_bytes());
            assert_eq!(errs.first().map_or("", |e| e.path.as_str()), want, "{at}");
            if let Some(p) = p {
                assert!(
                    p.canonical_json().contains(&format!(r#""at":{at}"#)),
                    "{at}"
                );
            }
        }
    }
}
