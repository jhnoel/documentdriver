//! What a format's help tells a new user to do works: its examples apply as
//! they are printed, its table names operations and commands there are, and
//! its skill (skills/) is the same text.
use std::path::Path;
use std::process::Command;

/// The program's output for args, run in dir, with its exit code.
fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_documentdriver"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let text = if out.status.success() {
        out.stdout
    } else {
        out.stderr
    };
    (out.status.code().unwrap(), String::from_utf8(text).unwrap())
}

/// The lines of help between the one that starts with from and the next
/// empty one.
fn section<'a>(help: &'a str, from: &str) -> Vec<&'a str> {
    let lines = help.lines().skip_while(|l| !l.starts_with(from)).skip(1);
    lines.take_while(|l| !l.is_empty()).collect()
}

/// The examples of a help text: the commands of each, and what is in its
/// plan.json or body.html.
fn examples(help: &str) -> Vec<(Vec<String>, String)> {
    let mut out = Vec::new();
    for example in help.split("\nExample: ").skip(1) {
        let (commands, rest) = example.split_once("with this ").unwrap();
        let (_, rest) = rest.split_once(":\n").unwrap();
        let commands = commands.lines().skip(1).map(|l| l.trim().to_string());
        let plan = rest.split("\n\n").next().unwrap();
        out.push((commands.collect(), plan.to_string()));
    }
    out
}

/// Writes in.<format> into dir: a document the examples fit.
fn input(format: &str, dir: &Path, first: &str) {
    match format {
        "docx" => {
            let html = "<p>Payment is due within 30 days.</p>";
            std::fs::write(dir.join("in.html"), html).unwrap();
            let (code, out) = run(
                dir,
                &["docx", "create", "--html", "in.html", "-o", "in.docx"],
            );
            assert_eq!(code, 0, "{out}");
        }
        "pptx" => {
            let deck = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../testdata/soffice/diagram.pptx"
            );
            std::fs::copy(deck, dir.join("in.pptx")).unwrap();
        }
        // The first example of these makes what the second changes.
        _ => {
            std::fs::write(dir.join("first.json"), first).unwrap();
            let name = format!("in.{format}");
            let (code, out) = run(dir, &[format, "create", "first.json", "-o", &name]);
            assert_eq!(code, 0, "{out}");
        }
    }
}

