use crate::main_::recognise;
use gostd::os::{TempDir, mkdir_temp};

/// Returns the zip bytes of a package whose one relationship (none when rel
/// is "") names /main.xml, of content type main_type (none when "").
fn package(rel: &str, main_type: &str) -> Vec<u8> {
    let relationship = format!(r#"<Relationship Id="rId1" Type="{rel}" Target="main.xml"/>"#);
    let over = format!(r#"<Override PartName="/main.xml" ContentType="{main_type}"/>"#);
    let members = [
        (
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/>{}</Types>"#,
                ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS,
                if main_type.is_empty() { "" } else { &over }
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#,
                if rel.is_empty() { "" } else { &relationship }
            ),
        ),
        ("main.xml", "<x/>".to_string()),
    ];
    opc::build_zip(&members.map(|(name, body)| opc::ZipMember {
        name: name.into(),
        body,
    }))
    .unwrap()
}

/// Writes a file called name in dir and returns its path.
fn write(dir: &TempDir, name: &str, body: &[u8]) -> String {
    let path = format!("{}/{name}", dir.path());
    std::fs::write(&path, body).unwrap();
    path
}

/// Every row of the recognition table gives the format the table names,
/// whatever the file is called.
#[test]
fn test_every_row_is_recognised() {
    let dir = mkdir_temp("main-").unwrap();
    for row in ooxml_ctypes::main_formats() {
        let rel = match row.format {
            "vsdx" => ooxml_ctypes::REL_DOCUMENT,
            _ => ooxml_ctypes::REL_OFFICE_DOCUMENT,
        };
        let doc = write(&dir, "in.bin", &package(rel, row.content_type));
        assert_eq!(recognise(&doc).unwrap(), row.format, "{}", row.content_type);
    }
}

/// A file whose format cannot be told is refused with the contract's code
/// for why.
#[test]
fn test_recognise_refuses() {
    let dir = mkdir_temp("main-").unwrap();
    let rel = ooxml_ctypes::REL_OFFICE_DOCUMENT;
    let docm = "application/vnd.ms-word.document.macroEnabled.main+xml";
    let ole = [b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".as_slice(), &[0; 504]].concat();
    for (name, body, code, message) in [
        (
            "in.docm",
            package(rel, docm),
            cli::CODE_USAGE,
            "cannot recognise the format of",
        ),
        (
            "in.doc",
            ole,
            cli::CODE_INVALID_DOCUMENT,
            "OLE compound file",
        ),
        (
            "in.docx",
            b"hello".to_vec(),
            cli::CODE_INVALID_DOCUMENT,
            "the file is not a zip package",
        ),
        (
            "norel.xlsx",
            package("", ""),
            cli::CODE_INVALID_DOCUMENT,
            "the package names no main document",
        ),
        (
            "notype.docx",
            package(rel, ""),
            cli::CODE_USAGE,
            "name the format",
        ),
    ] {
        let e = recognise(&write(&dir, name, &body)).unwrap_err();
        let e = e.downcast_ref::<cli::Error>().unwrap();
        assert!(e.code == code && e.message.contains(message), "{name}: {e}");
    }
    let absent = format!("{}/absent.docx", dir.path());
    let e = recognise(&absent).unwrap_err();
    let want = format!("io: read the document: open {absent}: no such file or directory");
    assert_eq!(e.to_string(), want);
}

/// Runs the program on args and returns its exit code. No package it
/// opened may be left: a cycle of references would keep one, with every
/// part it holds, until the process ends.
fn run_frees(args: &[&str]) -> i64 {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::main_::program().run(&args, &mut out, &mut err);
    assert_eq!(
        opc::live_packages(),
        0,
        "{args:?}: {}",
        String::from_utf8_lossy(&err)
    );
    code
}

/// Collects the files under dir as zip members.
fn members(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<opc::ZipMember>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            members(root, &path, out);
        } else {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            out.push(opc::ZipMember {
                name,
                body: std::fs::read_to_string(&path).unwrap(),
            });
        }
    }
}

