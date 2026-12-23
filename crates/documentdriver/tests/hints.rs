//! What an error of the command line says of the document it was about, or
//! of the word that was not known. The Go program has the same tests.
use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory with one document of each format, in.<format>, removed at
/// the end.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Files {
        let dir = std::env::temp_dir().join(format!("hints-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("in.html"), "<p>One</p>").unwrap();
        let files = Files(dir);
        for args in [
            "docx create in.html",
            "pptx create",
            "vsdx create",
            "xlsx create",
        ] {
            let (code, _, err) = files.run(&format!("{args} -o in.{}", &args[..4]));
            assert_eq!(code, 0, "{err}");
        }
        files
    }

    /// Runs a command line in the directory: its exit code and output.
    fn run(&self, line: &str) -> (i32, String, String) {
        run(&self.0, line)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        // What is left is in the temporary directory.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(dir: &Path, line: &str) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_documentdriver"))
        .args(line.split(' '))
        .current_dir(dir)
        .output()
        .unwrap();
    let text = |b| String::from_utf8(b).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

/// The hint of the one error, "" for none.
fn hint(err: &str) -> String {
    let rest = err.split_once("\"hint\":\"").map_or("", |(_, rest)| rest);
    let end = rest.replace("\\\"", "__").find('"').unwrap_or(0);
    rest[..end].replace("\\\"", "\"")
}

/// The hint of a command line that leaves out an argument, or a part of the
/// document that a flag needs: what the argument is, or the parts the file
/// has.
#[test]
fn hints_say_what_there_is() {
    let files = Files::new("there");
    let query = |f: &str| {
        format!("the query is the text to look for: `documentdriver {f} find <file> <text>`")
    };
    let objects = |f: &str, part: &str| {
        format!(
            "`documentdriver {f} read <file> <{part}N>` shows the address of each object of a {part}"
        )
    };
    for (line, want) in [
        ("docx find in.docx", query("docx")),
        ("pptx find in.pptx", query("pptx")),
        ("vsdx find in.vsdx", query("vsdx")),
        ("xlsx find in.xlsx", query("xlsx")),
        ("xlsx find", "run `documentdriver xlsx help find`".into()),
        ("pptx xml in.pptx", objects("pptx", "slide")),
        ("vsdx xml in.vsdx", objects("vsdx", "page")),
        ("vsdx media in.vsdx", objects("vsdx", "page")),
        (
            "pptx read in.pptx --detail full",
            "slides of the file: slide1".into(),
        ),
        (
            "pptx render in.pptx -o x.png",
            "slides of the file: slide1".into(),
        ),
        ("pptx render none.pptx -o x.png", String::new()),
        (
            "vsdx read in.vsdx --ids page0/s1",
            "pages of the file: page0".into(),
        ),
        (
            "vsdx read in.vsdx --format svg",
            "pages of the file: page0".into(),
        ),
        (
            "vsdx render in.vsdx -o x.png",
            "pages of the file: page0".into(),
        ),
        (
            "xlsx read in.xlsx --view formulas",
            "sheets of the file: sheet:Sheet1".into(),
        ),
        (
            "xlsx read in.xlsx --sheet Budget:Cost",
            "sheets of the file: sheet:Sheet1".into(),
        ),
        (
            "xlsx read in.xlsx --range A1:D4",
            "sheets of the file: sheet:Sheet1".into(),
        ),
        ("xlsx read none.xlsx --limit 3", String::new()),
        ("xlsx read in.xlsx --kind names", "without --kind, read lists the workbook's sheets, names and tables; --detail styles shows the formats of cells".into()),
    ] {
        let (code, out, err) = files.run(line);
        assert_eq!(
            (code, out.as_str(), hint(&err)),
            (2, "", want),
            "{line}: {err}"
        );
    }
}

/// The hint of help on a field of a plan: which operations have it. A
/// command is no near name for one.
#[test]
fn help_on_a_field() {
    let field = |f: &str, text: &str| format!("{text}: run `documentdriver {f} help <operation>`");
    for (line, want) in [
        ("pptx help kind", field("pptx", "kind is a field of object.add")),
        ("pptx help line.color", field("pptx", "line.color is a field of object.add, object.set")),
        ("vsdx help line", field("vsdx", "line is a field of object.add, object.set")),
        ("vsdx help fromGlue", field("vsdx", "from_glue is a field of object.add, object.set")),
        ("pptx help glue", field("pptx", "from_glue is a field of object.add, object.set")),
        ("docx help kind", field("docx", "kind is a field of header.set, header.delete, footer.set and 1 more")),
        ("xlsx help kind", "run `documentdriver xlsx help`".into()),
        ("pptx help widths", "run `documentdriver pptx help`".into()),
        ("docx help row", "did you mean row.delete, row.format or row.insert? run `documentdriver docx help ops` for the list".into()),
    ] {
        let (code, _, err) = run(Path::new("."), line);
        assert_eq!((code, hint(&err)), (2, want), "{line}");
    }
}

/// The hint of a command there is none of.
#[test]
fn near_commands() {
    for (line, want) in [
        (
            "view in.docx",
            "did you mean read or render? run `documentdriver help`",
        ),
        (
            "docx view in.docx",
            "did you mean read? run `documentdriver docx help`",
        ),
        (
            "pptx show in.pptx",
            "did you mean read or render? run `documentdriver pptx help`",
        ),
        (
            "vsdx help view",
            "did you mean read or render? run `documentdriver vsdx help`",
        ),
        ("docx export in.docx", "run `documentdriver docx help`"),
        (
            "xlsx render in.xlsx",
            "LibreOffice can convert the file to PDF, which shows it drawn",
        ),
    ] {
        let (code, _, err) = run(Path::new("."), line);
        assert_eq!((code, hint(&err).as_str()), (2, want), "{line}");
    }
}

/// The hint of an operation on a paragraph that names a cell of what an
/// earlier one made: the alias of its paragraph.
#[test]
fn cell_paragraph() {
    let files = Files::new("cell");
    for (at, want) in [
        ("$n/row:2/cell:3", "the paragraph of that cell is $n_r2c3"),
        ("$n/row:0/cell:1", ""),
        ("$n/row:1", ""),
    ] {
        let op = format!(r#"{{"op":"paragraph.replace","at":"{at}","html":"<p>x</p>"}}"#);
        let plan = format!(r#"{{"change_mode":"direct","ops":[{op}]}}"#);
        std::fs::write(files.0.join("plan.json"), plan).unwrap();
        let (code, _, err) = files.run("docx apply in.docx plan.json --dry-run");
        assert_eq!((code, hint(&err).as_str()), (1, want), "{at}: {err}");
    }
}
