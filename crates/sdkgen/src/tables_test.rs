use crate::tables::formats;

/// The errors a format's plan decoder gives plan.
fn parse(format: &str, plan: &str) -> Vec<cli::Error> {
    match format {
        "docx" => docx_ops::parse_plan(plan.as_bytes())
            .1
            .into_iter()
            .collect(),
        "pptx" => pptx_ops::parse_plan(plan.as_bytes())
            .err()
            .map(cli::Errors::from)
            .unwrap_or_default()
            .into_iter()
            .collect(),
        "vsdx" => vsdx_ops::parse_plan(plan.as_bytes())
            .1
            .into_iter()
            .collect(),
        "xlsx" => xlsx_ops::parse_plan(plan.as_bytes())
            .1
            .into_iter()
            .collect(),
        _ => panic!("{format}: no plan decoder in this test"),
    }
}

/// The errors a format's plan decoder gives a plan of one operation every
/// format has, with members before it, at path or, with none, anywhere.
fn errors(format: &str, members: &[String], path: Option<&str>) -> Vec<cli::Error> {
    let mut members = members.to_vec();
    members.push(r#""ops":[{"op":"document.set_properties","title":"t"}]"#.into());
    let plan = format!("{{{}}}", members.join(","));
    parse(format, &plan)
        .into_iter()
        .filter(|e| path.is_none_or(|p| e.path == p))
        .collect()
}

/// Each format's settings are its plan decoder's: the names are the ones the
/// decoder lists for an unknown field, a setting is required exactly when a
/// plan without it is refused at its path, and an enumerated setting takes
/// each listed value and refuses another.
#[test]
fn test_settings() {
    for f in formats() {
        let member = |name: &str, value: &str| format!("{name:?}:{value:?}");
        // The required settings but one, with the value of each that pick
        // takes.
        type Pick = fn(&[String]) -> Option<&String>;
        let settings = |but: &str, pick: Pick| -> Vec<String> {
            let needed = f.settings.iter().filter(|s| s.required && s.name != but);
            needed
                .map(|s| member(&s.name, pick(&s.enum_).unwrap()))
                .collect()
        };
        // docx change_mode direct needs no author; a setting of tracked
        // changes, looked at alone, needs change_mode track.
        let required = |but: &str| settings(but, <[String]>::last);
        let with = |mut members: Vec<String>, m: String| {
            members.push(m);
            members
        };

        let unknown = errors(f.name, &with(required(""), r#""zz":1"#.into()), Some("zz"));
        assert_eq!(unknown.len(), 1, "{}: errors at zz: {unknown:?}", f.name);
        let mut got: Vec<&str> = unknown[0].hint.split(", ").collect();
        let mut want = vec!["fields: ops", "base"];
        want.extend(f.settings.iter().map(|s| s.name.as_str()));
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(
            got, want,
            "{}: the decoder's plan fields, and the settings'",
            f.name
        );

        let errs = errors(f.name, &required(""), None);
        assert!(
            errs.is_empty(),
            "{}: a plan with the required settings is refused: {errs:?}",
            f.name
        );
        for s in &f.settings {
            let at = |members: &[String]| errors(f.name, members, Some(&s.name));
            let others = settings(&s.name, <[String]>::first);
            let without = at(&required(&s.name));
            assert_eq!(
                !without.is_empty(),
                s.required,
                "{}: a plan without {}: {without:?}",
                f.name,
                s.name
            );
            for v in &s.enum_ {
                let errs = at(&with(others.clone(), member(&s.name, v)));
                assert!(
                    errs.is_empty(),
                    "{}: {} {v:?} is refused: {errs:?}",
                    f.name,
                    s.name
                );
            }
            if !s.enum_.is_empty() {
                let errs = at(&with(others.clone(), member(&s.name, "no-such-value")));
                assert!(
                    !errs.is_empty(),
                    "{}: {} takes a value outside {:?}",
                    f.name,
                    s.name,
                    s.enum_
                );
            }
        }
    }
}

/// Each object field help lists is the one its format's plan decoder reads:
/// for an unknown key of it the decoder names the same fields.
#[test]
fn test_objects() {
    /// The fields of f that hold an object, at every depth.
    /// with the values the objects around it must have.
    fn objects<'a>(
        fields: &'a [cli::FieldDoc],
        around: &[String],
        out: &mut Vec<(&'a cli::FieldDoc, Vec<String>)>,
    ) {
        for f in fields.iter().filter(|f| !f.fields.is_empty()) {
            out.push((f, around.to_vec()));
            let mut around = around.to_vec();
            around.push(kinds(f).join(","));
            objects(&f.fields, &around, out);
        }
    }
    /// The members of f that must be there and have a list of values.
    fn kinds(f: &cli::FieldDoc) -> Vec<String> {
        let mut out = Vec::new();
        for sub in f.fields.iter().filter(|s| s.required) {
            if let Some(v) = sub.enum_.last() {
                out.push(format!("{:?}:{v:?}", sub.name.rsplit('.').next().unwrap()));
            }
        }
        out
    }
    let mut seen = 0;
    for f in formats() {
        for op in &f.ops {
            let mut all = Vec::new();
            objects(&op.fields, &[], &mut all);
            for (field, around) in all {
                let sep = crate::words::separator(field);
                let path = format!("{}{}", field.name, sep.trim_end_matches('.'));
                // Some readers look for unknown keys once the kind is known.
                let mut members = vec![r#""zz":1"#.to_string()];
                members.extend(kinds(field));
                let value = within(&path, format!("{{{}}}", members.join(",")), &around);
                let member = format!(r#"{{"op":{:?},{}"#, op.name, &value[1..]);
                let mut plan = vec![format!(r#""ops":[{member}]"#)];
                if f.name == "docx" {
                    plan.push(r#""change_mode":"direct""#.into());
                }
                let plan = format!("{{{}}}", plan.join(","));
                let at = format!("ops[0].{}.zz", path.replace("[]", "[0]"));
                let errs = parse(f.name, &plan);
                let e = errs.iter().find(|e| e.path == at);
                let e = e.unwrap_or_else(|| panic!("{plan}: no error at {at}: {errs:?}"));
                // In the hint, or in words: "line_spacing has mode and value".
                let list = match e.hint.split(": ").last() {
                    Some("") | None => e.message.rsplit(" has ").next().unwrap_or(""),
                    Some(list) => list,
                };
                let list = list.replace(" and ", ", ");
                let mut got: Vec<&str> = list.split(", ").collect();
                // A hint may leave out the key that says the kind.
                let kind = field
                    .fields
                    .iter()
                    .filter(|s| s.required && !s.enum_.is_empty());
                got.extend(kind.map(|s| s.name.rsplit('.').next().unwrap()));
                let mut want: Vec<&str> = field
                    .fields
                    .iter()
                    .map(|s| s.name.rsplit('.').next().unwrap())
                    .collect();
                got.sort_unstable();
                got.dedup();
                want.sort_unstable();
                assert_eq!(got, want, "{}: {plan}: {e:?}", f.name);
                seen += 1;
            }
        }
    }
    assert!(seen > 50, "{seen} object fields");
}

/// The object that holds value at a field's path, such as "levels[].format".
fn nested(path: &str, value: String) -> String {
    within(path, value, &[])
}

/// The object that holds value at a field's path, where the objects around
/// the field, outermost first, also have the members around gives.
fn within(path: &str, mut value: String, around: &[String]) -> String {
    let mut around = around.iter().rev();
    for key in path.rsplit('.') {
        let more = around.next().filter(|m| !m.is_empty());
        let more = more.map_or(String::new(), |m| format!(",{m}"));
        value = match key.strip_suffix("[]") {
            Some(k) => format!("{{{k:?}:[{value}]{more}}}"),
            None => format!("{{{key:?}:{value}{more}}}"),
        };
    }
    value
}

/// Every field of every operation has a text, at every depth.
#[test]
fn test_field_docs() {
    fn check(op: &str, fields: &[cli::FieldDoc]) {
        for f in fields {
            assert!(!f.doc.trim().is_empty(), "{op}: {} has no text", f.name);
            check(op, &f.fields);
        }
    }
    for f in formats() {
        for op in &f.ops {
            check(&format!("{} {}", f.name, op.name), &op.fields);
        }
    }
}

/// Each value field help lists for a field is one its format's plan decoder
/// takes there.
#[test]
fn test_enums() {
    /// The fields of f with a list of values, at every depth.
    fn closed<'a>(fields: &'a [cli::FieldDoc], out: &mut Vec<&'a cli::FieldDoc>) {
        for f in fields {
            if !f.enum_.is_empty() {
                out.push(f);
            }
            closed(&f.fields, out);
        }
    }
    let mut seen = 0;
    for f in formats() {
        for op in &f.ops {
            let mut all = Vec::new();
            closed(&op.fields, &mut all);
            for field in all {
                for v in &field.enum_ {
                    let list = field.type_.starts_with("list of ");
                    let value = if list {
                        format!("[{v:?}]")
                    } else {
                        format!("{v:?}")
                    };
                    let member = nested(&field.name, value);
                    let mut plan = format!(r#""ops":[{{"op":{:?},{}]"#, op.name, &member[1..]);
                    if f.name == "docx" {
                        plan += r#","change_mode":"direct""#;
                    }
                    let plan = format!("{{{plan}}}");
                    let at = format!("ops[0].{}", field.name.replace("[]", "[0]"));
                    let errs = parse(f.name, &plan);
                    let bad = errs
                        .iter()
                        .find(|e| e.path == at || e.path == format!("{at}[0]"));
                    assert!(bad.is_none(), "{}: {plan}: {bad:?}", f.name);
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 300, "{seen} values");
}
