//! Edits of documents whose relationships, content types or markers are
//! damaged: which code each operation gives, and where.
use crate::laws_test::{main_xml, read_file, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK, TempDir};

const BROKEN: &[u8] = b"<Relationships><Rel";
const BODY: &str = r#"<w:p w14:paraId="0000000A"><w:r><w:t>one two</w:t></w:r></w:p>"#;
const INSERT: &str = r#"[{"op":"text.replace","at":"0000000A","select":"two","with":"three"}]"#;
const HEADER: &str = r#"[{"op":"header.set","at":"section:1","html":"<p>Top</p>"}]"#;

/// open is the package at path.
pub(crate) fn open(path: &str) -> std::rc::Rc<opc::Package> {
    opc::open_bytes(&read_file(path), opc::default_limits()).unwrap()
}

/// with is the package at path with the part name set to body.
pub(crate) fn with(path: &str, name: &str, body: &[u8]) -> (TempDir, String) {
    let p = open(path);
    let mut members: std::collections::BTreeMap<String, Vec<u8>> = p
        .names()
        .iter()
        .map(|n| (n[1..].to_string(), p.part(n).unwrap().bytes().unwrap()))
        .collect();
    members.insert(name.into(), body.into());
    let dir = TempDir::new();
    let out = dir.file("damaged.docx");
    let members = members.iter().map(|(n, b)| (n.as_str(), b.as_slice()));
    std::fs::write(&out, opc::build_zip_of(members).unwrap()).unwrap();
    (dir, out)
}

/// outcome applies ops to src in mode: the refusal's code, path and what is
/// wrong (message and detail), or empty ones when it saves.
fn outcome(src: &str, mode: &str, ops: &str) -> [String; 3] {
    let dir = TempDir::new();
    let Err(err) = run_plan(src, &dir.file("out.docx"), mode, ops) else {
        return Default::default();
    };
    let d = refusal(&err).unwrap_or_else(|| panic!("no refusal: {err}"));
    [d.code, d.path, format!("{} {}", d.message, d.detail)]
}

/// The package's own relationships lead to the main part: unreadable, there
/// is no document.
#[test]
fn package_relationships() {
    let (_dir, src) = write_docx(BODY);
    let (_dir, src) = with(&src, "_rels/.rels", BROKEN);
    for mode in [DIRECT, TRACK] {
        for ops in [INSERT, HEADER] {
            let [code, path, why] = outcome(&src, mode, ops);
            assert_eq!((&*code, &*path), ("source_invalid", ""), "{why}");
            assert!(why.contains("/_rels/.rels is not well-formed XML"), "{why}");
        }
    }
}

/// Content types that cannot be read stop only an operation that registers a
/// part; another saves and copies them through.
#[test]
fn content_types() {
    let (_dir, src) = write_docx(BODY);
    let broken = b"<Types><Def";
    let (_dir, src) = with(&src, "[Content_Types].xml", broken);
    for mode in [DIRECT, TRACK] {
        let [code, path, why] = outcome(&src, mode, HEADER);
        assert_eq!((&*code, &*path), ("unreadable_target", "ops[0]"), "{why}");
        assert!(why.contains("/[Content_Types].xml"), "{why}");
        let dir = TempDir::new();
        let out = dir.file("out.docx");
        run_plan(&src, &out, mode, INSERT).unwrap();
        let kept = open(&out);
        let kept = kept.part("/[Content_Types].xml").unwrap().bytes().unwrap();
        assert_eq!(kept, broken);
    }
}

