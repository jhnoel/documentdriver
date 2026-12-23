//! Values of a plan written in another form than help shows: one that can
//! mean one thing only is taken, any other refused with the form to write.
//! The Go program has the same tests.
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
        std::fs::write(self.0.join("plan.json"), format!(r#"{{"ops":[{ops}]}}"#)).unwrap();
        let (input, out) = (format!("in.{format}"), format!("out.{format}"));
        let done = self.run(&[
            format,
            "apply",
            &input,
            "plan.json",
            "-o",
            &out,
            "--seed",
            "1",
        ]);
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
            r##""op":"row.insert","at":"VALUE","position":"before","count":2"##,
            r##"Sheet1!2"##,
            r##"Sheet1!2:2"##,
        ),
        (
            "xlsx",
            r##""op":"row.format","at":"VALUE","height":30"##,
            r##"Sheet1!2"##,
            r##"Sheet1!2:2"##,
        ),
        (
            "xlsx",
            r##""op":"row.delete","at":"VALUE""##,
            r##"Sheet1!1"##,
            r##"Sheet1!1:1"##,
        ),
        (
            "xlsx",
            r##""op":"column.insert","at":"VALUE","position":"after","count":1"##,
            r##"Sheet1!A"##,
            r##"Sheet1!A:A"##,
        ),
        (
            "xlsx",
            r##""op":"column.format","at":"VALUE","width":20"##,
            r##"Sheet1!b"##,
            r##"Sheet1!B:B"##,
        ),
        (
            "xlsx",
            r##""op":"column.delete","at":"VALUE""##,
            r##"Sheet1!A"##,
            r##"Sheet1!A:A"##,
        ),
        (
            "xlsx",
            r##""op":"sheet.rename","at":"VALUE","name":"Data""##,
            r##"Sheet1"##,
            r##"sheet:Sheet1"##,
        ),
        (
            "xlsx",
            r##""op":"sheet.duplicate","at":"VALUE","name":"Copy""##,
            r##"Sheet1"##,
            r##"sheet:Sheet1"##,
        ),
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
            "xlsx",
            r##""op":"range.set_validation","at":"Sheet1!A1:A2","type":"list","items":["1","3"],"show_error_message":true,"error":VALUE"##,
            r##""Pick one""##,
            r##"{"text":"Pick one"}"##,
        ),
        (
            "xlsx",
            r##""op":"range.set_validation","at":"Sheet1!A1:A2","type":"none","show_input_message":true,"prompt":VALUE"##,
            r##""Pick one""##,
            r##"{"text":"Pick one"}"##,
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
    ] {
        let [a, b] = [other, standard].map(|v| write(format, &op.replace("VALUE", v)));
        assert!(!a.is_empty() && a == b, "{op}: {other} and {standard}");
    }
}

/// What could mean more is refused, with the form to write.
#[test]
fn two_meanings() {
    let files = Files::new("two");
    for (format, op, hint) in [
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
