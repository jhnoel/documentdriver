//! What an error of the command line says of the document it was about, or
//! of the word that was not known.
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
            "docx create --html in.html",
            "pptx create --empty",
            "vsdx create --empty",
            "xlsx create --empty",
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
        ("xlsx read in.xlsx --kind sheets", "without --kind, read lists the workbook's sheets, names and tables; --kind styles shows the formats of cells".into()),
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
        (
            "pptx help kind",
            field("pptx", "kind is a field of object.add"),
        ),
        (
            "pptx help line.color",
            field("pptx", "line.color is a field of object.add, object.set"),
        ),
        (
            "vsdx help line",
            field("vsdx", "line is a field of object.add, object.set"),
        ),
        (
            "vsdx help fromGlue",
            field("vsdx", "from_glue is a field of object.add, object.set"),
        ),
        (
            "pptx help glue",
            field("pptx", "from_glue is a field of object.add, object.set"),
        ),
        (
            "docx help kind",
            field(
                "docx",
                "kind is a field of header.set, header.delete, footer.set and 1 more",
            ),
        ),
        ("xlsx help kind", "run `documentdriver xlsx help`".into()),
        (
            "pptx help widths",
            field("pptx", "column_widths is a field of table.add"),
        ),
        ("pptx help heights", "run `documentdriver pptx help`".into()),
        (
            "docx help row",
            "did you mean row.delete? run `documentdriver docx help ops` for the list".into(),
        ),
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
            "did you mean read? run `documentdriver help`",
        ),
        (
            "docx view in.docx",
            "did you mean read? run `documentdriver docx help`",
        ),
        (
            "pptx show in.pptx",
            "did you mean read? run `documentdriver pptx help`",
        ),
        (
            "vsdx help view",
            "did you mean read? run `documentdriver vsdx help`",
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

/// A cell of what an earlier operation made is an address of its own, so one
/// is wrong only for its name or its numbers.
#[test]
fn cell_paragraph() {
    let files = Files::new("cell");
    let (_, read, _) = files.run("docx read in.docx --ids");
    let id = read.split(r#"<p id=\""#).nth(1).unwrap().get(..8).unwrap();
    let made = format!(
        r#"{{"op":"table.insert","at":"{id}","position":"after","rows":2,"columns":3,"as":"n"}},"#
    );
    let made = made.as_str();
    for (made, at, want) in [
        (made, "$n/row:2/cell:3", 0),
        (made, "$n/row:2/cell:4", 1),
        (made, "$n/row:0/cell:1", 1),
        ("", "$n/row:2/cell:3", 1),
    ] {
        let op = format!(r#"{{"op":"paragraph.replace","at":"{at}","html":"<p>x</p>"}}"#);
        let plan = format!(r#"{{"change_mode":"direct","ops":[{made}{op}]}}"#);
        std::fs::write(files.0.join("plan.json"), plan).unwrap();
        let (code, _, err) = files.run("docx apply in.docx plan.json --dry-run");
        assert_eq!(code, want, "{at}: {err}");
    }
}

/// The names of the suggestions of an errors object, in order.
fn suggested(err: &str) -> Vec<&str> {
    let list = err.split_once("\"suggestions\":[").map_or("", |(_, l)| l);
    let list = list.split("}]").next().unwrap_or("");
    let names = list.split("{\"name\":\"").skip(1);
    names.map(|n| n.split('"').next().unwrap_or("")).collect()
}

/// The names agents wrote in trials (eval/surfaces/usage-errors.md) and the
/// first name suggested for each, or the page of it when the name is an alias.
#[test]
fn names_agents_wrote() {
    for (format, names, want) in [
        ("docx", "comment.resolve", "comment.set_status"),
        ("docx", "accept accept_change", "revision.accept"),
        ("docx", "reject reject_change", "revision.reject"),
        ("docx", "table.row.insert table.insert_row", "row.insert"),
        ("docx", "footer set_footer", "footer.set"),
        ("docx", "headers", "header.set"),
        ("docx", "replace_text", "text.replace"),
        ("docx", "comment.reply.add", "comment.reply"),
        (
            "xlsx",
            "rows.insert row.add insertRow insertRows",
            "row.insert",
        ),
        ("xlsx", "rows.delete", "row.delete"),
        ("xlsx", "cell.format format.set", "range.format"),
        ("xlsx", "cells.set", "cell.set"),
        (
            "xlsx",
            "cf.add cond.add condformat.add conditional.add conditionalformatting",
            "range.set_conditional_format",
        ),
        ("xlsx", "validation set_validation", "range.set_validation"),
        (
            "vsdx",
            "connector.add connector.create add_connector shape.add add_shape",
            "object.add",
        ),
        (
            "vsdx",
            "object.style object.format connector.set",
            "object.set",
        ),
        ("vsdx", "data.set shape_data.set", "prop.set"),
        ("vsdx", "data.add", "prop.add"),
        (
            "vsdx",
            "page.resize page.orientation page.set_size page.setup",
            "page.set",
        ),
        ("vsdx", "line glue from_glue kind text_block", "object.add"),
        ("pptx", "slide.copy", "slide.duplicate"),
        ("pptx", "object_delete", "object.delete"),
        ("pptx", "line from_glue kind", "object.add"),
    ] {
        for name in names.split(' ') {
            let (code, page, err) = run(Path::new("."), &format!("{format} help {name}"));
            if code == 0 {
                assert_eq!(page.lines().next(), Some(want), "{format} {name}");
                continue;
            }
            let first = suggested(&err).first().copied().unwrap_or("");
            assert_eq!((code, first), (2, want), "{format} {name}: {err}");
            assert!(err.contains(want), "{err}");
        }
    }
}

/// A suggestion says how its name is used and what it is, for a name on the
/// command line and in a plan.
#[test]
fn suggestions_say_how() {
    let files = Files::new("how");
    for (line, plan, want) in [
        (
            "xlsx help rows.remove",
            "",
            r#"{"name":"row.delete","usage":"at""#,
        ),
        (
            "xlsx read in.xlsx --sheets x",
            "",
            r#"{"name":"--sheet","usage":"--sheet <sheet:Name>","caption":"read"#,
        ),
        (
            "vsdx show in.vsdx",
            "",
            r#"{"name":"read","usage":"documentdriver vsdx read <drawing.vsdx>"#,
        ),
        (
            "show in.vsdx",
            "",
            r#"{"name":"read","usage":"documentdriver docx|pptx|xlsx|vsdx read""#,
        ),
        (
            "docx help htm",
            "",
            r#"{"name":"html","usage":"documentdriver docx help html""#,
        ),
        (
            "pptx apply in.pptx plan.json",
            r##"{"ops":[{"op":"slide.add"},{"op":"object.set","at":"slide1/s2","line":{"colour":"#000000"}}]}"##,
            r#"{"name":"color","usage":"#,
        ),
        (
            "xlsx apply in.xlsx plan.json",
            r#"{"ops":[{"op":"rows.inserted"}]}"#,
            r#"{"name":"row.insert","usage":"at, position [count]","caption":"Inserts"#,
        ),
        (
            "vsdx apply in.vsdx plan.json",
            r#"{"unit":"in","ops":[{"op":"page.add"}]}"#,
            r#"{"name":"units","usage":"pt|in","caption":"The unit"#,
        ),
    ] {
        std::fs::write(files.0.join("plan.json"), plan).unwrap();
        let (_, _, err) = files.run(line);
        assert!(err.contains(want), "{line}: {err}");
    }
}

/// The hidden option before the format says how many suggestions there are.
#[test]
fn how_many_suggestions() {
    let line = "docx help comments";
    for (option, want) in [
        ("--suggestions 0 ", 0),
        ("--suggestions 1 ", 1),
        ("", 3),
        ("--suggestions 5 ", 4),
    ] {
        let (code, _, err) = run(Path::new("."), &format!("{option}{line}"));
        assert_eq!((code, suggested(&err).len()), (2, want), "{option}: {err}");
        assert_eq!(hint(&err).starts_with("did you mean"), want > 0, "{err}");
    }
    let (code, _, err) = run(Path::new("."), "--suggestions 6 docx help comments");
    assert_eq!(code, 2, "{err}");
    let (_, help, _) = run(Path::new("."), "help");
    assert!(!help.contains("--suggestions"));
}

/// The same mistake has the same code in every format: a value that is not
/// of its flag's form, an address that names nothing, at a flag and in a
/// plan, and a value that breaks its field's rule.
#[test]
fn one_mistake_one_code() {
    let files = Files::new("codes");
    let slides = "slides of the file: slide1";
    let pages = "pages of the file: page0";
    let sheets = "sheets of the file: sheet:Sheet1";
    let slide = format!("a slide is slide<n>; {slides}");
    let page = format!("a page is page<id>; {pages}");
    for (line, plan, exit, code, want) in [
        (
            "pptx read in.pptx --slide 1",
            "",
            2,
            "usage",
            slide.as_str(),
        ),
        ("pptx find in.pptx a --slide 1", "", 2, "usage", &slide),
        (
            "pptx render in.pptx --slide 1 -o x.png",
            "",
            2,
            "usage",
            &slide,
        ),
        ("vsdx read in.vsdx --page 0", "", 2, "usage", &page),
        ("vsdx find in.vsdx a --page 0", "", 2, "usage", &page),
        (
            "vsdx render in.vsdx --page 0 -o x.png",
            "",
            2,
            "usage",
            &page,
        ),
        ("xlsx read in.xlsx --sheet a:b", "", 2, "usage", sheets),
        (
            "pptx read in.pptx --slide slide9",
            "",
            1,
            "not_found",
            slides,
        ),
        (
            "pptx render in.pptx --slide slide9 -o x.png",
            "",
            1,
            "not_found",
            slides,
        ),
        ("vsdx read in.vsdx --page page9", "", 1, "not_found", pages),
        (
            "vsdx find in.vsdx a --page page9",
            "",
            1,
            "not_found",
            pages,
        ),
        ("xlsx read in.xlsx --sheet Nope", "", 1, "not_found", sheets),
        (
            "xlsx find in.xlsx a --sheet Nope",
            "",
            1,
            "not_found",
            sheets,
        ),
        (
            "xlsx read in.xlsx --range name:Nope",
            "",
            1,
            "not_found",
            "the file has no names",
        ),
        (
            "pptx read in.pptx slide1 --ids s99",
            "",
            1,
            "not_found",
            "objects of slide1: slide1/s2",
        ),
        (
            "vsdx read in.vsdx page0 --ids s99",
            "",
            1,
            "not_found",
            "page0 has no objects",
        ),
        (
            "vsdx xml in.vsdx page0/s9",
            "",
            1,
            "not_found",
            "page0 has no objects",
        ),
        (
            "vsdx media in.vsdx page0/s9 -o x.png",
            "",
            1,
            "not_found",
            "page0 has no objects",
        ),
        (
            "pptx xml in.pptx slide1/s99",
            "",
            1,
            "not_found",
            "objects of slide1: slide1/s2",
        ),
        (
            "pptx",
            r#"{"op":"slide.delete","at":"slide9"}"#,
            1,
            "not_found",
            slides,
        ),
        (
            "pptx",
            r#"{"op":"object.delete","at":"slide1/s99"}"#,
            1,
            "not_found",
            "objects of slide1: slide1/s2",
        ),
        (
            "pptx",
            r#"{"op":"slide.add","layout":"slideLayout99"}"#,
            1,
            "not_found",
            "layouts of the file: slideLayout1",
        ),
        (
            "vsdx",
            r#"{"op":"page.delete","at":"page9"}"#,
            1,
            "not_found",
            pages,
        ),
        (
            "vsdx",
            r#"{"op":"object.delete","at":"page0/s9"}"#,
            1,
            "not_found",
            "page0 has no objects",
        ),
        (
            "xlsx",
            r#"{"op":"sheet.delete","at":"sheet:Nope"}"#,
            1,
            "not_found",
            sheets,
        ),
        (
            "xlsx",
            r#"{"op":"cell.set","at":"Nope!A1","value":1}"#,
            1,
            "not_found",
            sheets,
        ),
        (
            "xlsx",
            r#"{"op":"row.insert","at":"Sheet1!4:4","position":"over"}"#,
            1,
            "invalid_operation",
            "",
        ),
        (
            "vsdx",
            r#"{"op":"page.reorder","at":"page0","to":"page0","position":"over"}"#,
            1,
            "invalid_operation",
            "",
        ),
        (
            "docx",
            r#"{"op":"paragraph.insert","at":"0000000A","position":"over","html":"<p>a</p>"}"#,
            1,
            "invalid_operation",
            "",
        ),
    ] {
        let mut line = line.to_string();
        if !plan.is_empty() {
            let mode = if line == "docx" {
                r#""change_mode":"direct","#
            } else {
                ""
            };
            std::fs::write(
                files.0.join("plan.json"),
                format!(r#"{{{mode}"ops":[{plan}]}}"#),
            )
            .unwrap();
            line = format!("{line} apply in.{line} plan.json --dry-run");
        }
        let (got, _, err) = files.run(&line);
        assert_eq!(got, exit, "{line} {plan}: {err}");
        assert!(
            err.contains(&format!("\"code\":\"{code}\"")),
            "{line} {plan}: {err}"
        );
        assert!(hint(&err).starts_with(want), "{line} {plan}: {err}");
    }
}

/// find prints its matches as lines of text in every format, and results
/// are one line of JSON unless --pretty asks for more.
#[test]
fn forms_of_the_output() {
    let files = Files::new("forms");
    std::fs::write(files.0.join("plan.json"), r#"{"ops":[{"op":"cell.set","at":"Sheet1!A1","value":"a\tb"},{"op":"cell.set","at":"Sheet1!A2","value":"a2"},{"op":"cell.set","at":"Sheet1!A3","value":3}]}"#).unwrap();
    let (code, _, err) = files.run("xlsx apply in.xlsx plan.json");
    assert_eq!(code, 0, "{err}");
    for (line, want) in [
        (
            "xlsx find in.xlsx a --format text",
            "Sheet1!A1\ta\\tb\nSheet1!A2\ta2\n",
        ),
        ("xlsx find in.xlsx 3 --format text", "Sheet1!A3\t3\n"),
        (
            "xlsx find in.xlsx a --format text --limit 1",
            "Sheet1!A1\ta\\tb\n(more after Sheet1!A1: --limit cut the search)\n",
        ),
        ("pptx find in.pptx zz --format text", ""),
        ("vsdx find in.vsdx zz --format text", ""),
    ] {
        let (code, out, err) = files.run(line);
        assert_eq!((code, out.as_str()), (0, want), "{line}: {err}");
    }
    let (_, out, _) = files.run("docx find in.docx One --format text");
    assert!(
        out.ends_with("\tOne\n") && out.lines().count() == 1,
        "{out}"
    );
    let (_, out, _) = files.run("docx read in.docx --format text");
    assert!(out.starts_with("<") && out.contains("One"), "{out}");
    assert_eq!(files.run("docx read in.docx --plain").1, out);
    for line in [
        "docx read in.docx",
        "pptx read in.pptx",
        "pptx read in.pptx slide1",
        "vsdx read in.vsdx page0",
        "xlsx read in.xlsx Sheet1",
        "pptx find in.pptx a",
    ] {
        let (_, out, err) = files.run(line);
        let start = format!("{{\"format\":\"{}\",\"base\":", &line[..4]);
        assert!(out.starts_with(&start), "{line}: {out}{err}");
        assert_eq!(out.lines().count(), 1, "{line}");
        let (_, out, _) = files.run(&format!("{line} --pretty"));
        assert!(out.starts_with("{\n  \"format\": "), "{line}: {out}");
    }
    for line in [
        "docx read in.docx --format text --pretty",
        "xlsx find in.xlsx a --format text --pretty",
        "xlsx find in.xlsx a --limit +1",
        "pptx find in.pptx a --limit x",
    ] {
        assert_eq!(files.run(line).0, 2, "{line}");
    }
}

/// Only a dry run of create goes without a file to write.
#[test]
fn create_without_a_file() {
    let files = Files::new("create");
    std::fs::write(files.0.join("new.html"), "<p>One</p>").unwrap();
    for (format, input) in [
        ("docx", "--html new.html "),
        ("pptx", "--empty "),
        ("vsdx", "--empty "),
        ("xlsx", "--empty "),
    ] {
        let line = format!("{format} create {input}");
        let (code, out, err) = files.run(&format!("{line}--dry-run"));
        assert_eq!(code, 0, "{line}: {err}");
        // A deck's result is laid out as that of pptx apply.
        assert!(
            out.replace("\": ", "\":").contains(r#""dry_run":true"#) && !out.contains("saved"),
            "{out}"
        );
        let (code, _, err) = files.run(line.trim_end());
        assert!(code == 2 && err.contains(r#""path":"-o""#), "{line}: {err}");
    }
}

/// Every format says what does the work of an operation it does not have,
/// in help and in a plan.
#[test]
fn operations_there_are_not() {
    let files = Files::new("noop");
    std::fs::write(
        files.0.join("p.json"),
        r#"{"change_mode":"direct","ops":[{"op":"text.delete"}]}"#,
    )
    .unwrap();
    std::fs::write(files.0.join("q.json"), r#"{"ops":[{"op":"text.delete"}]}"#).unwrap();
    for (format, plan, want) in [
        ("docx", "p.json", vec!["text.replace", "paragraph.delete"]),
        (
            "pptx",
            "q.json",
            vec!["text.replace", "text.set", "object.delete"],
        ),
        (
            "vsdx",
            "q.json",
            vec!["text.replace", "text.set", "object.delete"],
        ),
        ("xlsx", "q.json", vec!["text.replace", "range.clear"]),
    ] {
        for (line, exit) in [
            (format!("{format} help text.delete"), 2),
            (format!("{format} help textDelete"), 2),
            (format!("{format} apply in.{format} {plan}"), 1),
        ] {
            let (code, _, err) = files.run(&line);
            assert_eq!(
                (code, suggested(&err)),
                (exit, want.clone()),
                "{line}: {err}"
            );
            assert!(
                hint(&err).starts_with("text.replace with \"\" as with deletes words"),
                "{err}"
            );
        }
    }
}

/// A list alone is a plan with those operations, and its faults have the
/// paths they have in one.
#[test]
fn plan_as_a_list() {
    let files = Files::new("list");
    let op = r#"{"op":"cell.set","at":"Sheet1!A1","value":1}"#;
    let plan = |name: &str, text: String| std::fs::write(files.0.join(name), text).unwrap();
    plan("list.json", format!("[{op}]"));
    plan("full.json", format!(r#"{{"ops":[{op}]}}"#));
    plan("bad.json", format!(r#"[{op},{{"op":"nope"}}]"#));
    plan(
        "text.json",
        r#"[{"op":"text.replace","at":"0A1B2C3D","select":"a","with":"b"}]"#.into(),
    );
    let run = |plan: &str| files.run(&format!("xlsx apply in.xlsx {plan} --dry-run"));
    assert_eq!(run("list.json"), run("full.json"));
    assert_eq!(run("list.json").0, 0);
    let (code, _, err) = run("bad.json");
    assert!(code == 1 && err.contains(r#""path":"ops[1].op""#), "{err}");
    let (code, _, err) = files.run("docx apply in.docx text.json");
    assert!(
        code == 1 && err.contains(r#""path":"change_mode""#),
        "{err}"
    );
}

/// A plan given as a file and as - is told to be one of them.
#[test]
fn two_inputs() {
    let files = Files::new("two");
    for (line, what) in [
        ("docx create p.json - -o out.docx", "plan"),
        ("docx apply in.docx p.json -", "plan"),
        ("pptx create p.json - -o out.pptx", "plan"),
        ("vsdx create p.json - -o out.vsdx", "plan"),
        ("xlsx create p.json - -o out.xlsx", "plan"),
        ("xlsx apply in.xlsx p.json -", "plan"),
    ] {
        let (code, _, err) = files.run(line);
        let want = format!("give the {what} as a file or as -, not both");
        assert_eq!((code, hint(&err)), (2, want), "{line}: {err}");
    }
}

/// Every format has the shared pages with one text, but for its own names
/// and what it adds; errors lists every code.
#[test]
fn shared_pages() {
    for topic in ["addresses", "errors", "plans", "results", "values"] {
        let pages = ["docx", "pptx", "vsdx", "xlsx"].map(|format| {
            let (code, page, err) = run(Path::new("."), &format!("{format} help {topic}"));
            assert_eq!(code, 0, "{err}");
            page.replace(format, "FORMAT")
        });
        let first = pages[0].split("\n\n").next().unwrap();
        for page in &pages {
            assert!(page.starts_with(first), "{topic}: {page}");
        }
        for c in cli::ERROR_CODES.iter().filter(|_| topic == "errors") {
            assert!(pages[0].contains(&format!("\n  {} ", c.code)), "{}", c.code);
        }
    }
}

/// xml takes a part's name in any case and without its slash.
#[test]
fn part_names() {
    let files = Files::new("parts");
    let standard = files.run("docx xml in.docx /word/document.xml");
    assert_eq!(standard.0, 0);
    for name in [
        "word/document.xml",
        "Word/Document.XML",
        "/WORD/document.xml",
    ] {
        assert_eq!(
            files.run(&format!("docx xml in.docx {name}")),
            standard,
            "{name}"
        );
    }
}
