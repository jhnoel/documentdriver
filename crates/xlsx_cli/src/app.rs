use crate::*;
use std::rc::Rc;

/// The keys of what apply prints.
const APPLY_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &cli::APPLY_KEYS,
    keys: &[cli::key("unchanged", "how many parts are as they were")],
}];

/// The keys of create: it writes no parts, for every part is new.
const XLSX_CREATE_KEYS: [cli::ResultKey; 7] = {
    let [
        new_base,
        dry_run,
        saved,
        aliases,
        changed,
        deleted,
        hazards,
        _,
    ] = cli::CREATE_KEYS;
    [new_base, dry_run, saved, aliases, changed, deleted, hazards]
};

/// The keys of what create prints.
const CREATE_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &XLSX_CREATE_KEYS,
    keys: &[],
}];

/// strings are the owned strings a grammar holds.
pub(crate) fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// flag is a flag with its value's name ("" for a boolean flag), the
/// values it takes (empty: not enumerated) and its help.
pub(crate) fn flag(name: &str, value: &str, enum_: &[&str], help: &str) -> cli::Flag {
    cli::Flag {
        name: name.into(),
        value: value.into(),
        enum_: strings(enum_),
        help: help.into(),
        ..Default::default()
    }
}

/// hidden is a flag that is not listed.
fn hidden(name: &str, value: &str) -> cli::Flag {
    cli::Flag {
        hidden: true,
        ..flag(name, value, &[], "")
    }
}

/// applyCommand is the grammar and help of xlsx apply.
pub(crate) fn apply_command() -> cli::Command {
    cli::Command {
        name: "apply".into(),
        args: strings(&["file.xlsx", "plan.json|-"]),
        json: true,
        results: APPLY_RESULTS,
        summary: "apply a plan of operations, all or nothing".into(),
        flags: vec![
            flag("dry-run", "", &[], "do everything except write"),
            cli::out_flag(),
            flag(
                "changed",
                "ids|full",
                &["ids", "full"],
                "show changed units as addresses only, or as read shows them (default)",
            ),
            flag(
                "recalc",
                "",
                &[],
                "compute formula values with LibreOffice (soffice from DD_SOFFICE or PATH) and store them",
            ),
            hidden("seed", "n"),
            hidden("clock", "rfc3339"),
        ],
        help: apply_help(),
        ..Default::default()
    }
}

/// createCommand is the grammar and help of xlsx create.
pub(crate) fn create_command() -> cli::Command {
    cli::Command {
        name: "create".into(),
        no_document: true,
        optional: strings(&["plan.json|-"]),
        json: true,
        results: CREATE_RESULTS,
        summary: "write a new workbook, optionally with a plan applied".into(),
        flags: vec![
            flag("dry-run", "", &[], "check and write nothing"),
            cli::required_out_flag(),
            flag(
                "recalc",
                "",
                &[],
                "compute formula values with LibreOffice, as apply --recalc",
            ),
            hidden("seed", "n"),
            hidden("clock", "rfc3339"),
        ],
        help: CREATE_HELP.into(),
        ..Default::default()
    }
}

/// Topic writes the text of a help topic.
type Topic = Rc<dyn Fn() -> String>;

/// App returns the xlsx application, released as version.
pub fn app(version: &str) -> Rc<cli::App> {
    let handlers: [(&str, cli::Handler); 4] = [
        ("read", Rc::new(run_read)),
        ("find", Rc::new(run_find)),
        ("apply", Rc::new(run_apply)),
        ("create", Rc::new(run_create)),
    ];
    let topics: [(&str, Topic); 3] = [
        ("values", Rc::new(values_help)),
        ("ops", Rc::new(ops_help)),
        ("hazards", Rc::new(hazards_help)),
    ];
    Rc::new(cli::App {
        tool: "xlsx".into(),
        alias: "excel",
        instead: crate::instead::instead(),
        version: version.into(),
        summary:
            "xlsx reads and edits Excel workbooks: cells, formulas, sheets, names and formats."
                .into(),
        guide: crate::guide::GUIDE,
        commands: vec![
            read_command(),
            find_command(),
            apply_command(),
            create_command(),
        ],
        handlers: handlers
            .into_iter()
            .map(|(name, h)| (name.to_string(), h))
            .collect(),
        topics: topics
            .into_iter()
            .map(|(name, t)| (name.to_string(), t))
            .collect(),
        topic: Some(Rc::new(op_help)),
        ops: Some(xlsx_ops::op_names),
        aliases: xlsx_ops::ALIASES,
        no_ops: xlsx_ops::NO_OPS,
        op_docs: Some(crate::op_docs),
        settings: Some(settings),
        debug: None,
    })
}

