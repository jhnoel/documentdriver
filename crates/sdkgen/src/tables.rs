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
            settings: docx_cli::settings(),
        },
        Format {
            name: "pptx",
            app: pptx_cli::app(""),
            ops: pptx_cli::op_docs(),
            settings: pptx_cli::settings(),
        },
        Format {
            name: "vsdx",
            app: vsdx_cli::app(""),
            ops: vsdx_cli::op_docs(),
            settings: vsdx_cli::settings(),
        },
        Format {
            name: "xlsx",
            app: xlsx_cli::app(""),
            ops: xlsx_cli::op_docs(),
            settings: xlsx_cli::settings(),
        },
    ]
}

/// The help topics of a format that the SDKs name: aliases are of the command
/// line too, and nothing names them.
pub fn topics(f: &Format) -> Vec<&str> {
    let mut names = f.app.topic_names();
    names.retain(|n| *n != "aliases");
    names
}

/// Returns the codes of errors, in the order of their reference.
pub fn error_codes() -> Vec<&'static str> {
    cli::ERROR_CODES.iter().map(|c| c.code).collect()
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
            list(topics(f), string),
            list(f.app.commands.iter().filter(|c| !c.hidden), command),
            list(&f.settings, field),
            list(&f.ops, op)
        )
    };
    format!(
        r#"{{"error_codes":{},"formats":{}}}"#,
        list(error_codes(), string),
        list(formats, one)
    )
}
