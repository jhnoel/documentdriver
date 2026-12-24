//! Rules of the architecture that the source of the shipping crates keeps
//! (AGENTS.md). What broke a rule when it was written is listed beside it;
//! a list only gets shorter.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FORMATS: [&str; 4] = ["docx", "pptx", "vsdx", "xlsx"];

/// The crates that do not ship: tests, comparisons and generators.
const DEV: [&str; 8] = [
    "difffuzz",
    "fuzz",
    "laws",
    "parity",
    "pptx_coverage",
    "release",
    "schemagen",
    "sdkgen",
];

/// The directory of the crates.
fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The names of the crates.
fn crates() -> Vec<String> {
    let entries = std::fs::read_dir(crates_dir()).unwrap().map(|e| e.unwrap());
    let entries = entries.filter(|e| e.path().join("Cargo.toml").is_file());
    let mut names: Vec<String> = entries
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(names.len() > 50, "{names:?}");
    names
}

/// The format a crate is a part of.
fn format_of(name: &str) -> Option<&str> {
    let first = name.split('_').next()?;
    FORMATS.contains(&first).then_some(first)
}

/// What the crate depends on outside its tests.
fn dependencies(name: &str) -> Vec<String> {
    let toml = std::fs::read_to_string(crates_dir().join(name).join("Cargo.toml")).unwrap();
    let mut out = Vec::new();
    let mut inside = false;
    for line in toml.lines() {
        if line.starts_with('[') {
            inside = line.ends_with("dependencies]") && !line.ends_with("dev-dependencies]");
        } else if inside && let Some((dep, _)) = line.split_once('=') {
            let dep = dep.trim();
            out.push(dep.strip_suffix(".workspace").unwrap_or(dep).to_string());
        }
    }
    out
}

/// A file's source, and its lines that ship: no tests, no comments but doc
/// comments.
struct Source {
    krate: String,
    /// The path below crates/.
    path: String,
    /// Each line with its number from 1.
    lines: Vec<(usize, String)>,
}

/// The indentation of a line.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The lines of text without the items marked cfg(test), and the names of
/// the modules so marked that are files of their own. rustfmt, which every
/// file has passed, closes an item at the indentation it starts with.
fn shipping_lines(text: &str) -> (Vec<(usize, String)>, Vec<String>) {
    let (mut out, mut modules) = (Vec::new(), Vec::new());
    let mut lines = text.lines().enumerate();
    while let Some((n, line)) = lines.next() {
        if line.trim() != "#[cfg(test)]" {
            out.push((n + 1, line.to_string()));
            continue;
        }
        let depth = indent(line);
        for (_, line) in lines.by_ref() {
            if indent(line) != depth || line.trim_start().starts_with(['#', '/']) {
                continue;
            }
            let item = line.trim();
            if let Some(name) = item.strip_suffix(';') {
                let name = name.rsplit(' ').next().unwrap_or_default();
                modules.push(name.to_string());
            }
            if item.ends_with(';') || item.ends_with('}') {
                break;
            }
        }
    }
    (out, modules)
}

/// The Rust files below dir, except the directories named tests.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The sources of the crates that ship.
fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    for krate in crates().iter().filter(|c| !DEV.contains(&c.as_str())) {
        let src = crates_dir().join(krate).join("src");
        let mut paths = Vec::new();
        files(&src, &mut paths);
        paths.sort();
        let mut tests = BTreeSet::new();
        let mut found = Vec::new();
        for path in paths {
            let text = std::fs::read_to_string(&path).unwrap();
            let (lines, modules) = shipping_lines(&text);
            // A module marked in a file is a file, or a directory, beside it
            // or below its name.
            let beside = path.parent().unwrap().to_path_buf();
            for dir in [beside, path.with_extension("")] {
                for m in &modules {
                    tests.insert(dir.join(format!("{m}.rs")));
                    tests.insert(dir.join(m));
                }
            }
            found.push((path, lines));
        }
        for (path, lines) in found {
            if tests.iter().any(|t| path.starts_with(t)) {
                continue;
            }
            let below = path.strip_prefix(&src).unwrap();
            let path = Path::new(krate).join("src").join(below);
            out.push(Source {
                krate: krate.clone(),
                path: path.to_string_lossy().replace('\\', "/"),
                lines,
            });
        }
    }
    assert!(out.len() > 500, "{} files", out.len());
    out
}