#[test]
fn guides_work() {
    for format in ["docx", "pptx", "vsdx", "xlsx"] {
        let dir = std::env::temp_dir().join(format!("guide-{format}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (code, help) = run(&dir, &[format, "help"]);
        assert_eq!(code, 0, "{help}");
        assert!(help.split_whitespace().count() < 1500, "{format}");

        let skill = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        let skill = std::fs::read_to_string(skill.join(format!("{format}/SKILL.md"))).unwrap();
        let (_, body) = skill.split_once("\n---\n\n").unwrap();
        assert_eq!(body, help, "{format}: run cargo run -p sdkgen");

        let tasks = section(&help, "What was asked");
        assert!(tasks.len() >= 10, "{format}: {tasks:?}");
        for line in tasks {
            let names = line.trim().split_once("  ").unwrap().1;
            for name in names.split(", ") {
                let (code, out) = run(&dir, &[format, "help", name.trim()]);
                assert_eq!(code, 0, "{line}: {out}");
            }
        }

        let examples = examples(&help);
        let want = if ["docx", "pptx"].contains(&format) {
            3
        } else {
            2
        };
        assert_eq!(examples.len(), want, "{format}");
        input(format, &dir, &examples[0].1);
        let mut plans: Vec<String> = examples.iter().map(|e| e.1.clone()).collect();
        if format == "docx" {
            // The one address that is another in every document.
            let (_, found) = run(&dir, &["docx", "find", "in.docx", "30 days"]);
            let id = found
                .split("\"at\":\"")
                .nth(1)
                .or(found.split("\"id\":\"").nth(1));
            let id = &id.unwrap_or_else(|| panic!("{found}"))[..8];
            plans = plans.iter().map(|p| p.replace("0A1B2C3D", id)).collect();
        }
        for ((commands, _), plan) in examples.iter().zip(&plans) {
            let html = commands[0].contains("body.html");
            let file = if html { "body.html" } else { "plan.json" };
            std::fs::write(dir.join(file), plan).unwrap();
            for command in commands {
                let args: Vec<String> = command
                    .split('"')
                    .enumerate()
                    .flat_map(|(i, part)| match i % 2 {
                        1 => vec![part.to_string()],
                        _ => part.split_whitespace().map(String::from).collect(),
                    })
                    .collect();
                assert_eq!(args[0], "documentdriver", "{command}");
                if args[2] == "render" {
                    continue; // It may need LibreOffice.
                }
                let args: Vec<&str> = args[1..].iter().map(String::as_str).collect();
                let (code, out) = run(&dir, &args);
                assert_eq!(code, 0, "{command}: {out}\n{plan}");
                if ["apply", "create"].contains(&args[1]) && format != "xlsx" {
                    assert!(
                        out.replace(' ', "").contains("\"hazards\":[]"),
                        "{command}: {out}"
                    );
                }
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Each operation's page starts with an example that a plan takes: what is
/// refused is only what the example's addresses name, which the file lacks.
#[test]
fn examples_are_operations() {
    let author = r#""change_mode": "direct", "author": "Ann", "#;
    for (format, settings, examples, ops) in [
        ("docx", author, docs::DOCX_EXAMPLES, docx_cli::op_docs()),
        ("pptx", "", docs::PPTX_EXAMPLES, pptx_cli::op_docs()),
        ("vsdx", "", docs::VSDX_EXAMPLES, vsdx_cli::op_docs()),
        (
            "xlsx",
            r#""author":"Ann","#,
            docs::XLSX_EXAMPLES,
            xlsx_cli::op_docs(),
        ),
    ] {
        let dir = std::env::temp_dir().join(format!("examples-{format}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        input(
            format,
            &dir,
            r#"{"ops": [{"op": "document.set_properties", "title": "T"}]}"#,
        );
        assert_eq!(examples.lines().count(), ops.len(), "{format}");
        for op in ops {
            let page = cli::op_help(&op);
            let shown = format!("\n\nexample:\n  {}\n", op.example);
            assert!(!op.example.is_empty() && page.contains(&shown), "{page}");
            let plan = format!("{{{settings}\"ops\": [{}]}}", op.example);
            std::fs::write(dir.join("plan.json"), plan).unwrap();
            let file = format!("in.{format}");
            let (code, out) = run(&dir, &[format, "apply", "--dry-run", &file, "plan.json"]);
            let refused = out.matches("\"code\":").count();
            let missing = out.matches("\"code\":\"not_found\"").count();
            assert!(code == 0 || refused == missing, "{}: {out}", op.name);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Reports in lost the paths under fields that page does not name: a path has
/// a line of its own, or stands under one that refers to another's fields.
fn unnamed(page: &str, fields: &[cli::FieldDoc], lost: &mut Vec<String>) {
    for f in fields {
        let line = page
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("{} ", f.name)));
        let Some(line) = line else {
            lost.push(f.name.clone());
            continue;
        };
        match line.rsplit_once(" Its fields are those of ") {
            None => unnamed(page, &f.fields, lost),
            Some((_, same)) => {
                let same = same.trim_end_matches('.');
                for sub in &f.fields {
                    let there = format!("{same}{}", &sub.name[f.name.len()..]);
                    let sub = cli::FieldDoc {
                        name: there,
                        fields: Vec::new(),
                        ..sub.clone()
                    };
                    unnamed(page, &[sub], lost);
                }
            }
        }
    }
}

/// A page that prints a repeated block once still names every field of the
/// operation's table.
#[test]
fn pages_name_every_field() {
    let all = [
        docx_cli::op_docs(),
        pptx_cli::op_docs(),
        vsdx_cli::op_docs(),
        xlsx_cli::op_docs(),
    ];
    let mut shared = 0;
    for op in all.iter().flatten() {
        let (page, mut lost) = (cli::op_help(op), Vec::new());
        unnamed(&page, &op.fields, &mut lost);
        assert!(lost.is_empty(), "{}: {lost:?}", op.name);
        shared += page.matches(" Its fields are those of ").count();
    }
    assert!(shared > 10, "{shared} blocks are printed once");
}

/// A command that a format has not and another has is in the format's table
/// of what to use instead, and one the format has is not.
#[test]
fn every_missing_command_has_an_answer() {
    let apps = [
        docx_cli::app(""),
        pptx_cli::app(""),
        vsdx_cli::app(""),
        xlsx_cli::app(""),
    ];
    let shown = |c: &&cli::Command| !c.hidden && c.name != "debug";
    for a in &apps {
        for c in apps.iter().flat_map(|b| &b.commands).filter(shown) {
            let has = a.commands.iter().any(|own| own.name == c.name);
            let says = a.instead.iter().any(|(name, _)| *name == c.name);
            assert!(has != says, "{} {}: has {has}, says {says}", a.tool, c.name);
        }
    }
}
