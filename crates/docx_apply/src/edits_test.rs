//! What single operations write or refuse, on small documents made for the
//! purpose.
use crate::laws_test::{main_xml, read_file, refusal, run_plan, run_text, view_opt, write_docx};
use crate::*;
use laws::{DIRECT, TRACK, TempDir};

/// after commits ops (a JSON array) in mode on a new document holding body,
/// and returns it.
fn after(body: &str, mode: &str, ops: &str) -> gostd::Result<(TempDir, String)> {
    let doc = write_docx(body);
    run_plan(&doc.1, &doc.1, mode, ops)?;
    Ok(doc)
}

/// cell.split refuses a cell over more columns than a table may have, or of
/// more grid cells than one split writes.
#[test]
fn cell_split_limits() {
    let table = |span: i32, rows: usize| {
        let row = |merge: &str| {
            format!(
                r#"<w:tr><w:tc><w:tcPr><w:gridSpan w:val="{span}"/>{merge}</w:tcPr><w:p/></w:tc></w:tr>"#
            )
        };
        let merged = r#"<w:vMerge w:val="restart"/>"#;
        format!(
            "<w:tbl><w:tblPr/><w:tblGrid/>{}{}</w:tbl><w:p/>",
            row(if rows > 1 { merged } else { "" }),
            row("<w:vMerge/>").repeat(rows - 1)
        )
    };
    let split = |body: String| {
        after(
            &body,
            DIRECT,
            r#"[{"op":"cell.split","at":"table:1/row:1/cell:1"}]"#,
        )
    };
    for (body, message) in [
        (
            table(1001, 1),
            "the table would have more than 1000 columns",
        ),
        (
            table(1000, 101),
            "table:1/row:1/cell:1 would split into more than 100000 cells",
        ),
    ] {
        let d = refusal(&split(body).err().expect("a refusal")).expect("a refusal");
        assert_eq!(
            (&*d.code, &*d.path, &*d.message),
            ("operation_failed", "ops[0].at", message)
        );
    }
    let (_dir, path) = split(table(1000, 1)).unwrap();
    assert_eq!(main_xml(&path).matches("<w:tc>").count(), 1000);
}

/// A property-change record holds the plan's author as its value, whatever
/// characters it has, on a paragraph an operation formats and on one that
/// takes the properties of the paragraph after it.
#[test]
fn author_in_records() {
    const AUTHOR: &str = r#"An"n" w:date="<x>&'"#;
    let body = r#"<w:p w14:paraId="0000000A"><w:pPr><w:jc w:val="left"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p w14:paraId="0000000B"><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#;
    for op in [
        r#"{"op":"paragraph.format","at":["0000000A"],"alignment":"center"}"#,
        r#"{"op":"paragraph.delete","at":["0000000B"]}"#,
    ] {
        let (_dir, path) = write_docx(body);
        let plan = format!(
            r#"{{"base":"{}","author":{},"change_mode":"track","ops":[{op}]}}"#,
            docx_read::source_hash(&read_file(&path)),
            gostd::fmt::q(AUTHOR)
        );
        let r = run_text(
            &path,
            &plan,
            Options {
                commit: true,
                now: "2026-01-01T00:00:00Z".into(),
                view: view_opt(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r.outcome, COMMITTED, "{op}: {:?}", r.diagnostic);
        let doc = docx_model::open_document(&read_file(&path)).unwrap();
        let mut authors = Vec::new();
        doc.xml.root().unwrap().walk(&mut |n| {
            if docx_model::is_w(n, "pPrChange") {
                authors.push(docx_model::attr_or(n, "author").into_owned());
            }
            true
        });
        assert_eq!(authors, [AUTHOR], "{op}: {}", main_xml(&path));
    }
}

/// A bookmark keeps the name the document gives it when it moves, a name
/// with a quote included.
#[test]
fn move_quoted_bookmark() {
    let (_dir, path) = after(
        r#"<w:p w14:paraId="0000000A"><w:bookmarkStart w:id="4" w:name="a&quot;b"/><w:r><w:t>a</w:t></w:r><w:bookmarkEnd w:id="4"/></w:p><w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>"#,
        DIRECT,
        r#"[{"op":"bookmark.move","at":"bookmark:a\"b","to":"0000000B"}]"#,
    )
    .unwrap();
    let got = main_xml(&path);
    let want = r#"<w:p w14:paraId="0000000B"><w:bookmarkStart w:id="4" w:name="a&quot;b"/>"#;
    assert!(got.contains(want), "the bookmark did not move whole: {got}");
}

/// A <p> that takes a paragraph's style away still applies its own CSS.
#[test]
fn replacement_css_without_the_style() {
    for (mode, record) in [
        (DIRECT, ""),
        (
            TRACK,
            r#"<w:pPrChange w:id="1" w:author="Law Author" w:date="2026-01-01T00:00:00Z"><w:pPr><w:pStyle w:val="Heading1"/></w:pPr></w:pPrChange>"#,
        ),
    ] {
        let (_dir, path) = after(
            r#"<w:p w14:paraId="0000000A"><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Head</w:t></w:r></w:p>"#,
            mode,
            r#"[{"op":"paragraph.replace","at":"0000000A","html":"<p style=\"text-align:center\">Head</p>"}]"#,
        )
        .unwrap();
        let got = main_xml(&path);
        let want = format!(r#"<w:pPr><w:jc w:val="center"/>{record}</w:pPr>"#);
        assert!(got.contains(&want), "{mode}: {got}");
    }
}

/// With the largest 64-bit id in use, a new bookmark takes the smallest
/// unused one; at the end of the 32-bit range too.
#[test]
fn bookmark_id_after_the_largest() {
    for (top, id) in [
        (i64::MAX, 1),
        (i32::MAX.into(), 1),
        (i64::from(i32::MAX) - 1, i32::MAX),
    ] {
        let (_dir, path) = after(
            &format!(
                r#"<w:p w14:paraId="0000000A"><w:bookmarkStart w:id="0" w:name="a"/><w:bookmarkEnd w:id="0"/><w:bookmarkStart w:id="{top}" w:name="b"/><w:bookmarkEnd w:id="{top}"/></w:p>"#
            ),
            DIRECT,
            r#"[{"op":"bookmark.add","at":"0000000A","name":"c"}]"#,
        )
        .unwrap();
        let got = main_xml(&path);
        let want = format!(r#"<w:bookmarkStart w:id="{id}" w:name="c"/>"#);
        assert!(got.contains(&want), "after {top}: {got}");
    }
}

/// The section a paragraph is in ends at the next boundary, inside a
/// content control too, and a new boundary copies that one.
#[test]
fn boundary_inside_a_content_control() {
    let sect = |id: &str, width: i32| {
        format!(
            r#"<w:p w14:paraId="{id}"><w:pPr><w:sectPr><w:pgSz w:w="{width}" w:h="200"/></w:sectPr></w:pPr></w:p>"#
        )
    };
    let body = format!(
        r#"<w:p w14:paraId="0000000A"/><w:p w14:paraId="0000000B"/><w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>{}"#,
        sect("0000000C", 100),
        sect("0000000D", 300)
    );
    let (_dir, path) = after(
        &body,
        DIRECT,
        r#"[{"op":"section.set_boundary","at":"0000000B"}]"#,
    )
    .unwrap();
    let got = main_xml(&path);
    assert!(got.contains(&sect("0000000B", 100)), "{got}");
}