/// Fails when a line that is code has one of words in a crate that is not
/// one of homes, unless its file is listed, with the reason. A listed file
/// that no longer has one is a fault too: the list gets shorter.
fn only_in(rule: &str, words: &[&str], homes: &[&str], listed: &[(&str, &str)]) {
    let mut faults = Vec::new();
    let mut left: BTreeSet<&str> = listed.iter().map(|(path, _)| *path).collect();
    assert!(listed.iter().all(|(_, why)| !why.is_empty()));
    for s in sources() {
        if homes.contains(&s.krate.as_str()) {
            continue;
        }
        for (n, line) in &s.lines {
            if line.trim_start().starts_with("//") || !words.iter().any(|w| line.contains(w)) {
                continue;
            }
            if listed.iter().any(|(path, _)| *path == s.path) {
                left.remove(s.path.as_str());
            } else {
                faults.push(format!("crates/{}:{n}: {}", s.path, line.trim()));
            }
        }
    }
    faults.extend(
        left.iter()
            .map(|p| format!("crates/{p}: nothing left, unlist it")),
    );
    assert!(faults.is_empty(), "{rule}\n{}", faults.join("\n"));
}

#[test]
fn tests_are_told_from_code() {
    let text = "a\n#[cfg(test)]\nmod x_test;\nb\n#[cfg(test)]\n#[path = \"y\"]\nmod t {\n    c\n}\nd\n    #[cfg(test)]\n    fn e() {\n        f\n    }\n    g\n";
    let (lines, modules) = shipping_lines(text);
    let lines: Vec<&str> = lines.iter().map(|(_, l)| l.trim()).collect();
    assert_eq!(lines, ["a", "b", "d", "g"]);
    assert_eq!(modules, ["x_test"]);
}