/// The fields of an xlsx plan besides those every plan has.
pub fn settings() -> Vec<cli::FieldDoc> {
    vec![cli::FieldDoc {
        name: "author".into(),
        type_: "string".into(),
        doc: "The name new comments are by; not empty. Needed when the plan has a comment.add."
            .into(),
        ..Default::default()
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// run runs the command line: exit code, stdout, stderr.
    fn run(args: &[&str]) -> (i64, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = app("1.2.3").run(&strings(args), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    /// refused checks that args are refused with code at path before any
    /// file is read.
    fn refused(args: &[&str], exit: i64, code: &str, path: &str) {
        let (got, out, err) = run(args);
        assert_eq!(got, exit, "{args:?}: {err}");
        assert_eq!(out, "", "{args:?}");
        assert!(
            err.contains(&format!(r#""code":"{code}""#)),
            "{args:?}: {err}"
        );
        assert!(
            err.contains(&format!(r#""path":"{path}""#)),
            "{args:?}: {err}"
        );
    }

    #[test]
    fn help_lists_every_command() {
        let (code, out, _) = run(&["help"]);
        assert_eq!(code, cli::EXIT_OK);
        assert!(
            out.contains("usage: documentdriver xlsx <command>"),
            "{out}"
        );
        for c in ["read", "find", "apply", "create"] {
            assert!(out.contains(&format!("  {c} ")), "{out}");
            let (code, out, _) = run(&["help", c]);
            assert_eq!(code, cli::EXIT_OK);
            assert!(
                out.contains(&format!("usage: documentdriver xlsx {c}")),
                "{out}"
            );
        }
    }

    #[test]
    fn flags_that_do_not_go_together() {
        let usage =
            |args: &[&str], path: &str| refused(args, cli::EXIT_USAGE, cli::CODE_USAGE, path);
        usage(
            &["read", "b.xlsx", "--kind", "workbook", "--sheet", "sheet:A"],
            "--kind",
        );
        usage(
            &["read", "b.xlsx", "--sheet", "sheet:A", "--group"],
            "--group",
        );
        usage(&["read", "b.xlsx", "--view", "values"], "--view");
        usage(&["read", "b.xlsx", "--limit", "x"], "--limit");
        usage(&["read", "b.xlsx", "--detail", "styles"], "--detail");
        usage(
            &["read", "b.xlsx", "--kind", "comments", "--view", "cells"],
            "--view",
        );
        usage(&["create"], "-o");
        for limit in ["", "+1", "-1", " 1", "2147483648", "99999999999999999999"] {
            usage(
                &["find", "b.xlsx", "q", &format!("--limit={limit}")],
                "--limit",
            );
        }
        refused(
            &["read", "b.xlsx", "--kind", "names", "--limit", "x"],
            cli::EXIT_USAGE,
            cli::CODE_USAGE,
            "--limit",
        );
    }

    #[test]
    fn plan_types_have_their_names() {
        for (op, want) in [
            ("cell.set", "value, required"),
            ("range.set", "rows of values, required"),
            ("row.insert", "before|after, required"),
            ("name.add", "workbook|sheet:Name, optional"),
            ("text.replace", "address, required"),
        ] {
            let text = op_help(op).unwrap();
            assert!(text.contains(want), "{op}: {text}");
        }
        assert_eq!(op_help("not.an.op"), None);
        let listing = ops_help();
        for d in xlsx_ops::ops() {
            assert!(listing.contains(&d.name));
        }
    }
}
