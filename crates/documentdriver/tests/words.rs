//! What the program and the SDKs say about themselves. The document that
//! says how the program behaves is one for its developers: no help, error,
//! result or SDK names it.
use std::path::{Path, PathBuf};

/// The word that is not said.
const WORD: &str = "contract";

/// An example's text that has the word for an agreement with a supplier.
const EXAMPLE: &str = "the contracts in use";

/// Whether text has the word.
fn says(text: &str) -> bool {
    text.to_ascii_lowercase()
        .replace(EXAMPLE, "")
        .contains(WORD)
}

/// The root of the repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files below dir whose names end as one of ends.
fn files(dir: &Path, ends: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "node_modules" && name != "tests" && name != "test" {
                out.extend(files(&path, ends));
            }
        } else if ends.iter().any(|e| name.ends_with(e)) {
            out.push(path);
        }
    }
    out
}

/// Runs a command line of the program and returns all it prints.
fn run(args: &[&str]) -> String {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_documentdriver"))
        .args(args)
        .output()
        .unwrap();
    [out.stdout, out.stderr]
        .map(|b| String::from_utf8(b).unwrap())
        .concat()
}

#[test]
fn help_does_not_name_it() {
    let mut pages = vec![vec!["help"], vec!["--version"], vec!["help", WORD]];
    let formats = [
        ("docx", docx_cli::app(""), docx_cli::op_docs()),
        ("pptx", pptx_cli::app(""), pptx_cli::op_docs()),
        ("vsdx", vsdx_cli::app(""), vsdx_cli::op_docs()),
        ("xlsx", xlsx_cli::app(""), xlsx_cli::op_docs()),
    ];
    for (name, app, ops) in &formats {
        pages.push(vec![name, "help"]);
        // The licences of the fonts are quoted as they are.
        let topics = app.topic_names().into_iter().filter(|t| *t != "fonts");
        let commands = app.commands.iter().map(|c| c.name.as_str());
        let ops = ops.iter().map(|o| o.name.as_str());
        pages.extend(
            topics
                .chain(commands)
                .chain(ops)
                .map(|t| vec![name, "help", t]),
        );
    }
    assert!(pages.len() > 150);
    for page in pages {
        let text = run(&page);
        let asked = page.last() == Some(&WORD);
        assert!(
            !says(&text.replace(&format!("\\\"{WORD}\\\""), "")),
            "{page:?}: {text}"
        );
        assert_eq!(asked, text.contains("no help for"), "{page:?}");
    }
}

/// Every message is a text in the source: none of the program's has the
/// word, but for the plan's field of that name, which is passed over. The
/// tools that replay cases and pack a release are no part of the program.
#[test]
fn messages_do_not_name_it() {
    let crates = root().join("crates");
    for path in files(&crates, &[".rs"]) {
        let name = path.strip_prefix(&crates).unwrap().display().to_string();
        let tool = name.starts_with("parity/") || name.starts_with("release/");
        if !name.contains("/src/") || name.ends_with("_test.rs") || tool {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let text = text.split("#[cfg(test)]").next().unwrap();
        for line in text.lines().map(str::trim) {
            let code = line.starts_with("//")
                || line == r#""contract" => {}"#
                || line.contains("contractplan")
                || line.contains("contract_code")
                || line.contains("WHETHER IN CONTRACT");
            assert!(code || !says(line), "{name}: {line}");
        }
    }
}

#[test]
fn sdks_do_not_name_it() {
    let sdks = [
        root().join("packaging/python/documentdriver"),
        root().join("packaging/js/documentdriver"),
    ];
    for path in sdks
        .iter()
        .flat_map(|d| files(d, &[".py", ".js", ".ts", ".md", ".json"]))
    {
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            assert!(!says(line), "{}: {line}", path.display());
        }
    }
}