/// Every format frees the packages of a create, a read, an apply that
/// writes, one that is a dry run and one that fails.
#[test]
fn test_packages_are_freed() {
    let dir = mkdir_temp("main-").unwrap();
    let at = |name: &str| format!("{}/{name}", dir.path());
    let html = write(&dir, "in.html", b"<h1>T</h1><p>one</p>");
    let deck =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks/minimal");
    let mut ms = Vec::new();
    members(&deck, &deck, &mut ms);
    write(&dir, "in.pptx", &opc::build_zip(&ms).unwrap());
    assert_eq!(
        run_frees(&["docx", "create", "--html", &html, "-o", &at("in.docx")]),
        0
    );
    assert_eq!(
        run_frees(&["xlsx", "create", "--empty", "-o", &at("in.xlsx")]),
        0
    );
    assert_eq!(
        run_frees(&["vsdx", "create", "--empty", "-o", &at("in.vsdx")]),
        0
    );
    let mut read = Vec::new();
    let args = ["docx", "read", &at("in.docx"), "--ids"].map(String::from);
    assert_eq!(
        crate::main_::program().run(&args, &mut read, &mut Vec::new()),
        0
    );
    let read = String::from_utf8(read).unwrap();
    let id = read.split(r#"<p id=\""#).nth(1).unwrap()[..8].to_string();
    let title = r#"{"op":"document.set_properties","title":"New"}"#;
    for (format, good, bad) in [
        // A tracked paragraph.delete gives the revisions a way to join paragraphs.
        (
            "docx",
            r#"{"op":"paragraph.delete","at":["ID"]}"#,
            r#"{"op":"text.replace","at":"document","select":"absent","with":"x"}"#,
        ),
        (
            "pptx",
            title,
            r#"{"op":"object.delete","at":"slide1/s999"}"#,
        ),
        (
            "xlsx",
            r#"{"op":"range.set","at":"Sheet1!A1","values":[[1]]}"#,
            r#"{"op":"range.set","at":"Absent!A1","values":[[1]]}"#,
        ),
        ("vsdx", title, r#"{"op":"object.delete","at":"page0/s999"}"#),
    ] {
        let doc = at(&format!("in.{format}"));
        let out = at(&format!("out.{format}"));
        let head = if format == "docx" {
            r#""author":"A","change_mode":"track","#
        } else {
            ""
        };
        let good = good.replace("ID", &id);
        let edit = write(
            &dir,
            "edit.json",
            format!(r#"{{{head}"ops":[{good}]}}"#).as_bytes(),
        );
        let fail = write(
            &dir,
            "fail.json",
            format!(r#"{{{head}"ops":[{good},{bad}]}}"#).as_bytes(),
        );
        assert_eq!(run_frees(&[format, "read", &doc]), 0, "{format} read");
        assert_eq!(
            run_frees(&[format, "apply", &doc, &edit, "--dry-run"]),
            0,
            "{format} dry run"
        );
        assert_eq!(
            run_frees(&[format, "apply", &doc, &edit, "-o", &out]),
            0,
            "{format} apply"
        );
        assert_eq!(
            run_frees(&[format, "apply", &doc, &fail, "-o", &out]),
            1,
            "{format} failing apply"
        );
    }
}

/// The program's formats, in help order.
const FORMATS: [&str; 4] = ["docx", "pptx", "xlsx", "vsdx"];

/// Runs the program and returns its exit code and streams.
fn exec(args: &[&str]) -> (i64, String, String) {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::main_::program().run(&args, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Writes one document of each format, fixture.<format>, into dir.
fn fixtures(dir: &TempDir) {
    let deck =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks/minimal");
    let mut ms = Vec::new();
    members(&deck, &deck, &mut ms);
    write(dir, "fixture.pptx", &opc::build_zip(&ms).unwrap());
    let html = write(dir, "in.html", b"<p>One</p>");
    for f in ["docx", "xlsx", "vsdx"] {
        let out = fixture(dir, f);
        let mut args = vec![f, "create", "-o", &out];
        if f == "docx" {
            args.extend(["--html", &html]);
        } else {
            args.push("--empty");
        }
        assert_eq!(exec(&args).0, cli::EXIT_OK, "{f} create");
    }
}

/// The path of the fixture of format in dir.
fn fixture(dir: &TempDir, format: &str) -> String {
    format!("{}/fixture.{format}", dir.path())
}

/// Copies a format's fixture to a new file called name, each member's body
/// through change, which drops the member by returning None.
fn rewrite(
    dir: &TempDir,
    format: &str,
    name: &str,
    change: &dyn Fn(&str, String) -> Option<String>,
) -> String {
    let zip = std::fs::read(fixture(dir, format)).unwrap();
    let kept = parity::zip_members(&zip)
        .unwrap()
        .into_iter()
        .filter_map(|m| {
            let body = change(
                &m.name,
                String::from_utf8(m.content(&zip).unwrap()).unwrap(),
            )?;
            Some(opc::ZipMember { name: m.name, body })
        });
    write(
        dir,
        name,
        &opc::build_zip(&kept.collect::<Vec<_>>()).unwrap(),
    )
}

/// A change that replaces the first from in member part, which must have it.
fn edit(part: &str, from: &str, to: &str) -> impl Fn(&str, String) -> Option<String> {
    move |member, body| {
        if member != part {
            return Some(body);
        }
        assert!(body.contains(from), "{part} has no {from}: {body}");
        Some(body.replacen(from, to, 1))
    }
}

/// Copies the fixture of format with its main part's content type replaced
/// by content_type.
fn retype(dir: &TempDir, format: &str, content_type: &str, name: &str) -> String {
    let main = match format {
        "docx" => ooxml_ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN,
        "pptx" => ooxml_ctypes::CT_PRESENTATIONML_PRESENTATION_MAIN,
        "xlsx" => ooxml_ctypes::CT_SPREADSHEETML_SHEET_MAIN,
        _ => ooxml_ctypes::CTMS_VISIO_DRAWING_MAIN,
    };
    rewrite(
        dir,
        format,
        name,
        &edit(
            "[Content_Types].xml",
            &format!("\"{main}\""),
            &format!("\"{content_type}\""),
        ),
    )
}

/// The value of the first key of a JSON result, which must be format, or "".
fn result_format(s: &str) -> String {
    let Ok(members) = gostd::json::raw_members(s.as_bytes()) else {
        return String::new();
    };
    match members.first() {
        Some((key, v)) if key == "format" => {
            gostd::json::parse_string(v.as_str().as_bytes()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// Decodes a failure's stderr: its format ("" when the key is absent), and
/// the code, message and detail of its one error.
fn error_object(stderr: &str) -> (String, String, String, String) {
    let v = gostd::json::parse(stderr.as_bytes()).unwrap_or_else(|e| panic!("{e}: {stderr}"));
    let keys: Vec<_> = v
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| *k != "format")
        .collect();
    assert_eq!(keys, ["errors"], "{stderr}");
    let format = v
        .get("format")
        .map_or(String::new(), |f| f.as_str().unwrap().to_string());
    assert!(!format.is_empty() || v.get("format").is_none(), "{stderr}");
    let [e] = v.get("errors").and_then(|e| e.as_array()).unwrap() else {
        panic!("not one error: {stderr}")
    };
    let text = |k: &str| {
        e.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    (format, text("code"), text("message"), text("detail"))
}

/// For every row of the recognition table, a document of that main type
/// opens with the format the table names, and the named form says the same.
#[test]
fn test_every_row_opens() {
    let dir = mkdir_temp("main-").unwrap();
    fixtures(&dir);
    let mut seen = std::collections::BTreeSet::new();
    for row in ooxml_ctypes::main_formats() {
        seen.insert(row.format);
        let doc = retype(&dir, row.format, row.content_type, "in.bin");
        let (code, omitted, stderr) = exec(&["read", &doc]);
        assert_eq!(
            (code, &*result_format(&omitted)),
            (cli::EXIT_OK, row.format),
            "{}: {stderr}",
            row.content_type
        );
        assert!(
            exec(&[row.format, "read", &doc]).1 == omitted,
            "{}: the named form prints something else",
            row.content_type
        );
    }
    assert_eq!(seen.len(), FORMATS.len(), "{seen:?}");
}

/// The time of runs whose results are compared.
const CLOCK: &str = "2026-01-02T03:04:05Z";

/// Every command of every format that prints JSON starts its result with
/// its format, compact and with --pretty, and the omitted form prints the
/// same bytes.
#[test]
fn test_format_in_every_result() {
    let dir = mkdir_temp("main-").unwrap();
    fixtures(&dir);
    for a in crate::main_::program().apps {
        let f = a.tool.as_str();
        let plan = match f {
            "docx" => {
                r#"{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}"#
            }
            "pptx" => r#"{"ops":[{"op":"document.set_properties","title":"T"}]}"#,
            "xlsx" => r#"{"ops":[{"op":"range.set","at":"Sheet1!A1","values":[[1]]}]}"#,
            _ => r#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,144,72]}]}"#,
        };
        let (doc, plan) = (fixture(&dir, f), write(&dir, "plan.json", plan.as_bytes()));
        let (created, picture) = (
            format!("{}/c.{f}", dir.path()),
            format!("{}/page.png", dir.path()),
        );
        for c in &a.commands {
            let args: Vec<&str> = match (c.name.as_str(), f) {
                ("read" | "validate", _) | ("xml", "docx") => vec![&doc],
                ("find", _) => vec![&doc, "a"],
                // One time for both runs: the result holds the hash of the
                // file, which holds the time of the save.
                ("apply", _) => vec![&doc, &plan, "--dry-run", "--clock", CLOCK],
                ("diff", _) => vec![&doc, &doc],
                ("create", _) => vec!["--empty", "-o", &created],
                ("render", "vsdx") => {
                    vec![&doc, "--page", "page0", "--renderer", "svg", "-o", &picture]
                }
                // Source text, a drawing with an image, LibreOffice.
                ("xml" | "media" | "render", _) => continue,
                (name, _) => panic!("{f} {name} has no row here"),
            };
            for pretty in [false, true] {
                if pretty && !c.json {
                    continue;
                }
                let mut args = [&[f, &c.name], &args[..]].concat();
                args.extend(pretty.then_some("--pretty"));
                let (code, named, stderr) = exec(&args);
                assert_eq!(
                    (code, &*result_format(&named)),
                    (cli::EXIT_OK, f),
                    "{args:?}: {stderr}"
                );
                if !c.no_document {
                    assert!(
                        exec(&args[1..]) == (code, named, stderr),
                        "{args:?} with no format prints something else"
                    );
                }
            }
        }
    }
}

/// What each document gives with the format omitted, and named.
#[test]
fn test_recognition() {
    let dir = mkdir_temp("main-").unwrap();
    fixtures(&dir);
    let workbook = std::fs::read(fixture(&dir, "xlsx")).unwrap();
    let docm = "application/vnd.ms-word.document.macroEnabled.main+xml";
    let drop =
        |part: &'static str| move |member: &str, body: String| (member != part).then_some(body);
    let ole = [b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".as_slice(), &[0; 504]].concat();
    let second = format!(
        r#"<Relationship Id="rIdSecond" Type="{}" Target="word/document.xml"/></Relationships>"#,
        ooxml_ctypes::REL_OFFICE_DOCUMENT
    );
    let twice = edit("_rels/.rels", "</Relationships>", &second);
    let bad = cli::CODE_INVALID_DOCUMENT;
    // The document; the format the omitted form uses, or its error code and
    // a part of its message; the format named beside it, and the error code
    // that gives ("" for success).
    for (doc, omitted, message, named, named_code) in [
        (
            write(&dir, "report.docx", &workbook),
            "xlsx",
            "",
            "docx",
            bad,
        ),
        (write(&dir, "report", &workbook), "xlsx", "", "xlsx", ""),
        (
            retype(&dir, "docx", docm, "in.docm"),
            cli::CODE_USAGE,
            "cannot recognise the format of",
            "docx",
            "",
        ),
        (
            write(&dir, "in.doc", &ole),
            bad,
            "OLE compound file",
            "docx",
            bad,
        ),
        (
            write(&dir, "text.docx", b"hello"),
            bad,
            "the file is not a zip package",
            "docx",
            bad,
        ),
        (
            rewrite(&dir, "xlsx", "norels.xlsx", &drop("_rels/.rels")),
            bad,
            "the package names no main document",
            "xlsx",
            bad,
        ),
        (
            rewrite(&dir, "docx", "two.docx", &twice),
            bad,
            "the package has 2 main-document relationships; it may have one",
            "docx",
            bad,
        ),
        (
            rewrite(&dir, "docx", "nomain.docx", &drop("word/document.xml")),
            bad,
            "",
            "docx",
            bad,
        ),
        (
            rewrite(&dir, "docx", "notypes.docx", &drop("[Content_Types].xml")),
            cli::CODE_USAGE,
            "name the format",
            "docx",
            "",
        ),
        (
            format!("{}/absent.docx", dir.path()),
            cli::CODE_IO,
            "read the document: ",
            "docx",
            cli::CODE_IO,
        ),
    ] {
        let (code, stdout, stderr) = exec(&["read", &doc]);
        if FORMATS.contains(&omitted) {
            assert_eq!(
                (code, &*result_format(&stdout)),
                (cli::EXIT_OK, omitted),
                "{doc}: {stderr}"
            );
        } else {
            let want = if omitted == cli::CODE_USAGE {
                cli::EXIT_USAGE
            } else {
                cli::EXIT_FAILED
            };
            let (format, got, text, _) = error_object(&stderr);
            assert_eq!(
                (code, &*stdout, &*format, &*got),
                (want, "", "", omitted),
                "{doc}: {stderr}"
            );
            assert!(text.contains(message), "{doc}: {stderr}");
        }
        let (code, stdout, stderr) = exec(&[named, "read", &doc]);
        if named_code.is_empty() {
            assert_eq!(
                (code, &*result_format(&stdout)),
                (cli::EXIT_OK, named),
                "{doc}: {stderr}"
            );
            continue;
        }
        let (format, got, ..) = error_object(&stderr);
        assert_eq!(
            (code, &*format, &*got),
            (cli::EXIT_FAILED, named, named_code),
            "{doc}: {stderr}"
        );
    }
    // A named format that disagrees says what the package states it is.
    let detail = error_object(&exec(&["docx", "read", &fixture(&dir, "xlsx")]).2).3;
    assert!(
        detail.contains("the package states its main part is a spreadsheet workbook (xlsx)"),
        "{detail}"
    );
}

/// A recognised or named format that lacks the command says so, as usage,
/// with the format.
#[test]
fn test_format_without_the_command() {
    let dir = mkdir_temp("main-").unwrap();
    fixtures(&dir);
    for (f, command) in [("xlsx", "render"), ("pptx", "media"), ("vsdx", "diff")] {
        let doc = fixture(&dir, f);
        for args in [&[command, &doc][..], &[f, command, &doc]] {
            let (code, stdout, stderr) = exec(args);
            let (format, got, message, _) = error_object(&stderr);
            assert_eq!(
                (code, &*stdout, &*format, &*got),
                (cli::EXIT_USAGE, "", f, cli::CODE_USAGE),
                "{args:?}"
            );
            assert_eq!(message, format!("{f} has no command {command}"));
        }
    }
}

/// create has no document to recognise; the error lists the formats that
/// create.
#[test]
fn test_create_needs_a_format() {
    let (code, _, stderr) = exec(&["create", "plan.json", "-o", "out.xlsx"]);
    let (format, _, message, _) = error_object(&stderr);
    assert_eq!((code, &*format), (cli::EXIT_USAGE, ""));
    assert_eq!(
        message,
        "create needs a format: `documentdriver docx|pptx|xlsx|vsdx create`"
    );
}

/// `help <format> <topic>` and `<format> help <topic>` are one text for
/// every command and topic, and the program's help names every command.
#[test]
fn test_help_of_every_topic() {
    let overview = exec(&["help"]).1;
    for a in crate::main_::program().apps {
        for c in &a.commands {
            assert!(
                overview.contains(&format!(" {}", c.name)),
                "the overview lacks {} {}",
                a.tool,
                c.name
            );
        }
        let commands = a.commands.iter().map(|c| c.name.as_str());
        for topic in commands.chain(a.topic_names()) {
            let one = exec(&["help", &a.tool, topic]);
            assert!(
                one.0 == cli::EXIT_OK && !one.1.is_empty(),
                "help {} {topic}",
                a.tool
            );
            assert!(
                one.1 == exec(&[&a.tool, "help", topic]).1,
                "{} help {topic}",
                a.tool
            );
        }
    }
}

/// One version, whichever format is named, with the formats.
#[test]
fn test_version() {
    let want =
        r#"{"tool":"documentdriver","version":"0.0.0","formats":["docx","pptx","vsdx","xlsx"]}"#;
    for args in [
        &["--version"][..],
        &["docx", "--version"],
        &["pptx", "--version"],
        &["xlsx", "--version"],
        &["vsdx", "--version"],
    ] {
        let (code, out, _) = exec(args);
        assert_eq!((code, out), (cli::EXIT_OK, format!("{want}\n")), "{args:?}");
    }
}