/// The main part's relationships that cannot be read stop an operation that
/// needs them, and name the part; an edit of the text itself saves and
/// copies them through.
#[test]
fn part_relationships() {
    const RELS: &str = "word/_rels/document.xml.rels";
    let (_dir, src) = write_docx(&format!(
        r#"{BODY}<w:p w14:paraId="0000000B"><w:r><w:t>x</w:t></w:r></w:p>"#
    ));
    let (_dir, src) = with(&src, RELS, BROKEN);
    let [code, path, why] = outcome(&src, DIRECT, HEADER);
    assert_eq!((&*code, &*path), ("unreadable_target", "ops[0]"), "{why}");
    assert!(
        why.contains(&format!("/{RELS} is not well-formed XML")),
        "{why}"
    );
    for ops in [
        INSERT,
        r#"[{"op":"text.format","at":"0000000A","select":"one","bold":true}]"#,
        r#"[{"op":"section.set_margins","at":"section:1","top":36}]"#,
        r#"[{"op":"paragraph.delete","at":["0000000A"]}]"#,
    ] {
        let dir = TempDir::new();
        let out = dir.file("out.docx");
        run_plan(&src, &out, DIRECT, ops).unwrap_or_else(|e| panic!("{ops}: {e}"));
        let kept = open(&out);
        let kept = kept.part(&format!("/{RELS}")).unwrap().bytes().unwrap();
        assert_eq!(kept, BROKEN, "{ops}");
    }
}

