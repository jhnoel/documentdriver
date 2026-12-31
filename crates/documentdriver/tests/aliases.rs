//! Every alias of every format does what its standard name does, and so
//! does every name in another spelling: the same result or the same errors,
//! which name the standard form only.
use cli::{Alias, FieldDoc, Of, OpDoc};
use std::path::PathBuf;
use std::rc::Rc;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata");

/// A format: its command line, operations, aliases and a document.
struct Format {
    name: &'static str,
    app: Rc<cli::App>,
    ops: Vec<OpDoc>,
    file: PathBuf,
}

/// The formats with their documents in a directory removed at the end.
struct Formats(PathBuf, Vec<Format>);

impl Formats {
    fn new(name: &str) -> Formats {
        let dir = std::env::temp_dir().join(format!("aliases-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(format!("{DATA}/soffice/diagram.pptx"), dir.join("in.pptx")).unwrap();
        std::fs::write(dir.join("new.html"), "<p>One</p><p>Two</p>").unwrap();
        let formats = [
            ("docx", docx_cli::app(""), docx_cli::op_docs()),
            ("pptx", pptx_cli::app(""), pptx_cli::op_docs()),
            ("vsdx", vsdx_cli::app(""), vsdx_cli::op_docs()),
            ("xlsx", xlsx_cli::app(""), xlsx_cli::op_docs()),
        ];
        let formats = formats.map(|(name, app, ops)| {
            let file = dir.join(format!("in.{name}"));
            Format {
                name,
                app,
                ops,
                file,
            }
        });
        let formats = Formats(dir, formats.into());
        for f in formats.1.iter().filter(|f| f.name != "pptx") {
            let html = formats.0.join("new.html").display().to_string();
            let out = f.file.display().to_string();
            let args = match f.name {
                "docx" => vec!["create", "--html", &html, "-o", &out],
                _ => vec!["create", "--empty", "-o", &out],
            };
            assert_eq!(run(f, &args).0, 0, "{}", f.name);
        }
        formats
    }

    /// What a dry run of the operation op of f gives, without places in the
    /// plan's text.
    fn apply(&self, f: &Format, op: &str) -> (i64, String, String) {
        let plan = self.0.join("plan.json");
        let mode = match f.name {
            "docx" => r#""change_mode":"direct","author":"A","#,
            _ => "",
        };
        std::fs::write(&plan, format!(r#"{{{mode}"ops":[{op}]}}"#)).unwrap();
        let (file, plan) = (f.file.display().to_string(), plan.display().to_string());
        let args = ["apply", &file, &plan, "--dry-run", "--seed", "1"];
        let (code, out, mut err) = run(f, &args);
        while let Some((before, rest)) = err.split_once(r#","span":{"#) {
            err = format!("{before}{}", rest.split_once('}').unwrap().1);
        }
        (code, out, err)
    }
}

impl Drop for Formats {
    fn drop(&mut self) {
        // What is left is in the temporary directory.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs a command line of the format.
fn run(f: &Format, args: &[&str]) -> (i64, String, String) {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = f.app.run(&args, &mut out, &mut err);
    let text = |b| String::from_utf8(b).unwrap();
    (code, text(out), text(err))
}

/// The example of an operation of f, or one with its required fields.
fn example(f: &Format, op: &str) -> String {
    let doc = f.ops.iter().find(|d| d.name == op);
    let doc = doc.unwrap_or_else(|| panic!("{}: no operation {op}", f.name));
    match doc.example.as_str() {
        "" => format!(r#"{{"op": "{op}"}}"#),
        example => example.to_string(),
    }
}

/// name in camel case.
fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let mut out = words.next().unwrap_or("").to_string();
    for w in words {
        out += &w[..1].to_uppercase();
        out += &w[1..];
    }
    out
}

/// The own names of the fields that hold f, and of f.
fn path(f: &FieldDoc) -> Vec<&str> {
    f.name.split('.').collect()
}

/// An operation op whose field, one level or more down, is named name.
fn holding(op: &str, field: &FieldDoc, name: &str) -> String {
    let value = match field.enum_.first() {
        Some(v) if field.type_.starts_with("list of ") => format!(r#"["{v}"]"#),
        Some(v) => format!(r#""{v}""#),
        None => "1".into(),
    };
    let mut path = path(field);
    path.pop();
    let mut json = format!(r#"{{"{name}":{value}}}"#);
    for holder in path.iter().rev() {
        json = match holder.strip_suffix("[]") {
            Some(list) => format!(r#"{{"{list}":[{json}]}}"#),
            None => format!(r#"{{"{holder}":{json}}}"#),
        };
    }
    format!(r#"{{"op":"{op}",{}"#, &json[1..])
}

/// All fields, those of objects included.
fn all(fields: &[FieldDoc]) -> Vec<&FieldDoc> {
    let mut out = Vec::new();
    for f in fields {
        out.push(f);
        out.extend(all(&f.fields));
    }
    out
}

#[test]
fn rows_do_what_their_standard_does() {
    let formats = Formats::new("rows");
    for f in &formats.1 {
        for a in f.app.aliases {
            let what = format!("{} {a:?}", f.name);
            assert!(!a.from.is_empty(), "{what}");
            match a.of {
                Of::Operation => {
                    let standard = example(f, a.standard);
                    let named = |op| format!(r#""op": "{op}""#);
                    let other = standard.replacen(&named(a.standard), &named(a.name), 1);
                    assert_ne!(standard, other, "{what}");
                    assert_eq!(
                        formats.apply(f, &other),
                        formats.apply(f, &standard),
                        "{what}"
                    );
                    let [x, y] = [a.name, a.standard].map(|op| run(f, &["help", op]));
                    assert_eq!((x.0, &x), (0, &y), "{what}");
                    assert!(f.ops.iter().all(|d| d.name != a.name), "{what}");
                }
                Of::Field | Of::Value => check_field(&formats, f, a, &what),
                Of::Flag => check_flag(f, a, &what),
                // Each form has its case in tests/forms.rs.
                Of::Address => {}
                Of::Command => {
                    let file = f.file.display().to_string();
                    let [x, y] = [a.name, a.standard].map(|c| run(f, &[c, &file]));
                    assert_eq!(x, y, "{what}");
                }
            }
        }
    }
}

/// A row for a field, or for a value of one.
fn check_field(formats: &Formats, f: &Format, a: &Alias, what: &str) {
    let mut found = 0;
    for op in &f.ops {
        for field in all(&op.fields) {
            let path = path(field);
            let own = path.last().unwrap().trim_end_matches("[]");
            let holder = path.iter().rev().nth(1).map_or(op.name.as_str(), |h| h);
            let holder = holder.trim_end_matches("[]");
            let (other, standard) = match a.of {
                Of::Field if own == a.standard && (a.within.is_empty() || a.within == holder) => (
                    holding(&op.name, field, a.name),
                    holding(&op.name, field, own),
                ),
                Of::Value
                    if own == a.within
                        && (a.op.is_empty() || a.op == op.name)
                        && field.values().any(|v| v == a.standard) =>
                {
                    let [other, standard] = [a.name, a.standard].map(|v| {
                        let one = FieldDoc {
                            enum_: vec![v.into()],
                            ..field.clone()
                        };
                        holding(&op.name, &one, own)
                    });
                    (other, standard)
                }
                _ => continue,
            };
            found += 1;
            assert_eq!(
                formats.apply(f, &other),
                formats.apply(f, &standard),
                "{what}: {other}"
            );
        }
    }
    assert!(
        found > 0 || a.within == "plan" || a.within.starts_with("--"),
        "{what}: no such field"
    );
}

/// A row for a flag.
fn check_flag(f: &Format, a: &Alias, what: &str) {
    let file = f.file.display().to_string();
    let (name, value) = a.standard.split_once('=').unwrap_or((a.standard, ""));
    let c = f.app.commands.iter().find(|c| c.name == a.within);
    let flag = c.and_then(|c| c.flags.iter().find(|x| x.name == name));
    let flag = flag.unwrap_or_else(|| panic!("{what}: no such flag"));
    let (other, standard) = (format!("--{}", a.name), format!("--{name}"));
    let mut args = vec![a.within, &file];
    if a.within == "find" {
        args.push("One");
    }
    let (mut x, mut y) = (args.clone(), args);
    x.push(&other);
    y.push(&standard);
    if !value.is_empty() {
        y.push(value);
    } else if !flag.value.is_empty() {
        let value = flag.enum_.first().map_or("1", String::as_str);
        x.push(value);
        y.push(value);
    }
    assert_eq!(run(f, &x), run(f, &y), "{what}");
}

/// Every operation, field and enumerated value may be written in camel case
/// or with hyphens.
#[test]
fn other_spellings() {
    let formats = Formats::new("spellings");
    for f in &formats.1 {
        for op in &f.ops {
            let standard = example(f, &op.name);
            let named = |op: &str| format!(r#""op": "{op}""#);
            for name in [
                camel(&op.name),
                op.name.replace('_', "-"),
                op.name.to_uppercase(),
            ] {
                let other = standard.replacen(&named(&op.name), &named(&name), 1);
                assert_eq!(
                    formats.apply(f, &other),
                    formats.apply(f, &standard),
                    "{other}"
                );
            }
            for field in all(&op.fields) {
                let path = path(field);
                let own = path.last().unwrap();
                let standard = holding(&op.name, field, own);
                let want = formats.apply(f, &standard);
                assert!(
                    !want.2.contains(&format!("unknown field \"{own}\"")),
                    "{standard}: {want:?}"
                );
                for name in [camel(own), own.replace('_', "-")] {
                    if name != *own {
                        let other = holding(&op.name, field, &name);
                        assert_eq!(formats.apply(f, &other), want, "{} {other}", f.name);
                    }
                }
                for value in field.enum_.iter().filter(|v| v.contains('_')) {
                    let [x, y] = [camel(value), value.clone()].map(|v| {
                        let one = FieldDoc {
                            enum_: vec![v],
                            ..field.clone()
                        };
                        formats.apply(f, &holding(&op.name, &one, own))
                    });
                    assert_eq!(x, y, "{} {} {}", f.name, op.name, value);
                }
            }
        }
        for c in f
            .app
            .commands
            .iter()
            .filter(|c| c.name == "read" || c.name == "find")
        {
            let file = f.file.display().to_string();
            for flag in c.flags.iter().filter(|x| x.name.contains('-')) {
                let [x, y] = [flag.name.replace('-', "_"), flag.name.clone()]
                    .map(|n| run(f, &[&c.name, &file, "One", &format!("--{n}")]));
                assert_eq!(x, y, "{} {}", f.name, flag.name);
            }
        }
    }
}

/// help aliases lists every row, and no other page shows one.
#[test]
fn aliases_are_listed_once() {
    let formats = Formats::new("listed");
    for f in &formats.1 {
        let (code, list, _) = run(f, &["help", "aliases"]);
        assert_eq!(code, 0);
        for a in f.app.aliases {
            assert!(list.contains(a.name) && list.contains(a.standard.split('=').next().unwrap()));
        }
        let ops = run(f, &["help", "ops"]).1;
        for a in f.app.aliases.iter().filter(|a| a.of == Of::Operation) {
            assert!(
                !ops.lines().any(|l| l.split(' ').next() == Some(a.name)),
                "{}",
                a.name
            );
        }
    }
}
