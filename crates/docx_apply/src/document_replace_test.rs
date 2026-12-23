//! text.replace at "document": the text of every paragraph read shows.
use crate::boxcopies_test::two_copies;
use crate::damaged_packages_test::{open, with};
use crate::laws_test::{main_xml, read_file, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK};

/// BODY has the word old in a paragraph (twice) and a table cell,
/// and in deleted text.
const BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"><w:r><w:t>old and old</w:t></w:r><w:del w:id="9" w:author="B" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>old</w:delText></w:r></w:del></w:p>"#,
    r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="0000000B"><w:r><w:t>old</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    r#"<w:p w14:paraId="0000000C"><w:r><w:t>last</w:t></w:r></w:p>"#,
);

/// setup gives the document a header, a footnote and a comment with the word.
const SETUP: &str = r#"[
  {"op":"header.set","at":"section:1","html":"<p>old head</p>"},
  {"op":"text.insert","at":"0000000C","position":"after","html":"<footnote>old note</footnote>"},
  {"op":"comment.add","at":"0000000C","text":"old remark"}]"#;

/// replace runs text.replace of old at the document in mode, rest its other
/// fields, and is the document's file, or the refusal's "code path".
fn replace(mode: &str, rest: &str) -> Result<(laws::TempDir, String), String> {
    let (dir, path) = write_docx(BODY);
    run_plan(&path, &path, DIRECT, SETUP).unwrap();
    let op = format!(r#"[{{"op":"text.replace","at":"document",{rest}}}]"#);
    match run_plan(&path, &path, mode, &op) {
        Ok(_) => Ok((dir, path)),
        Err(e) => {
            let d = refusal(&e).unwrap_or_else(|| panic!("{rest}: {e}"));
            Err(format!("{} {}", d.code, d.path))
        }
    }
}

/// current is the text of every part of the document at path as it stands,
/// deleted text left out.
fn current(path: &str) -> String {
    let doc = docx_model::open_document(&read_file(path)).unwrap();
    let mut out = String::new();
    for part in doc.pkg.parts() {
        let Some(root) = doc.pkg.part(&part.name).and_then(|x| x.root()) else {
            continue;
        };
        root.walk(&mut |n| {
            if docx_model::is_w(n, "t") {
                out += &docx_model::text_content(n);
            }
            true
        });
    }
    out
}

/// Every match goes, in every story but the comments, and the text deleted
/// before stays.
#[test]
fn every_story() {
    for mode in [DIRECT, TRACK] {
        let (_dir, path) = replace(mode, r#""select":"old","with":"new","all":true"#).unwrap();
        let text = current(&path);
        for word in ["new head", "new note", "old remark"] {
            assert!(text.contains(word), "{mode}: no {word:?} in {text}");
        }
        assert_eq!(text.matches("old").count(), 1, "{mode}: {text}");
        assert_eq!(text.matches("new").count(), 5, "{mode}: {text}");
        let deleted = main_xml(&path).matches("old</w:delText>").count();
        assert_eq!(deleted, if mode == TRACK { 4 } else { 1 }, "{mode}");
    }
}

/// occurrence counts through the document, the body first.
#[test]
fn one_of_several() {
    let (_dir, path) = replace(DIRECT, r#""select":"old","with":"new","occurrence":3"#).unwrap();
    let xml = main_xml(&path);
    assert!(
        xml.contains("old and old") && xml.contains("<w:t>new</w:t>"),
        "{xml}"
    );
    for (rest, want) in [
        (r#""select":"old","with":"new""#, "ambiguous ops[0].select"),
        (r#""select":"none","with":"new""#, "not_found ops[0].select"),
        (
            r#""select":"old","with":"new","occurrence":6"#,
            "not_found ops[0].occurrence",
        ),
    ] {
        assert_eq!(replace(DIRECT, rest).err().as_deref(), Some(want), "{rest}");
    }
}

/// A text box stored twice changes in both copies, and counts once.
#[test]
fn both_copies_of_a_text_box() {
    let p = r#"<w:p w14:paraId="0000001A"><w:r><w:t>old</w:t></w:r></w:p>"#;
    let body = format!(
        r#"<w:p w14:paraId="0000000A">{}</w:p>"#,
        two_copies(1, p, p)
    );
    let (_dir, path) = write_docx(&body);
    let op = r#"[{"op":"text.replace","at":"document","select":"old","with":"new"}]"#;
    run_plan(&path, &path, DIRECT, op).unwrap();
    let xml = main_xml(&path);
    assert_eq!(
        (
            xml.matches("old").count(),
            xml.matches("<w:t>new</w:t>").count()
        ),
        (0, 2),
        "{xml}"
    );
}

/// The occurrences are counted in the order find searches: the body, its
/// text boxes, the header and footer of each section, then the notes by
/// their first reference, whatever the order of the parts in the package.
#[test]
fn occurrences_are_finds_matches() {
    let boxed = r#"<w:p w14:paraId="0000001A"><w:r><w:t>old box</w:t></w:r></w:p>"#;
    let body = format!(
        r#"<w:p w14:paraId="0000000A">{}<w:r><w:t>old a</w:t></w:r></w:p>{BODY_REST}"#,
        two_copies(1, boxed, boxed)
    );
    let (_dir, src) = write_docx(&body);
    let setup = r#"[
      {"op":"footer.set","at":"section:1","html":"<p>old foot</p>"},
      {"op":"text.insert","at":"0000000C","position":"after","html":"<endnote>old end</endnote>"},
      {"op":"text.insert","at":"0000000C","position":"after","html":"<footnote>old second</footnote>"},
      {"op":"text.insert","at":"0000000B","position":"after","html":"<footnote>old first</footnote>"},
      {"op":"header.set","at":"section:1","html":"<p>old head</p>"}]"#;
    run_plan(&src, &src, DIRECT, setup).unwrap();
    let found = |path: &str| -> Vec<String> {
        let req = docx_read::FindRequest {
            query: "old".into(),
            ..Default::default()
        };
        let res = docx_read::find(&read_file(path), &req, &Default::default()).unwrap();
        let text = docx_read::encode_result(res, false).unwrap();
        let texts = text.split(r#""text":""#).skip(1);
        texts
            .map(|t| t.split('"').next().unwrap().to_string())
            .collect()
    };
    let all = found(&src);
    let order = [
        "old a",
        "old b",
        "old box",
        "old head",
        "old foot",
        "old first",
        "old second",
        "old end",
    ];
    let words = |t: &String| t.trim_matches([' ', '\u{FFFC}']).to_string();
    assert_eq!(all.iter().map(words).collect::<Vec<_>>(), order);
    for (i, text) in all.iter().enumerate() {
        let dir = laws::TempDir::new();
        let out = dir.file("out.docx");
        let op = format!(
            r#"[{{"op":"text.replace","at":"document","select":"old","with":"new","occurrence":{}}}]"#,
            i + 1
        );
        run_plan(&src, &out, DIRECT, &op).unwrap();
        let mut left = all.clone();
        left.remove(i);
        assert_eq!(found(&out), left, "{text}");
    }
}

/// BODY_REST is two paragraphs with the word.
const BODY_REST: &str = concat!(
    r#"<w:p w14:paraId="0000000B"><w:r><w:t>old b</w:t></w:r></w:p>"#,
    r#"<w:p w14:paraId="0000000C"><w:r><w:t>last</w:t></w:r></w:p>"#,
);

/// Text in a paragraph stored without an id, which find lists no match in,
/// refuses the whole replacement and names the part; other text does not.
#[test]
fn paragraphs_without_an_id() {
    let (dir, src) = write_docx(r#"<w:p w14:paraId="0000000A"><w:r><w:t>old a</w:t></w:r></w:p>"#);
    let out = dir.file("out.docx");
    let head = r#"[{"op":"header.set","at":"section:1","html":"<p>old head, own</p>"}]"#;
    run_plan(&src, &src, DIRECT, head).unwrap();
    let pkg = open(&src);
    let name = pkg.names().into_iter().find(|n| n.contains("header"));
    let name = name.unwrap();
    let xml = String::from_utf8(pkg.part(&name).unwrap().bytes().unwrap()).unwrap();
    let (before, rest) = xml.split_once(r#" w14:paraId=""#).unwrap();
    let xml = format!("{before}{}", &rest[9..]);
    let (_dir, src) = with(&src, &name[1..], xml.as_bytes());
    let op = |select: &str| {
        format!(r#"[{{"op":"text.replace","at":"document","select":"{select}","with":"new"}}]"#)
    };
    for mode in [DIRECT, TRACK] {
        for select in ["old", "own"] {
            let err = run_plan(&src, &out, mode, &op(select)).unwrap_err();
            let d = refusal(&err).unwrap();
            assert_eq!((&*d.code, &*d.path), ("operation_failed", "ops[0].at"));
            assert!(err.to_string().contains(&name), "{err}");
        }
    }
    run_plan(&src, &out, DIRECT, &op("a")).unwrap_err(); // "head" has it
    run_plan(&src, &out, DIRECT, &op("ld a")).unwrap();
    assert!(main_xml(&out).contains("new"));
}