/// A bookmark whose end stands beside the body is refused at the bookmark.
#[test]
fn bookmark_end_beside_the_body() {
    let (_dir, src) = write_docx(&format!(
        r#"<w:p w14:paraId="0000000B"><w:bookmarkStart w:id="1" w:name="B"/><w:r><w:t>x</w:t></w:r></w:p>{BODY}"#
    ));
    let xml = main_xml(&src).replace("</w:body>", r#"</w:body><w:bookmarkEnd w:id="1"/>"#);
    let (_dir, src) = with(&src, "word/document.xml", xml.as_bytes());
    for ops in [
        r#"[{"op":"bookmark.move","at":"bookmark:B","to":"0000000A"}]"#,
        r#"[{"op":"bookmark.delete","at":"bookmark:B"}]"#,
    ] {
        let [code, path, why] = outcome(&src, DIRECT, ops);
        assert_eq!(
            (&*code, &*path),
            ("unreadable_target", "ops[0].at"),
            "{why}"
        );
        assert!(why.contains("w:bookmarkEnd"), "{why}");
    }
}

/// Section settings in a run are refused at the section.
#[test]
fn section_settings_in_a_run() {
    let (_dir, src) =
        write_docx(r#"<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t><w:sectPr/></w:r></w:p>"#);
    for ops in [
        HEADER,
        r#"[{"op":"section.set_margins","at":"section:1","top":36}]"#,
        r#"[{"op":"section.set_first_page","at":"section:1","enabled":true}]"#,
    ] {
        for mode in [DIRECT, TRACK] {
            let [code, path, why] = outcome(&src, mode, ops);
            assert_eq!(
                (&*code, &*path),
                ("unreadable_target", "ops[0].at"),
                "{why}"
            );
            assert!(why.contains("stand in w:r"), "{why}");
        }
    }
}

/// Content beside a block that stands where the format has none is refused at
/// the block, and a tracked change of properties that hold a paragraph at the
/// operation.
#[test]
fn misplaced_blocks() {
    let p = |id: &str| format!(r#"<w:p w14:paraId="{id}"/>"#);
    let (_dir, src) = write_docx(&format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid><w:customXml w:element="e">{}</w:customXml><w:tr><w:tc><w:tcPr>{}</w:tcPr>{}</w:tc></w:tr></w:tbl>{}"#,
        p("0000000A"),
        p("0000000B"),
        p("0000000C"),
        p("0000000D"),
    ));
    let insert = r#"[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x"}]"#;
    let [code, path, why] = outcome(&src, DIRECT, insert);
    assert_eq!(
        (&*code, &*path),
        ("unreadable_target", "ops[0].at"),
        "{why}"
    );
    let fill = r##"[{"op":"cell.format","at":"table:1/row:1/cell:1","fill":"#ABCDEF"}]"##;
    let [code, path, why] = outcome(&src, TRACK, fill);
    assert_eq!((&*code, &*path), ("unreadable_target", "ops[0]"), "{why}");
    assert!(why.contains("w:p in w:tcPr"), "{why}");
}

/// A header whose part has another root cannot be read or written, and can be
/// deleted.
#[test]
fn header_root() {
    let (_dir, src) = write_docx(BODY);
    let dir = TempDir::new();
    let made = dir.file("made.docx");
    run_plan(&src, &made, DIRECT, HEADER).unwrap();
    let (_dir, src) = with(&made, "word/header1.xml", b"<Relationships/>");
    for mode in [DIRECT, TRACK] {
        let [code, path, why] = outcome(&src, mode, HEADER);
        assert_eq!((&*code, &*path), ("unreadable_target", "ops[0].at"));
        assert!(why.contains("no w:hdr or w:ftr root"), "{why}");
    }
    let delete = r#"[{"op":"header.delete","at":"section:1"}]"#;
    assert_eq!(outcome(&src, DIRECT, delete), [""; 3]);
}

/// A section property the schema does not have stays where it is, and what
/// an operation adds goes to its own place among the known ones.
#[test]
fn unknown_section_property() {
    let (_dir, src) = write_docx(BODY);
    let odd = r#"<w:sectPr><w:zzz w:val="1"/><w:pgSz w:w="12240" w:h="15840"/></w:sectPr>"#;
    let xml = main_xml(&src).replace("<w:sectPr/>", odd);
    let (_dir, src) = with(&src, "word/document.xml", xml.as_bytes());
    for mode in [DIRECT, TRACK] {
        let dir = TempDir::new();
        let out = dir.file("out.docx");
        run_plan(&src, &out, mode, HEADER).unwrap();
        let xml = main_xml(&out);
        let at = |s: &str| xml.find(s).unwrap_or_else(|| panic!("{mode} {s}: {xml}"));
        assert!(at("<w:headerReference") < at("<w:pgSz"), "{xml}");
        assert_eq!(xml.matches(r#"<w:zzz w:val="1"/>"#).count(), 1, "{xml}");
    }
}

/// A paragraph beside the body is shown, and nothing can be put next to it:
/// the document element holds one body.
#[test]
fn paragraph_outside_the_body() {
    let (_dir, src) = write_docx(BODY);
    let outside = r#"<w:p w14:paraId="0000000F"><w:r><w:t>out</w:t></w:r></w:p></w:document>"#;
    let xml = main_xml(&src).replace("</w:document>", outside);
    let (_dir, src) = with(&src, "word/document.xml", xml.as_bytes());
    let op = r#"[{"op":"paragraph.insert","at":"0000000F","position":"after","html":"x"}]"#;
    for mode in [DIRECT, TRACK] {
        let [code, path, why] = outcome(&src, mode, op);
        assert_eq!(
            (&*code, &*path),
            ("unreadable_target", "ops[0].at"),
            "{why}"
        );
        assert!(why.contains("w:document"), "{why}");
    }
}

/// A replacement in a paragraph beside the body is refused at that paragraph
/// before anything is written; one of the whole document passes it by, as
/// find does.
#[test]
fn paragraph_beside_the_body() {
    let (_dir, src) = write_docx(BODY);
    let stray = r#"</w:body><w:p w14:paraId="0000000F"><w:r><w:t>two</w:t></w:r></w:p>"#;
    let xml = main_xml(&src).replace("</w:body>", stray);
    let (_dir, src) = with(&src, "word/document.xml", xml.as_bytes());
    for mode in [DIRECT, TRACK] {
        for ops in [
            r#"[{"op":"text.replace","at":"0000000F","select":"two","with":"three"}]"#,
            r#"[{"op":"paragraph.replace","at":"0000000F","html":"<p>three</p>"}]"#,
        ] {
            let [code, path, why] = outcome(&src, mode, ops);
            assert_eq!(
                (&*code, &*path),
                ("unreadable_target", "ops[0].at"),
                "{why}"
            );
            assert!(why.contains("it stands in w:document"), "{why}");
        }
        let all = r#"[{"op":"text.replace","at":"document","select":"two","with":"three"}]"#;
        assert_eq!(outcome(&src, mode, all)[0], "");
    }
}
