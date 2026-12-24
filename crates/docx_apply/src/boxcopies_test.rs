//! Text boxes that Word stores twice: an edit of the copy read shows
//! reaches the other, or the result says why not.
use crate::laws_test::{listing, read_file, run_text, view_opt, write_docx};
use crate::*;
use docx_model::BoxCopy;
use laws::{DIRECT, TRACK};

/// para is a paragraph with an id and a text, then the runs in more.
pub(crate) fn para(id: &str, text: &str, more: &str) -> String {
    format!(r#"<w:p w14:paraId="{id}"><w:r><w:t>{text}</w:t></w:r>{more}</w:p>"#)
}

/// vml is a VML text box holding content.
fn vml(content: &str) -> String {
    format!(
        r#"<w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml" style="width:80pt;height:40pt"><v:textbox><w:txbxContent>{content}</w:txbxContent></v:textbox></v:shape></w:pict>"#
    )
}

/// two_copies is a run with a text box stored twice: the DrawingML box
/// holding choice and its VML copy holding fallback.
pub(crate) fn two_copies(doc_pr: usize, choice: &str, fallback: &str) -> String {
    format!(
        concat!(
            r#"<w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><mc:Choice Requires="wps">"#,
            r#"<w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="0" distB="0" distL="0" distR="0"><wp:extent cx="1000000" cy="500000"/><wp:docPr id="{}" name="Box"/>"#,
            r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr/>"#,
            r#"<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent></w:r>"#,
        ),
        doc_pr,
        choice,
        vml(fallback)
    )
}

/// REVISIONS is a text box paragraph with an insertion, a deletion and an
/// inserted paragraph mark, and the paragraph after it.
const REVISIONS: &str = concat!(
    r#"<w:p w14:paraId="0000001A"><w:pPr><w:rPr><w:ins w:id="21" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:r><w:t>kept</w:t></w:r>"#,
    r#"<w:ins w:id="22" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:t>added</w:t></w:r></w:ins>"#,
    r#"<w:del w:id="23" w:author="Bob" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>"#,
    r#"<w:p w14:paraId="0000001B"><w:r><w:t>end</w:t></w:r></w:p>"#,
);

/// boxes_body is a body with a text box stored twice that holds a second
/// one, a box with tracked changes, a VML box alone and a box in a cell.
fn boxes_body() -> String {
    let inner = para("00000013", "Nested Acme", "");
    let outer = para("00000011", "First Acme", "")
        + &para("00000012", "Outer Acme", &two_copies(2, &inner, &inner));
    let cell = para("00000015", "Cell Acme", "");
    [
        para("00000001", "Host", &two_copies(1, &outer, &outer)),
        para("00000002", "Changes", &two_copies(3, REVISIONS, REVISIONS)),
        para(
            "00000003",
            "Old",
            &format!("<w:r>{}</w:r>", vml(&para("00000014", "Old Acme", ""))),
        ),
        format!(
            r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
            para("00000004", "In a cell", &two_copies(4, &cell, &cell))
        ),
        para("00000005", "Last", ""),
    ]
    .concat()
}

/// reviewed is the review of the operation op in mode on the document at
/// path.
pub(crate) fn reviewed(path: &str, mode: &str, op: &str) -> ApplyResult {
    let base = docx_read::source_hash(&read_file(path));
    let text = format!(r#"{{"base":"{base}","author":"Cy","change_mode":"{mode}","ops":[{op}]}}"#);
    let opt = Options {
        view: view_opt(),
        ..Default::default()
    };
    run_text(path, &text, opt).unwrap_or_else(|e| panic!("{op}: {e}"))
}

/// copies_of are the stored copies of text boxes in r's output.
fn copies_of(r: &ApplyResult) -> Vec<BoxCopy> {
    let d = r.output.as_ref().expect("the plan wrote something");
    docx_model::find_text_boxes(d.xml.root()).copies
}

/// unequal are the addresses of r's text_box_copy hazards.
fn unequal(r: &ApplyResult) -> Vec<&str> {
    r.hazards
        .iter()
        .filter(|h| h.kind == "text_box_copy")
        .map(|h| h.at.as_str())
        .collect()
}

/// Whatever operation edits a paragraph of a text box stored twice, both
/// copies read the same afterwards and only the paragraphs edited are
/// listed.
#[test]
fn copies_stay_equal() {
    let all = "00000011 00000012 00000013 00000014 00000015";
    for (op, modes, changed) in [
        (
            r#"{"op":"text.revise","all":true,"edits":[{"select":"Acme","with":"Zed","all":true}]}"#,
            "track direct",
            all,
        ),
        (
            r#"{"op":"text.replace","at":"00000013","select":"Acme","with":"Zed"}"#,
            "track direct",
            "00000013",
        ),
        (
            r#"{"op":"text.format","at":"00000011","select":"Acme","bold":true}"#,
            "track direct",
            "00000011",
        ),
        (
            r#"{"op":"paragraph.format","at":"00000011","alignment":"center"}"#,
            "track direct",
            "00000011",
        ),
        (
            r#"{"op":"paragraph.replace","at":"00000011","html":"<b>New</b> words"}"#,
            "track direct",
            "00000011",
        ),
        (
            r#"{"op":"revision.accept","all":true}"#,
            "direct",
            "0000001A",
        ),
        (
            r#"{"op":"revision.reject","all":true}"#,
            "direct",
            // The rejected break divided kept from end: kept was there first.
            "0000001A",
        ),
        (
            r#"{"op":"revision.accept","at":"revision:21"}"#,
            "direct",
            "0000001A",
        ),
        (
            r#"{"op":"revision.convert_to_formatting","at":["0000001A"]}"#,
            "direct",
            "0000001A",
        ),
        (
            r#"{"op":"comment.add","at":"00000011","text":"c"}"#,
            "direct",
            "00000011",
        ),
    ] {
        for mode in modes.split(' ') {
            let (_dir, path) = write_docx(&boxes_body());
            let r = reviewed(&path, mode, op);
            assert_ne!(r.outcome, REJECTED, "{mode} {op}: {:?}", r.diagnostic);
            assert_eq!(unequal(&r), [""; 0], "{mode} {op}");
            let pairs = copies_of(&r);
            assert_eq!(pairs.len(), 4, "{mode} {op}"); // none inside a stored copy
            for p in pairs {
                let (shown, other) = (p.shown[0].raw_string(), p.other[0].raw_string());
                assert!(p.same(), "{mode} {op}: {shown}\n{other}");
            }
            let mut got = r.changed.clone();
            got.retain(|id| !id.starts_with("comment:"));
            got.sort();
            assert_eq!(got.join(" "), changed, "{mode} {op}");
            assert!(got.iter().all(|id| !r.markup[id].is_empty()), "{mode} {op}");
        }
    }
}

/// A stored copy that read differently before the plan keeps its bytes,
/// and the result says so when the plan changed the box.
#[test]
fn copy_that_differs() {
    let other = para("00000011", "Other Acme", "");
    let boxed = two_copies(1, &para("00000011", "New Acme", ""), &other);
    let body = para("00000001", "Host", &boxed) + &para("00000002", "Last Acme", "");
    let (_dir, path) = write_docx(&body);
    for mode in [TRACK, DIRECT] {
        let all = r#"{"op":"text.revise","all":true,"edits":[{"select":"Acme","with":"Zed","all":true}]}"#;
        let r = reviewed(&path, mode, all);
        assert_eq!(unequal(&r), ["00000001"], "{mode}");
        let pair = &copies_of(&r)[0];
        assert!(pair.other[0].raw_string().contains(&other), "{mode}");
        assert!(pair.shown[0].raw_string().contains("Zed"), "{mode}");
        let elsewhere = r#"{"op":"text.replace","at":"00000002","select":"Acme","with":"Zed"}"#;
        assert_eq!(
            unequal(&reviewed(&path, mode, elsewhere)),
            [""; 0],
            "{mode}"
        );
    }
}

/// read shows each paragraph of a text box once, with the address the
/// operations take: sent back as shown it writes nothing, a revision in it
/// names it, and the stored copy's own address is not_found.
#[test]
fn paragraphs_round_trip() {
    let (_dir, path) = write_docx(&boxes_body());
    let opt = docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let doc = docx_read::read(&read_file(&path), "document", "", &opt)
        .unwrap()
        .object();
    let markup = doc["markup"].as_str().unwrap();
    for id in [
        "00000011", "00000012", "00000013", "00000014", "00000015", "0000001B",
    ] {
        let start = format!(r#"<p id="{id}""#);
        let shown: Vec<_> = markup.match_indices(&start).collect();
        assert_eq!(shown.len(), 1, "{id}: {markup}");
        let p = &markup[shown[0].0..];
        let html = &p[..p.find("</p>").unwrap() + 4].replace('"', "\\\"");
        for mode in [TRACK, DIRECT] {
            let op = format!(r#"{{"op":"paragraph.replace","at":"{id}","html":"{html}"}}"#);
            let r = reviewed(&path, mode, &op);
            assert_ne!(r.outcome, REJECTED, "{mode} {id}: {:?}", r.diagnostic);
            assert_eq!(r.parts, [""; 0], "{mode} {id}");
        }
    }
    let revisions = listing(&path, "revisions", "revisions").unwrap();
    let at: Vec<_> = revisions
        .iter()
        .map(|r| r.get("at").and_then(|p| p.as_str()))
        .collect();
    assert_eq!(at, [Some("0000001A"); 3]);
    let op = r#"{"op":"text.replace","at":"00000011~2","select":"Acme","with":"Zed"}"#;
    let d = reviewed(&path, DIRECT, op).diagnostic.expect("a refusal");
    assert_eq!(
        (d.code.as_str(), d.path.as_str()),
        ("not_found", "ops[0].at")
    );
    assert!(d.message.contains("copy of a text box"), "{}", d.message);
}
