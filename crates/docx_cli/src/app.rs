use crate::*;
use std::rc::Rc;

/// options are the read options the CLI runs with: equations as LaTeX.
pub(crate) fn options() -> docx_read::Options {
    docx_read::Options {
        equation: Some(Rc::new(|n: ooxml_tree::Node| docx_math::omml_to_la_te_x(n))),
        ..Default::default()
    }
}

/// with_options is the handler of a command that reads with the CLI's
/// read options.
fn with_options(
    run: fn(&cli::Parsed, &mut dyn std::io::Write, &docx_read::Options) -> gostd::Result<()>,
) -> cli::Handler {
    let opt = options();
    Rc::new(move |p, w| run(p, w, &opt))
}

/// App returns the docx application, released as version.
pub fn app(version: &str) -> Rc<cli::App> {
    let handlers: [(&str, cli::Handler); 7] = [
        ("read", with_options(run_read)),
        ("find", with_options(run_find)),
        ("apply", with_options(run_apply)),
        ("diff", with_options(run_diff)),
        ("validate", Rc::new(run_validate)),
        ("xml", Rc::new(run_xml)),
        ("create", Rc::new(run_create)),
    ];
    let mut topics = std::collections::BTreeMap::<String, Rc<dyn Fn() -> String>>::new();
    topics.insert("ops".into(), Rc::new(ops_help));
    topics.insert("html".into(), Rc::new(html_help));
    topics.insert("schema".into(), Rc::new(schema_help));
    Rc::new(cli::App {
        tool: "docx".into(),
        alias: "word",
        instead: crate::instead::instead(),
        version: version.into(),
        summary: "docx reads and edits Word documents: text, tables, sections, comments,\ntracked changes and equations. It leaves everything it did not target untouched.".into(),
        guide: crate::guide::GUIDE,
        commands: vec![read_command(), find_command(), apply_command(), diff_command(), validate_command(), xml_command(), create_command()],
        handlers: handlers.into_iter().map(|(name, h)| (name.to_string(), h)).collect(),
        topics,
        topic: Some(Rc::new(op_help)),
        ops: Some(docx_ops::op_names),
        aliases: docx_ops::ALIASES,
        no_ops: docx_ops::NO_OPS,
        op_docs: Some(crate::op_docs),
        settings: Some(crate::settings),
        ..Default::default()
    })
}

/// schemaHelp is `docx help schema`: the plan JSON Schema
/// (docs/docx-plan.schema.json, generated from the operation table).
pub(crate) fn schema_help() -> String {
    docs::DOCX_PLAN_SCHEMA.into()
}
