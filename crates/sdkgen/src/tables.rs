//! The facts both packages are generated from.
use std::rc::Rc;

/// One format of the program.
pub struct Format {
    /// The format's name on the command line ("docx").
    pub name: &'static str,
    /// The commands, their flags and the help topics.
    pub app: Rc<cli::App>,
    /// The operations `help ops` lists, with their fields.
    pub ops: Vec<cli::OpDoc>,
    /// The plan's top-level fields besides ops, base and contract, in the
    /// order a plan builder takes them.
    pub settings: Vec<cli::FieldDoc>,
}

/// Returns the four formats, sorted by name.
pub fn formats() -> Vec<Format> {
    vec![
        Format {
            name: "docx",
            app: docx_cli::app(""),
            ops: docx_cli::op_docs(),
            settings: docx_settings(),
        },
        Format {
            name: "pptx",
            app: pptx_cli::app(""),
            ops: pptx_cli::op_docs(),
            settings: units_setting("emu"),
        },
        Format {
            name: "vsdx",
            app: vsdx_cli::app(""),
            ops: vsdx_cli::op_docs(),
            settings: units_setting("in"),
        },
        Format {
            name: "xlsx",
            app: xlsx_cli::app(""),
            ops: xlsx_cli::op_docs(),
            settings: xlsx_settings(),
        },
    ]
}

/// The settings of a docx plan, which no table of the program lists.
fn docx_settings() -> Vec<cli::FieldDoc> {
    let mut fields = cli::field_docs(&docx_ops::StyleDefinition::default(), None);
    for f in &mut fields {
        f.name = format!("styles[].{}", f.name);
    }
    vec![
        cli::FieldDoc {
            name: "change_mode".into(),
            type_: "string".into(),
            required: true,
            enum_: vec!["track".into(), "direct".into()],
            doc: "track records revisions; direct changes the document without them.".into(),
            ..Default::default()
        },
        cli::FieldDoc {
            name: "author".into(),
            type_: "string".into(),
            doc: "The name on tracked changes and comments; not empty. Needed when change_mode is track or the plan has a comment operation.".into(),
            ..Default::default()
        },
        cli::FieldDoc {
            name: "redline".into(),
            type_: "string".into(),
            default: "diff".into(),
            enum_: vec!["diff".into(), "exact".into()],
            doc: "How text.replace, text.revise, paragraph.replace, header.set and footer.set mark a tracked replacement: diff compares the old and the new text by word and marks only what differs, exact marks the whole old text deleted and the whole new text inserted. An operation's own redline overrides it. Refused in direct mode.".into(),
            ..Default::default()
        },
        cli::FieldDoc {
            name: "styles".into(),
            type_: "list of object".into(),
            doc: "New Word styles a direct plan defines before its operations.".into(),
            fields,
            ..Default::default()
        },
    ]
}

/// The settings of an xlsx plan.
fn xlsx_settings() -> Vec<cli::FieldDoc> {
    vec![cli::FieldDoc {
        name: "author".into(),
        type_: "string".into(),
        doc: "The name new comments are by; not empty. Needed when the plan has a comment.add."
            .into(),
        ..Default::default()
    }]
}

/// The units setting of a pptx or vsdx plan: pt, the default, or other.
fn units_setting(other: &str) -> Vec<cli::FieldDoc> {
    vec![cli::FieldDoc {
        name: "units".into(),
        type_: "string".into(),
        default: "pt".into(),
        enum_: vec!["pt".into(), other.into()],
        doc: "The unit of lengths in the plan and in its result.".into(),
        ..Default::default()
    }]
}

/// Returns the contract's error codes: the values of the CODE_ constants of
/// crates/cli/src/errors.rs, in source order.
pub fn error_codes() -> Vec<&'static str> {
    include_str!("../../cli/src/errors.rs")
        .lines()
        .filter_map(|l| l.strip_prefix("pub const CODE_")?.split('"').nth(1))
        .collect()
}

/// A JSON string.
fn string(s: &str) -> String {
    let mut b = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => b.extend(['\\', c]),
            '\n' => b += "\\n",
            c if c < ' ' => b += &format!("\\u{:04x}", c as u32),
            c => b.push(c),
        }
    }
    b + "\""
}

/// A JSON list of what one gives for each item.
fn list<T>(items: impl IntoIterator<Item = T>, one: impl Fn(T) -> String) -> String {
    format!(
        "[{}]",
        items.into_iter().map(one).collect::<Vec<_>>().join(",")
    )
}

/// A field and the fields of what it holds.
fn field(f: &cli::FieldDoc) -> String {
    format!(
        r#"{{"name":{},"type":{},"doc":{},"required":{},"default":{},"enum":{},"fields":{},"object":{},"forms":{}}}"#,
        string(&f.name),
        string(&f.type_),
        string(&f.doc),
        f.required,
        string(&f.default),
        list(&f.enum_, |e| string(e)),
        list(&f.fields, field),
        string(f.object),
        list(f.forms, |(needs, may)| {
            let names = |n: &[&str]| list(n, |n| string(n));
            format!(r#"{{"needs":{},"may":{}}}"#, names(needs), names(may))
        })
    )
}

/// The tables as JSON: all a generator in another language needs.
pub fn json(formats: &[Format]) -> String {
    let flag = |f: &cli::Flag| {
        format!(
            r#"{{"name":{},"value":{},"enum":{},"help":{},"hidden":{},"required":{}}}"#,
            string(&f.name),
            string(&f.value),
            list(&f.enum_, |e| string(e)),
            string(&f.help),
            f.hidden,
            f.required
        )
    };
    let one = |f: &Format| {
        let command = |c: &cli::Command| {
            format!(
                r#"{{"name":{},"summary":{},"help":{},"args":{},"optional":{},"json":{},"no_document":{},"flags":{}}}"#,
                string(&c.name),
                string(&c.summary),
                string(&c.help_text(f.name)),
                list(&c.args, |a| string(a)),
                list(&c.optional, |a| string(a)),
                c.json,
                c.no_document,
                list(&c.flags, flag)
            )
        };
        let op = |o: &cli::OpDoc| {
            format!(
                r#"{{"name":{},"help":{},"fields":{}}}"#,
                string(&o.name),
                string(&cli::op_help(o)),
                list(&o.fields, field)
            )
        };
        format!(
            r#"{{"name":{},"summary":{},"topics":{},"commands":{},"settings":{},"ops":{}}}"#,
            string(f.name),
            string(&f.app.summary),
            list(f.app.topics.keys(), |t| string(t)),
            list(f.app.commands.iter().filter(|c| !c.hidden), command),
            list(&f.settings, field),
            list(&f.ops, op)
        )
    };
    format!(
        r#"{{"contract":{},"error_codes":{},"formats":{}}}"#,
        cli::CONTRACT,
        list(error_codes(), string),
        list(formats, one)
    )
}
