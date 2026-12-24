//! section.set_layout, header.set and header.delete beside what the
//! document already stores.
use crate::laws_test::{LAW_AUTHOR, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK, TempDir};

/// refused is the refusal of the operation ops run in mode on the
/// document at path ("code path"), or nothing.
fn refused(path: &str, mode: &str, ops: &str) -> String {
    match run_plan(path, path, mode, &format!("[{ops}]")) {
        Ok(()) => String::new(),
        Err(e) => {
            let d = refusal(&e).unwrap_or_else(|| panic!("{ops}: {e}"));
            format!("{} {}", d.code, d.path)
        }
    }
}

/// part is the member name of the document at path.
pub(crate) fn part(path: &str, name: &str) -> String {
    let pkg = opc::open(path).unwrap();
    String::from_utf8(pkg.part(name).unwrap().bytes().unwrap().to_vec()).unwrap()
}

/// A width and height are written as the plan gives them, whatever
/// orientation the section stores; a page size or an orientation turns
/// the page.
#[test]
fn set_layout_axes() {
    let letter = r#"<w:pgSz w:w="12240" w:h="15840"/>"#;
    let wide = r#"<w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/>"#;
    for (stored, fields, want) in [
        (
            letter,
            r#""width":792,"height":612"#,
            r#"<w:pgSz w:w="15840" w:h="12240"/>"#,
        ),
        (
            letter,
            r#""width":400,"height":600"#,
            r#"<w:pgSz w:w="8000" w:h="12000"/>"#,
        ),
        (
            wide,
            r#""width":400,"height":600"#,
            r#"<w:pgSz w:w="8000" w:h="12000" w:orient="landscape"/>"#,
        ),
        (
            letter,
            r#""width":400,"height":600,"orientation":"landscape""#,
            r#"<w:pgSz w:w="12000" w:h="8000" w:orient="landscape"/>"#,
        ),
        (letter, r#""orientation":"landscape""#, wide),
        (
            wide,
            r#""page_size":"a4""#,
            r#"<w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/>"#,
        ),
    ] {
        for mode in [TRACK, DIRECT] {
            let (_dir, path) = write_docx(&format!(
                r#"<w:p w14:paraId="0000000A"><w:pPr><w:sectPr>{stored}</w:sectPr></w:pPr></w:p>"#
            ));
            let op = format!(r#"{{"op":"section.set_layout","at":"section:0000000A",{fields}}}"#);
            assert_eq!(refused(&path, mode, &op), "", "{mode} {fields}");
            let got = part(&path, "/word/document.xml");
            assert!(got.contains(want), "{mode} {fields}: no {want} in\n{got}");
        }
    }
}

/// header_doc writes a document whose one section refers to a header of
/// the given kind holding body, with a settings part when settings is not
/// empty.
pub(crate) fn header_doc(kind: &str, body: &str, settings: &str) -> (TempDir, String) {
    let (dir, path) = write_docx(r#"<w:p w14:paraId="0000000A"/>"#);
    let types = "application/vnd.openxmlformats-officedocument.wordprocessingml.";
    let rels = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let ns = part(&path, "/word/document.xml");
    let ns = ns
        .split_once("<w:document")
        .unwrap()
        .1
        .split_once('>')
        .unwrap()
        .0;
    let mut overrides =
        format!(r#"<Override PartName="/word/header1.xml" ContentType="{types}header+xml"/>"#);
    let mut refs =
        format!(r#"<Relationship Id="rId1" Type="{rels}/header" Target="header1.xml"/>"#);
    let mut members = vec![("word/header1.xml", format!("<w:hdr{ns}>{body}</w:hdr>"))];
    if !settings.is_empty() {
        overrides += &format!(
            r#"<Override PartName="/word/settings.xml" ContentType="{types}settings+xml"/>"#
        );
        refs +=
            &format!(r#"<Relationship Id="rId2" Type="{rels}/settings" Target="settings.xml"/>"#);
        members.push(("word/settings.xml", settings.to_string()));
    }
    members.push((
        "word/_rels/document.xml.rels",
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{refs}</Relationships>"#
        ),
    ));
    for (name, from, to) in [
        (
            "[Content_Types].xml",
            "</Types>",
            format!("{overrides}</Types>"),
        ),
        ("_rels/.rels", "", String::new()),
        (
            "word/document.xml",
            "<w:sectPr/>",
            format!(
                r#"<w:sectPr><w:headerReference xmlns:r="{rels}" w:type="{kind}" r:id="rId1"/></w:sectPr>"#
            ),
        ),
    ] {
        let xml = part(&path, &format!("/{name}"));
        members.push((name, xml.replacen(from, &to, 1)));
    }
    let members: Vec<opc::ZipMember> = members
        .into_iter()
        .map(|(name, body)| opc::ZipMember {
            name: name.into(),
            body,
        })
        .collect();
    std::fs::write(&path, opc::build_zip(&members).unwrap()).unwrap();
    (dir, path)
}

/// A story laid out anew gives its last paragraph the new properties.
/// Another author's pending change of others there refuses the operation
/// at html in both modes; the same properties, and the author's own
/// pending change, do not.
#[test]
fn header_set_pending_change() {
    for (author, align, want) in [
        ("Bob", "center", "operation_failed ops[0].html"),
        ("Bob", "right", ""),
        (LAW_AUTHOR, "center", ""),
    ] {
        for mode in [TRACK, DIRECT] {
            let (_dir, path) = header_doc(
                "default",
                &format!(
                    r#"<w:p w14:paraId="0000AAAA"><w:pPr><w:jc w:val="right"/><w:pPrChange w:id="1" w:author="{author}" w:date="2020-01-01T00:00:00Z"><w:pPr/></w:pPrChange></w:pPr><w:r><w:t>old</w:t></w:r></w:p>"#
                ),
                "",
            );
            let p = format!(r#"<p style=\"text-align:{align}\">"#);
            let op =
                format!(r#"{{"op":"header.set","at":"section:1","html":"{p}one</p>{p}two</p>"}}"#);
            assert_eq!(refused(&path, mode, &op), want, "{mode} {author} {align}");
            let got = part(&path, "/word/header1.xml");
            let set = got.matches(&format!(r#"<w:jc w:val="{align}"/>"#)).count();
            assert_eq!(
                set,
                if want.is_empty() { 2 } else { 0 },
                "{mode} {author} {align}:\n{got}"
            );
        }
    }
}

/// A settings part that does not parse stops neither the deletion of the
/// last even-page header nor the save, and stays as it was.
#[test]
fn delete_even_header_damaged_settings() {
    let (_dir, path) = header_doc("even", r#"<w:p w14:paraId="0000AAAA"/>"#, "<w:settings");
    let op = r#"{"op":"header.delete","at":"section:1","kind":"even"}"#;
    assert_eq!(refused(&path, DIRECT, op), "");
    assert!(!part(&path, "/word/document.xml").contains("headerReference"));
    assert_eq!(part(&path, "/word/settings.xml"), "<w:settings");
}

/// An even-page header turns the document's even and odd headers on, in a
/// settings part it has or gets; a tracked one is refused only while they
/// are off.
#[test]
fn even_page_header() {
    const EVEN: &str =
        r#"{"op":"header.set","at":"section:final","kind":"even","html":"<p>Even</p>"}"#;
    const ON: &str = "w:evenAndOddHeaders";
    let (_dir, path) = write_docx("<w:p><w:r><w:t>Body</w:t></w:r></w:p><w:sectPr/>");
    let settings = |path: &str| part(path, "/word/settings.xml");
    assert_ne!(refused(&path, TRACK, EVEN), "", "tracked while off");
    assert_eq!(refused(&path, DIRECT, EVEN), "");
    assert!(settings(&path).contains(ON), "{}", settings(&path));
    assert_eq!(refused(&path, DIRECT, EVEN), "", "with the setting on");
    assert_eq!(refused(&path, TRACK, EVEN), "", "tracked while on");
    // Off by the document's own word, and on again.
    let off = r#"{"op":"document.set_even_odd_headers","even_and_odd":false}"#;
    assert_eq!(refused(&path, DIRECT, off), "");
    assert_eq!(refused(&path, DIRECT, EVEN), "", "settings part present");
    assert!(settings(&path).contains(ON), "{}", settings(&path));
}
