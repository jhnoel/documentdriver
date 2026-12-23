use crate::util_test::*;
use crate::*;
use gostd::errors::PathError;
use gostd::{Error, ErrorValue};
use ooxml_ctypes as ctypes;

const RELS: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
const TYPES: &str =
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#;
const STRICT_MAIN: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";
const DOCM: &str = "application/vnd.ms-word.document.macroEnabled.main+xml";

fn rel(id: &str, typ: &str, target: &str, rest: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{typ}" Target="{target}"{rest}/>"#)
}

fn over(part: &str, typ: &str) -> String {
    format!(r#"<Override PartName="{part}" ContentType="{typ}"/>"#)
}

fn file(name: &str, ms: &[(&str, &str)]) -> String {
    temp_file(name, &zip_of(ms))
}

/// A package with these package relationships and content types. Its part
/// /main/part.xml is not XML: recognition reads no document part.
fn pkg_file(name: &str, rels: &str, types: &str) -> String {
    file(
        name,
        &[
            ("[Content_Types].xml", &format!("{TYPES}{types}</Types>")),
            ("_rels/.rels", &format!("{RELS}{rels}</Relationships>")),
            ("main/part.xml", "never read"),
        ],
    )
}

/// Every main content type of the generated table gives its format,
/// through either relationship type, whatever the file is called, and by a
/// Default as by an Override.
#[test]
fn table() {
    let want = [
        (ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN, "docx"),
        (ctypes::CT_PRESENTATIONML_PRESENTATION_MAIN, "pptx"),
        (ctypes::CT_PRESENTATIONML_TEMPLATE_MAIN, "pptx"),
        (ctypes::CT_SPREADSHEETML_SHEET_MAIN, "xlsx"),
        (ctypes::CT_SPREADSHEETML_TEMPLATE_MAIN, "xlsx"),
        (ctypes::CTMS_EXCEL_SHEET_MACRO_ENABLED_MAIN, "xlsx"),
        (ctypes::CTMS_EXCEL_TEMPLATE_MACRO_ENABLED_MAIN, "xlsx"),
        (ctypes::CTMS_VISIO_DRAWING_MAIN, "vsdx"),
        (ctypes::CTMS_VISIO_DRAWING_MACRO_ENABLED_MAIN, "vsdx"),
    ];
    assert_eq!(ctypes::main_formats().len(), want.len());
    for (ct, format) in want {
        let r = if format == "vsdx" {
            ctypes::REL_DOCUMENT
        } else {
            ctypes::REL_OFFICE_DOCUMENT
        };
        let by_override = pkg_file(
            "named.docx",
            &rel("rId1", r, "main/part.xml", ""),
            &over("/main/part.xml", ct),
        );
        let default = format!(r#"<Default Extension="xml" ContentType="{ct}"/>"#);
        let by_default = pkg_file("named.txt", &rel("rId1", r, "/main/part.xml", ""), &default);
        for path in [by_override, by_default] {
            assert_eq!(recognise(&path).unwrap(), format, "{ct}");
        }
    }
    let docx = over("/main/part.xml", ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN);
    let strict = pkg_file(
        "s.docx",
        &rel("rId1", STRICT_MAIN, "main/part.xml", ""),
        &docx,
    );
    assert_eq!(recognise(&strict).unwrap(), "docx");
}

/// The explanation of the first error in e's chain that has one.
fn explain(e: &Error) -> String {
    e.with_as(|e: &OpenError| e.explain())
        .or_else(|| e.with_as(|e: &UnrecognisedError| e.explain()))
        .or_else(|| e.with_as(|e: &MainPartError| e.explain()))
        .or_else(|| e.with_as(|e: &LimitError| e.explain()))
        .flatten()
        .unwrap_or_else(|| panic!("{e}: want an explained error"))
}

/// A file that is not a usable package is opc's error; a usable one whose
/// format cannot be stated is an UnrecognisedError, whose words end in the
/// remedy.
#[test]
fn refusals() {
    let main = "main/part.xml";
    let office = rel("rId1", ctypes::REL_OFFICE_DOCUMENT, main, "");
    let typed = over("/main/part.xml", ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN);
    let rels = format!("{RELS}{office}</Relationships>");
    let with_types = |types: &str| {
        file(
            "in.docx",
            &[
                ("[Content_Types].xml", types),
                ("_rels/.rels", &rels),
                (main, "<a/>"),
            ],
        )
    };
    let twice = |typ| format!("{office}{}", rel("rId2", typ, main, ""));
    let external = rel(
        "rId1",
        ctypes::REL_OFFICE_DOCUMENT,
        "http://example.com/a",
        r#" TargetMode="External""#,
    );
    let mut compound = COMPOUND_MAGIC.to_vec();
    compound.resize(512, 0);
    let many: Vec<_> = (0..20001)
        .map(|i| ZipMember {
            name: format!("x/{i}.xml"),
            body: "<a/>".into(),
        })
        .collect();
    let unrecognised = [
        (
            pkg_file("in.docm", &office, &over("/main/part.xml", DOCM)),
            format!("the main part's content type is `{DOCM}`, which is not one this tool knows; name the format"),
        ),
        (
            file("in.docx", &[("_rels/.rels", &rels), (main, "<a/>")]),
            "the package has no content types stream /[Content_Types].xml; name the format".into(),
        ),
        (with_types("<Types"), "the content types stream /[Content_Types].xml is not well-formed XML (line 1: ".into()),
        (
            with_types(r#"<x xmlns="y"/>"#),
            "the content types stream /[Content_Types].xml has the root <x>, not Types; name the format".into(),
        ),
        (
            pkg_file("in.docx", &office, ""),
            "the content types stream /[Content_Types].xml gives the main part /main/part.xml no type; name the format".into(),
        ),
    ];
    for (path, want) in unrecognised {
        let why = explained::<UnrecognisedError>(&recognise(&path).unwrap_err());
        assert!(
            why.starts_with(&format!("cannot recognise the format of {path}: {want}")),
            "{why}"
        );
        assert!(why.ends_with("; name the format"), "{why}");
    }
    let unusable = [
        (
            file("in.docx", &[("word/document.xml", "<a/>")]),
            "the package names no main document",
        ),
        (
            pkg_file(
                "in.docx",
                &rel("rId1", ctypes::REL_STYLES, main, ""),
                &typed,
            ),
            "the package names no main document",
        ),
        (
            pkg_file("in.docx", &external, &typed),
            "the package names no main document",
        ),
        (
            pkg_file("in.docx", &twice(ctypes::REL_OFFICE_DOCUMENT), &typed),
            "the package has 2 main-document relationships; it may have one",
        ),
        (
            pkg_file("in.docx", &twice(ctypes::REL_DOCUMENT), &typed),
            "the package has 2 main-document relationships; it may have one",
        ),
        (
            pkg_file(
                "in.docx",
                &rel("rId1", ctypes::REL_OFFICE_DOCUMENT, "main/gone.xml", ""),
                &typed,
            ),
            "the package has no main document part: its relationship names /main/gone.xml, which is not in the package",
        ),
        (
            temp_file("text.docx", b"not a package, just text\n"),
            "the file is not a zip package",
        ),
        (
            temp_file("compound.docx", &compound),
            "the file is not a zip package but an OLE compound file: a legacy binary Office file, or an encrypted or password-protected one",
        ),
        (
            temp_file("many.docx", &build_zip(&many).unwrap()),
            "the package exceeds a safety limit: 20001 zip entries (limit 20000)",
        ),
    ];
    for (path, want) in unusable {
        let err = recognise(&path).unwrap_err();
        assert!(err.find::<UnrecognisedError>().is_none(), "{err}");
        assert_eq!(explain(&err), want);
    }
    for path in [temp_dir() + "/absent.docx", temp_dir()] {
        let err = recognise(&path).unwrap_err();
        assert!(
            err.downcast_ref::<PathError>().is_some(),
            "{path}: {err}, want the file system's error"
        );
    }
}

/// A content type is the document's text, so a message shows only the
/// start of a very long one.
#[test]
fn long_type() {
    let typed = over("/main/part.xml", &"é".repeat(1 << 16));
    let path = pkg_file(
        "in.docx",
        &rel("rId1", ctypes::REL_OFFICE_DOCUMENT, "main/part.xml", ""),
        &typed,
    );
    let why = explained::<UnrecognisedError>(&recognise(&path).unwrap_err());
    assert!(
        why.len() <= 1000 + path.len() && !why.contains('\u{fffd}'),
        "{} bytes",
        why.len()
    );
}

/// StatesOther names the format the package states when it is not the one
/// asked for, and is empty when it is, or when the package states none.
#[test]
fn agrees_with_states() {
    for (ct, kind, want) in [
        (
            ctypes::CT_SPREADSHEETML_SHEET_MAIN,
            "document",
            "the package states its main part is a spreadsheet workbook (xlsx)",
        ),
        (ctypes::CT_SPREADSHEETML_SHEET_MAIN, "workbook", ""),
        (
            ctypes::CT_PRESENTATIONML_PRESENTATION_MAIN,
            "workbook",
            "the package states its main part is a presentation (pptx)",
        ),
        (
            ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN,
            "presentation",
            "the package states its main part is a word-processing document (docx)",
        ),
        (DOCM, "workbook", ""),
    ] {
        let path = pkg_file(
            "in.docx",
            &rel("rId1", ctypes::REL_OFFICE_DOCUMENT, "main/part.xml", ""),
            &over("/main/part.xml", ct),
        );
        assert_eq!(
            must_open(&path).states_other(kind),
            want,
            "{ct} for a {kind}"
        );
    }
}

/// The seeds of Go's FuzzRecognise: a format is named only when the
/// main-part resolver finds one part.
#[test]
fn fuzz_seeds() {
    let rels = format!(
        "{RELS}{}</Relationships>",
        rel("rId1", ctypes::REL_OFFICE_DOCUMENT, "main/part.xml", "")
    );
    let types = format!(
        "{TYPES}{}</Types>",
        over("/main/part.xml", ctypes::CT_SPREADSHEETML_SHEET_MAIN)
    );
    let two = rel("rId2", ctypes::REL_DOCUMENT, "", "") + "</Relationships>";
    for (rels, types, want) in [
        (rels.clone(), types.as_str(), Some("xlsx")),
        (
            rels.replacen("\"main/part.xml\"", "\"../../main/PART.xml#x\"", 1),
            &types,
            Some("xlsx"),
        ),
        (rels.replacen("</Relationships>", &two, 1), &types, None),
        (rels.clone(), "<x/>", None),
        ("PK\x05\x06".into(), "", None),
    ] {
        let zip = zip_of(&[
            ("[Content_Types].xml", types),
            ("_rels/.rels", &rels),
            ("main/part.xml", "x"),
        ]);
        assert_eq!(
            recognise(&temp_file("in.docx", &zip)).ok().as_deref(),
            want,
            "{rels}"
        );
        assert!(recognise(&temp_file("in.docx", rels.as_bytes())).is_err());
        if want.is_some() {
            let p = open_mem(&zip);
            let name = p
                .main_part(
                    MAIN_DOCUMENT,
                    &[ctypes::REL_OFFICE_DOCUMENT, ctypes::REL_DOCUMENT],
                )
                .unwrap();
            assert!(p.has(&name));
        }
    }
}
