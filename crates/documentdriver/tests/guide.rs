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

/// The examples of a help text: the commands and the plan of each.
fn examples(help: &str) -> Vec<(Vec<String>, String)> {
    let mut out = Vec::new();
    for example in help.split("\nExample: ").skip(1) {
        let (commands, rest) = example.split_once("with this plan.json:\n").unwrap();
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
            let (code, out) = run(dir, &["docx", "create", "in.html", "-o", "in.docx"]);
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
        let want = if format == "pptx" { 3 } else { 2 };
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
            std::fs::write(dir.join("plan.json"), plan).unwrap();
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
