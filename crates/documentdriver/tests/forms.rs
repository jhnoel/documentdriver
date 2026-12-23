//! Values of a plan written in another form than help shows: those that
//! docs/contract.md names are taken, any other refused with the form to write.
use std::path::PathBuf;
use std::process::{Command, Output};

const DECK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/soffice/diagram.pptx"
);

/// A directory with the documents, removed at the end.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Files {
        let dir = std::env::temp_dir().join(format!("forms-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(DECK, dir.join("in.pptx")).unwrap();
        let files = Files(dir);
        files.run(&["xlsx", "create", "-o", "in.xlsx"]);
        files
    }

    fn run(&self, args: &[&str]) -> Output {
        let program = env!("CARGO_BIN_EXE_documentdriver");
        let mut c = Command::new(program);
        c.args(args).current_dir(&self.0).output().unwrap()
    }

    /// Applies ops to the document: its error, and the file it wrote.
    fn apply(&self, format: &str, ops: &str) -> (String, Vec<u8>) {
        let mode = if format == "docx" {
            r#""change_mode":"direct","#
        } else {
            ""
        };
        std::fs::write(
            self.0.join("plan.json"),
            format!(r#"{{{mode}"ops":[{ops}]}}"#),
        )
        .unwrap();
        let (input, out) = (format!("in.{format}"), format!("out.{format}"));
        let mut args = vec![format, "apply", &input, "plan.json", "-o", &out];
        if matches!(format, "pptx" | "xlsx") {
            args.extend(["--seed", "1"]);
        }
        let done = self.run(&args);
        let file = std::fs::read(self.0.join(out)).unwrap_or_default();
        (String::from_utf8(done.stderr).unwrap(), file)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        // What is left is in the temporary directory.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the other form writes is the file that the standard form writes.
#[test]
fn other_forms() {
    let files = Files::new("other");
    let write = |format: &str, op: &str| {
        let ops = match format {
            "xlsx" => format!(
                r#"{{"op":"range.set","at":"Sheet1!A1:B2","values":[[1,2],[3,4]]}},{{{op}}}"#
            ),
            _ => format!("{{{op}}}"),
        };
        let (err, file) = files.apply(format, &ops);
        assert_eq!(err, "", "{op}");
        file
    };
    for (format, op, other, standard) in [
        (
            "xlsx",
            r##""op":"range.format","at":"Sheet1!A1","fill":"VALUE""##,
            r##"#ffCC00"##,
            r##"ffCC00"##,
        ),
        (
            "xlsx",
            r##""op":"range.format","at":"Sheet1!A1","color":"VALUE""##,
            r##"#FF0000"##,
            r##"FF0000"##,
        ),
        (
            "xlsx",
            r##""op":"range.format","at":"Sheet1!A1","border":"thin","border_color":"VALUE""##,
            r##"#FF0000"##,
            r##"FF0000"##,
        ),
        (
            "xlsx",
            r##""op":"range.set_conditional_format","at":"Sheet1!A1:A2","rules":[{"type":"expression","formulas":["=A1>1"],"dxf":{"fill":"VALUE"}}]"##,
            r##"#FFCC00"##,
            r##"FFCC00"##,
        ),
        (
            "pptx",
            r##""op":"object.set","at":"slide1/s4","line":{"color":VALUE}"##,
            r##""#4472c4""##,
            r##"{"hex":"#4472c4"}"##,
        ),
        (
            "pptx",
            r##""op":"object.set","at":"slide1/s6","to_glue":"VALUE""##,
            r##"slide1/s4:2"##,
            r##"s4:2"##,
        ),
        (
            "pptx",
            r##""op":"object.add","at":"slide1","kind":"connector","name":"c","geom":"line","from":[1,1],"to":[50,50],"from_glue":"VALUE","to_glue":"none""##,
            r##"slide1/s4:2"##,
            r##"s4:2"##,
        ),
        (
            "xlsx",
            r##""op":"row.insert","at":"VALUE","position":"before""##,
            r##"Sheet1!2"##,
            r##"Sheet1!2:2"##,
        ),
        (
            "xlsx",
            r##""op":"row.delete","at":"VALUE""##,
            r##"'Sheet1'!2"##,
            r##"'Sheet1'!2:2"##,
        ),
        (
            "xlsx",
            r##""op":"column.format","at":"VALUE","width":20"##,
            r##"Sheet1!B"##,
            r##"Sheet1!B:B"##,
        ),
        (
            "xlsx",
            r##""op":"sheet.rename","at":"VALUE","name":"Data""##,
            r##"Sheet1"##,
            r##"sheet:Sheet1"##,
        ),
    ] {
        let [a, b] = [other, standard].map(|v| write(format, &op.replace("VALUE", v)));
        assert!(!a.is_empty() && a == b, "{op}: {other} and {standard}");
    }
}

/// Any other form is refused, with the one to write.
#[test]
fn refused_forms() {
    let files = Files::new("two");
    for (format, op, hint) in [
        (
            "xlsx",
            r##""op":"range.set_validation","at":"Sheet1!A1:A2","type":"none","show_input_message":true,"prompt":"Pick one""##,
            r##""##,
        ),
        (
            "xlsx",
            r##""op":"row.delete","at":"Sheet1!A4""##,
            r##"write Sheet1!4:4"##,
        ),
        (
            "xlsx",
            r##""op":"row.insert","at":"Sheet1!A4:C6","position":"before","count":1"##,
            r##"write Sheet1!4:6"##,
        ),
        (
            "xlsx",
            r##""op":"column.format","at":"Sheet1!B1","width":9"##,
            r##"write Sheet1!B:B"##,
        ),
        (
            "pptx",
            r##""op":"object.set","at":"slide1/s4","fill":"#FF0000""##,
            r##"write {"hex":"#FF0000"}"##,
        ),
        (
            "pptx",
            r##""op":"object.set","at":"slide1/s4","line":"#FF0000""##,
            r##"write {"color":{"hex":"#FF0000"}}"##,
        ),
        (
            "pptx",
            r##""op":"object.set","at":"slide1/s4","fill":"red""##,
            r##""##,
        ),
    ] {
        let (err, file) = files.apply(format, &format!("{{{op}}}"));
        let want = format!(r#""hint":"{}""#, hint.replace('"', r#"\""#));
        assert!(file.is_empty() && !err.is_empty(), "{op}");
        assert_eq!(err.contains(&want), !hint.is_empty(), "{op}: {err}");
    }
}

/// A name of what an operation makes is letters, digits, _ and - in every
/// format, in any order, and nothing else.
#[test]
fn alias_names() {
    let files = Files::new("alias");
    files.run(&["vsdx", "create", "-o", "in.vsdx"]);
    std::fs::write(files.0.join("in.html"), "<p>One</p>").unwrap();
    files.run(&["docx", "create", "in.html", "-o", "in.docx"]);
    let read = files.run(&["docx", "read", "in.docx"]);
    let read = String::from_utf8(read.stdout).unwrap();
    let id = read.split("<p id=\\\"").nth(1).unwrap_or(&read);
    let id = id.split('\\').next().unwrap();
    let paragraph = r#"{"op":"paragraph.insert","at":"ID","position":"after","as":"NAME","html":"x"},{"op":"text.replace","at":"$NAME","select":"x","with":"y"}"#
        .replace("ID", id);
    for (format, ops) in [
        ("docx", paragraph.as_str()),
        (
            "pptx",
            r#"{"op":"slide.duplicate","at":"slide1","as":"NAME"},{"op":"slide.duplicate","at":"$NAME"}"#,
        ),
        (
            "xlsx",
            r#"{"op":"sheet.add","name":"New","as":"NAME"},{"op":"sheet.rename","at":"$NAME","name":"Data"}"#,
        ),
        (
            "vsdx",
            r#"{"op":"page.add","name":"New","as":"NAME"},{"op":"object.add","at":"$NAME","as":"b","geom":"rect","box":[1,1,50,50]},{"op":"page.rename","at":"$NAME","name":"Data"}"#,
        ),
    ] {
        for name in ["a", "row-2", "2-b", "_x", "-"] {
            let (err, file) = files.apply(format, &ops.replace("NAME", name));
            assert!(err.is_empty() && !file.is_empty(), "{format} {name}: {err}");
            std::fs::remove_file(files.0.join(format!("out.{format}"))).unwrap();
        }
        for name in ["a b", "a.b", "é"] {
            let (err, file) = files.apply(format, &ops.replace("NAME", name));
            assert!(file.is_empty(), "{format} {name}");
            assert!(
                err.contains("letters, digits, _ and -"),
                "{format} {name}: {err}"
            );
        }
    }
}
