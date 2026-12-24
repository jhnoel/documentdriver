use crate::*;
use std::io::Write;
use std::rc::Rc;

/// A command's handler.
type Run = fn(&cli::Parsed, &mut dyn Write) -> gostd::Result<()>;

/// A help topic's text.
type Topic = fn() -> String;

/// App returns the vsdx application, released as version.
pub fn app(version: &str) -> Rc<cli::App> {
    let handlers: [(&str, Run); 7] = [
        ("read", run_read),
        ("find", run_find),
        ("xml", run_xml),
        ("media", run_media),
        ("apply", run_apply),
        ("create", run_create),
        ("render", run_render),
    ];
    let topics: [(&str, Topic); 3] = [
        ("ops", ops_help),
        ("html", html_help),
        ("fonts", fonts_help),
    ];
    Rc::new(cli::App {
        tool: "vsdx".into(),
        alias: "visio",
        instead: crate::instead::instead(),
        version: version.into(),
        summary: "vsdx reads, edits and creates Visio drawings: pages, shapes, connectors, groups, shape data and their text.".into(),
        guide: crate::guide::GUIDE,
        commands: vec![
            read_command(),
            find_command(),
            xml_command(),
            media_command(),
            apply_command(),
            create_command(),
            render_command(),
        ],
        topics: topics.map(|(name, f)| (name.to_string(), Rc::new(f) as Rc<dyn Fn() -> String>)).into(),
        topic: Some(Rc::new(op_help)),
        ops: Some(vsdx_ops::op_names),
        aliases: vsdx_ops::ALIASES,
        no_ops: vsdx_ops::NO_OPS,
        op_docs: Some(crate::op_docs),
        settings: Some(settings),
        handlers: handlers.map(|(name, f)| (name.to_string(), Rc::new(f) as cli::Handler)).into(),
        ..Default::default()
    })
}

/// The fields of a vsdx plan besides those every plan has.
pub fn settings() -> Vec<cli::FieldDoc> {
    cli::units_setting("in")
}
