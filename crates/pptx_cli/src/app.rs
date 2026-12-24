use crate::*;
use std::collections::BTreeMap;
use std::rc::Rc;

/// App returns the pptx application, released as version.
pub fn app(version: &str) -> Rc<cli::App> {
    let handlers: [(&str, cli::Handler); 6] = [
        ("read", Rc::new(run_read)),
        ("find", Rc::new(run_find)),
        ("apply", Rc::new(run_apply)),
        ("create", Rc::new(run_create)),
        ("xml", Rc::new(run_xml)),
        ("render", Rc::new(run_render)),
    ];
    let topic = |name: &str, text: fn() -> String| {
        (name.to_string(), Rc::new(text) as Rc<dyn Fn() -> String>)
    };
    Rc::new(cli::App {
        tool: "pptx".into(),
        alias: "powerpoint",
        instead: crate::instead::instead(),
        version: version.into(),
        summary: "pptx reads and edits the objects on PowerPoint slides: shapes, connectors,\ngroups, pictures and their text, and creates new decks. It leaves everything it\ndid not target untouched.".into(),
        guide: crate::guide::GUIDE,
        commands: vec![read_command(), find_command(), apply_command(), create_command(), xml_command(), render_command()],
        handlers: BTreeMap::from(handlers.map(|(name, h)| (name.to_string(), h))),
        topics: BTreeMap::from([topic("ops", ops_help), topic("html", html_help)]),
        topic: Some(Rc::new(op_help)),
        ops: Some(pptx_ops::op_names),
        aliases: pptx_ops::ALIASES,
        no_ops: pptx_ops::NO_OPS,
        op_docs: Some(crate::op_docs),
        settings: Some(settings),
        debug: Some(Rc::new(run_debug)),
    })
}

/// flag is a command's flag; words are the values it is limited to.
pub(crate) fn flag(name: &str, value: &str, words: &[&str], help: &str) -> cli::Flag {
    cli::Flag {
        name: name.into(),
        value: value.into(),
        enum_: words.iter().map(|w| w.to_string()).collect(),
        help: help.into(),
        ..Default::default()
    }
}

/// The fields of a pptx plan besides those every plan has.
pub fn settings() -> Vec<cli::FieldDoc> {
    cli::units_setting("emu")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// run runs the command line and returns its exit code, stdout and stderr.
    fn run(args: &[&str]) -> (i64, String, String) {
        let args: Vec<String> = ["pptx"].iter().chain(args).map(|a| a.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let program = cli::Program {
            apps: vec![Rc::unwrap_or_clone(app("1.2.3"))],
            recognise: Rc::new(|_| Ok("pptx".into())),
        };
        let code = program.run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn exit_codes() {
        for (args, want) in [
            (&[][..], 2),
            (&["help"], 0),
            (&["read"], 2),
            (&["help", "ops"], 0),
            (&["help", "html"], 0),
            (&["help", "object.add"], 0),
            (&["apply", "--help"], 0),
            (&["bogus"], 2),
            (&["render", "deck.pptx"], 2),
            (&["xml", "deck.pptx", "slide3"], 2),
            (
                &["read", "deck.pptx", "--slide", "slide1", "--region", "1,2"],
                2,
            ),
            (&["debug"], 2),
            (&["debug", "help"], 0),
            (&["debug", "set-attr", "deck.pptx"], 2),
        ] {
            let (code, out, err) = run(args);
            assert_eq!(code, want, "{args:?}: {out}{err}");
            assert_eq!(out.is_empty(), want != 0, "{args:?}");
            assert_eq!(err.is_empty(), want == 0, "{args:?}");
        }
    }

    /// apply checks a plan of the operations against a fixture deck and
    /// returns what run does.
    fn apply(ops: &str) -> (i64, String, String) {
        let dir = laws::TempDir::new();
        let plan = dir.file("plan.json");
        std::fs::write(&plan, format!(r#"{{"ops":[{ops}]}}"#)).unwrap();
        let deck = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/soffice/diagram.pptx"
        );
        run(&["apply", deck, &plan, "--dry-run"])
    }

    /// The lists `help html` shows are text a plan takes, and a list item
    /// without its bullet is not.
    #[test]
    fn help_html_lists() {
        let help = run(&["help", "html"]).1;
        let lists: Vec<&str> = help
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("<ul><li") || l.starts_with("<ol><li"))
            .collect();
        assert_eq!(lists.len(), 2, "{help}");
        for list in lists {
            let set = |html: &str| {
                let html = html.replace('"', "\\\"");
                apply(&format!(
                    r#"{{"op":"text.set","at":"slide1/s4","html":"{html}"}}"#
                ))
            };
            let (code, _, err) = set(list);
            assert_eq!(code, 0, "{list}: {err}");
            let (open, close) = (list.find(" data-").unwrap(), list.find("\">").unwrap());
            let (code, _, err) = set(&format!("{}{}", &list[..open], &list[close + 1..]));
            assert_eq!(code, 1, "{list} without its bullet: {err}");
        }
    }

    /// The colour with a modifier `help ops` shows is one a plan takes, and
    /// its number is the percentage the text says.
    #[test]
    fn help_color_modifier() {
        let help = run(&["help", "ops"]).1;
        let words = help.split_whitespace().collect::<Vec<_>>().join(" ");
        let color = r#"{"scheme": "accent1", "mods": [{"lum_mod": 75000}]}"#;
        assert!(
            words.contains(&format!("{color} is accent1 at 75% luminance")),
            "{help}"
        );
        let (code, out, err) = apply(&format!(
            r#"{{"op":"object.set","at":"slide1/s4","fill":{color}}}"#
        ));
        assert_eq!(code, 0, "{err}");
        // accent1 is #18A303, whose luminance (HSL) is 0.325: 0.244 is left.
        assert!(out.contains(r##""hex":"#127A02""##), "{out}");
    }

    #[test]
    fn first_diff_is_the_first_unequal_byte() {
        for (a, b, want) in [
            ("abc", "abd", 2),
            ("ab", "abc", 2),
            ("", "x", 0),
            ("x", "x", 1),
        ] {
            assert_eq!(first_diff(a.as_bytes(), b.as_bytes()), want);
        }
    }
}
