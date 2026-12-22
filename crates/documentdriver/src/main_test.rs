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