/// A format's crates depend on its own and on the shared ones, the shared
/// ones on no format, and nothing that ships on a crate that does not. The
/// program takes one crate of each format, its commands.
#[test]
fn crates_keep_their_layers() {
    let mut faults = Vec::new();
    for name in crates() {
        if DEV.contains(&name.as_str()) {
            continue;
        }
        for dep in dependencies(&name) {
            let other = format_of(&dep);
            let allowed = other.is_none()
                || other == format_of(&name)
                || (name == "documentdriver" && dep.ends_with("_cli"));
            if !allowed || DEV.contains(&dep.as_str()) {
                faults.push(format!("{name} depends on {dep}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(dependencies("documentdriver").contains(&"docx_cli".to_string()));
}

#[test]
fn processes_start_in_soffice() {
    only_in(
        "a process is started only by the crate soffice",
        &["process::Command", "Command::new("],
        &["soffice"],
        &[],
    );
}

#[test]
fn the_clock_is_read_in_ids() {
    only_in(
        "the time comes from ids::Source; the wait for LibreOffice is in soffice",
        &["Instant::now", "SystemTime::now", "time::now("],
        &["gostd", "ids", "soffice"],
        &[],
    );
}

#[test]
fn random_bytes_come_from_ids() {
    let name = "the name of a temporary file";
    only_in(
        "random bytes come from ids::Source",
        &["rand::", "/dev/urandom", "RandomState"],
        &["gostd", "ids"],
        &[
            (
                "docx_apply/src/readhash.rs",
                "the key of a hash that is only compared within a run",
            ),
            ("opc/src/save.rs", name),
            ("render/src/render.rs", name),
            ("xlsx_apply/src/recalc.rs", name),
            ("xlsx_create/src/create.rs", name),
            ("xlsx_recalc/src/soffice_.rs", name),
        ],
    );
}

#[test]
fn types_come_from_ctypes() {
    only_in(
        "content and relationship types are constants of ooxml_ctypes",
        &[
            "application/vnd.openxmlformats",
            "application/vnd.ms-",
            "/officeDocument/2006/relationships/",
            "schemas.microsoft.com/visio/2010/relationships/",
        ],
        &["ooxml_ctypes"],
        &[
            (
                "docx_integrity/src/names.rs",
                "a prefix, and a type that no Office-authored file in the corpora has",
            ),
            (
                "vsdx_create/src/template.rs",
                "whole parts of the empty drawing, written as text",
            ),
        ],
    );
}

/// Why pptx writes JSON itself.
const PPTX_JSON: &str = "read shows an object's fields in its own order, as they come";

#[test]
fn json_is_written_through_cli() {
    only_in(
        "JSON is written by cli::marshal and cli::write_json",
        &[
            "json::marshal",
            "json::to_string",
            "json::to_vec",
            "json::Encoder::new",
        ],
        &["cli", "gostd"],
        &[
            (
                "pptx_apply/src/apply.rs",
                "an address alone, for --changed ids",
            ),
            ("pptx_show/src/show.rs", PPTX_JSON),
            ("pptx_view/src/json.rs", PPTX_JSON),
        ],
    );
}

/// Whether a line starts a function.
fn starts_fn(line: &str) -> bool {
    let mut rest = line.trim_start();
    for word in ["pub(crate) ", "pub(super) ", "pub ", "const "] {
        rest = rest.strip_prefix(word).unwrap_or(rest);
    }
    rest.starts_with("fn ")
}

/// The functions of a file that have no doc comment. The methods of a
/// trait's implementation have the trait's.
fn undocumented(s: &Source) -> Vec<usize> {
    let mut out = Vec::new();
    let mut implementing: Option<usize> = None;
    let mut documented = false;
    for (n, line) in &s.lines {
        let text = line.trim();
        if let Some(depth) = implementing {
            if indent(line) == depth && text == "}" {
                implementing = None;
            }
            continue;
        }
        if text.starts_with("impl") && text.contains(" for ") && !text.ends_with('}') {
            implementing = Some(indent(line));
        } else if starts_fn(line) && !documented {
            out.push(*n);
        }
        // An attribute may stand between the two, on several lines.
        documented = text.starts_with("///")
            || (documented
                && (text.starts_with("#[") || text == ")]" || !text.ends_with(['}', ';', '{'])));
    }
    out
}

/// How many functions of a crate have no doc comment.
const UNDOCUMENTED: &[(&str, usize)] = &[
    ("docx_apply", 1),
    ("docx_edit", 6),
    ("docx_html", 2),
    ("docx_integrity", 4),
    ("docx_ops", 37),
    ("godrive", 7),
    ("gostd", 154),
    ("ooxml_edit", 5),
    ("pptx_derive", 3),
    ("pptx_ops", 2),
    ("pptx_ops_edit", 3),
    ("pptx_ops_prop", 2),
    ("pptx_ops_text", 3),
    ("vsdx_edit", 10),
    ("vsdx_ops", 2),
    ("xlsx_ops", 5),
    ("xlsx_sheet", 19),
];

/// Every function has a doc comment that says what it does. The numbers of
/// those that have none only fall.
#[test]
fn functions_say_what_they_do() {
    let mut now: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in sources() {
        let lines = undocumented(&s);
        let at = lines.iter().map(|n| format!("crates/{}:{n}", s.path));
        now.entry(s.krate.clone()).or_default().extend(at);
    }
    let mut faults = Vec::new();
    for (krate, places) in &now {
        let listed = UNDOCUMENTED.iter().find(|(c, _)| c == krate);
        let listed = listed.map_or(0, |(_, n)| *n);
        if places.len() > listed {
            faults.push(format!(
                "{krate}: {} functions without a doc comment, {listed} listed; among:\n  {}",
                places.len(),
                places.join("\n  ")
            ));
        } else if places.len() < listed {
            faults.push(format!(
                "{krate}: list {} instead of {listed}",
                places.len()
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
