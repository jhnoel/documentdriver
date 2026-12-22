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
    opc::build_zip(&members.map(|(name, body)| opc::ZipMember { name: name.into(), body })).unwrap()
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
        ("in.docm", package(rel, docm), cli::CODE_USAGE, "cannot recognise the format of"),
        ("in.doc", ole, cli::CODE_INVALID_DOCUMENT, "OLE compound file"),
        ("in.docx", b"hello".to_vec(), cli::CODE_INVALID_DOCUMENT, "the file is not a zip package"),
        ("norel.xlsx", package("", ""), cli::CODE_INVALID_DOCUMENT, "the package names no main document"),
        ("notype.docx", package(rel, ""), cli::CODE_USAGE, "name the format"),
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
    assert_eq!(opc::live_packages(), 0, "{args:?}: {}", String::from_utf8_lossy(&err));
    code
}

/// Collects the files under dir as zip members.
fn members(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<opc::ZipMember>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            members(root, &path, out);
        } else {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
            out.push(opc::ZipMember { name, body: std::fs::read_to_string(&path).unwrap() });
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
    let deck = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks/minimal");
    let mut ms = Vec::new();
    members(&deck, &deck, &mut ms);
    write(&dir, "in.pptx", &opc::build_zip(&ms).unwrap());
    assert_eq!(run_frees(&["docx", "create", &html, "-o", &at("in.docx")]), 0);
    assert_eq!(run_frees(&["xlsx", "create", "-o", &at("in.xlsx")]), 0);
    assert_eq!(run_frees(&["vsdx", "create", "-o", &at("in.vsdx")]), 0);
    let mut read = Vec::new();
    let args = ["docx", "read", &at("in.docx")].map(String::from);
    assert_eq!(crate::main_::program().run(&args, &mut read, &mut Vec::new()), 0);
    let read = String::from_utf8(read).unwrap();
    let id = read.split(r#"<p id=\""#).nth(1).unwrap()[..8].to_string();
    let title = r#"{"op":"document.set_properties","title":"New"}"#;
    for (format, good, bad) in [
        // A tracked paragraph.delete gives the revisions a way to join paragraphs.
        ("docx", r#"{"op":"paragraph.delete","at":["ID"]}"#, r#"{"op":"text.replace","at":"document","select":"absent","with":"x"}"#),
        ("pptx", title, r#"{"op":"object.delete","at":"slide1/s999"}"#),
        (
            "xlsx",
            r#"{"op":"range.set","at":"Sheet1!A1","values":[[1]]}"#,
            r#"{"op":"range.set","at":"Absent!A1","values":[[1]]}"#,
        ),
        ("vsdx", title, r#"{"op":"object.delete","at":"page0/s999"}"#),
    ] {
        let doc = at(&format!("in.{format}"));
        let out = at(&format!("out.{format}"));
        let head = if format == "docx" { r#""author":"A","change_mode":"track","# } else { "" };
        let good = good.replace("ID", &id);
        let edit = write(&dir, "edit.json", format!(r#"{{{head}"ops":[{good}]}}"#).as_bytes());
        let fail = write(&dir, "fail.json", format!(r#"{{{head}"ops":[{good},{bad}]}}"#).as_bytes());
        assert_eq!(run_frees(&[format, "read", &doc]), 0, "{format} read");
        assert_eq!(run_frees(&[format, "apply", &doc, &edit, "--dry-run"]), 0, "{format} dry run");
        assert_eq!(run_frees(&[format, "apply", &doc, &edit, "-o", &out]), 0, "{format} apply");
        assert_eq!(run_frees(&[format, "apply", &doc, &fail, "-o", &out]), 1, "{format} failing apply");
    }
}
