use crate::tables::formats;

/// The errors a format's plan decoder gives a plan of one operation every
/// format has, with members before it, at path or, with none, anywhere.
fn errors(format: &str, members: &[String], path: Option<&str>) -> Vec<cli::Error> {
    let mut members = members.to_vec();
    members.push(r#""ops":[{"op":"document.set_properties","title":"t"}]"#.into());
    let plan = format!("{{{}}}", members.join(","));
    let errs = match format {
        "docx" => docx_ops::parse_plan(plan.as_bytes()).1,
        "pptx" => pptx_ops::parse_plan(plan.as_bytes())
            .err()
            .map(cli::Errors::from)
            .unwrap_or_default(),
        "vsdx" => vsdx_ops::parse_plan(plan.as_bytes()).1,
        "xlsx" => xlsx_ops::parse_plan(plan.as_bytes()).1,
        _ => panic!("{format}: no plan decoder in this test"),
    };
    errs.into_iter()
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
        // The required settings but one, with the last value of each: docx
        // change_mode direct needs no author.
        let required = |but: &str| -> Vec<String> {
            let needed = f.settings.iter().filter(|s| s.required && s.name != but);
            needed
                .map(|s| member(&s.name, s.enum_.last().unwrap()))
                .collect()
        };
        let with = |mut members: Vec<String>, m: String| {
            members.push(m);
            members
        };

        let unknown = errors(f.name, &with(required(""), r#""zz":1"#.into()), Some("zz"));
        assert_eq!(unknown.len(), 1, "{}: errors at zz: {unknown:?}", f.name);
        let mut got: Vec<&str> = unknown[0].hint.split(", ").collect();
        let mut want = vec!["plan fields: ops", "base", "contract"];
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
            let others = required(&s.name);
            let without = at(&others);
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
