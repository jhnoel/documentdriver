//! Content read leaves out, or shows without an address, is named in a note
//! and changed by no operation.
use crate::boxcopies_test::{para, reviewed, two_copies};
use crate::laws_properties_test::with_part;
use crate::laws_test::{listing, read_file, view_opt, write_docx};
use crate::numbering_revision_test::{inserted, main_of, text_of};
use crate::*;
use laws::{DIRECT, TRACK};

/// two_forms is an mc:AlternateContent outside a run, holding choice and
/// fallback.
fn two_forms(choice: &str, fallback: &str) -> String {
    format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><mc:Choice Requires="wps">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
    )
}

/// notes_at are the addresses of the notes of the document at path whose
/// reason holds text.
fn notes_at(path: &str, text: &str) -> Vec<String> {
    let notes = listing(path, "document", "notes").unwrap();
    let held = notes.iter().filter(|n| text_of(n, "reason").contains(text));
    held.map(|n| text_of(n, "at").to_string()).collect()
}

/// refused checks that op is refused with not_found, in both modes, and
/// returns the message.
fn refused(path: &str, op: &str) -> String {
    let [message, again] = [TRACK, DIRECT].map(|mode| {
        let d = reviewed(path, mode, op).diagnostic;
        let d = d.unwrap_or_else(|| panic!("{mode} {op}: no refusal"));
        assert_eq!(d.code, "not_found", "{mode} {op}");
        d.message
    });
    assert_eq!(message, again);
    message
}

/// Neither a replacement in the whole body nor the settling of every
/// revision reaches a form of content read leaves out, whose paragraphs
/// have no address. A text box in each form is shown once.
#[test]
fn other_forms_are_left_alone() {
    let hidden = [
        para("00000011", "Hidden Acme", &inserted("31", "new")),
        para("00000012", "Only Acme", ""),
        format!("<w:r><w:t>Hidden Acme</w:t></w:r>{}", inserted("32", "new")),
        para("00000013", "Hidden Acme", ""),
    ];
    let shown = para("00000021", "Shown Acme", &inserted("41", "new"));
    let boxed = para("00000023", "Shown Acme", "");
    let body = [
        para("00000001", "First Acme", ""),
        two_forms(&hidden[0], &shown),
        two_forms(&hidden[1], ""),
        para(
            "00000002",
            "Host",
            &two_forms(&hidden[2], "<w:r><w:t>Shown</w:t></w:r>"),
        ),
        para(
            "00000003",
            "Boxes",
            &two_forms(&two_copies(1, &hidden[3], ""), &two_copies(2, &boxed, "")),
        ),
        para("00000004", "Last", ""),
    ];
    let (_dir, path) = write_docx(&body.concat());
    assert_eq!(
        notes_at(&path, "several forms"),
        ["/word/document.xml", "00000002", "00000003"]
    );
    let opt = docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let doc = docx_read::read(&read_file(&path), "document", "", &opt)
        .unwrap()
        .object();
    let markup = doc["markup"].as_str().unwrap();
    assert!(!markup.contains("Hidden"), "{markup}");
    assert_eq!(markup.matches("<aside").count(), 1, "{markup}");
    for op in [
        r#"{"op":"text.revise","all":true,"edits":[{"select":"Acme","with":"Zed","all":true}]}"#,
        r#"{"op":"revision.accept","all":true}"#,
        r#"{"op":"revision.reject","all":true}"#,
        r#"{"op":"revision.convert_to_formatting","all":true}"#,
    ] {
        for mode in [TRACK, DIRECT] {
            let r = reviewed(&path, mode, op);
            assert_ne!(r.outcome, REJECTED, "{mode} {op}: {:?}", r.diagnostic);
            let out = main_of(&r);
            for h in &hidden {
                assert!(out.contains(h), "{mode} {op} changed {h}: {out}");
            }
        }
    }
    for id in ["00000011", "00000012", "00000013"] {
        for op in [
            format!(r#"{{"op":"text.replace","at":"{id}","select":"Acme","with":"Zed"}}"#),
            format!(r#"{{"op":"paragraph.delete","at":["{id}"]}}"#),
            format!(r#"{{"op":"paragraph.format","at":"{id}","alignment":"center"}}"#),
            format!(r#"{{"op":"revision.accept","at":["{id}"]}}"#),
        ] {
            refused(&path, &op);
        }
    }
}

/// The words of a text box in a comment are in the comment's text once, a
/// note says no operation changes them, and none does.
#[test]
fn comment_text_box() {
    let (dir, src) = write_docx(&para("00000001", "Host", ""));
    let add = r#"{"op":"comment.add","at":"00000001","text":"c"}"#;
    let made = reviewed(&src, DIRECT, add).snapshot.unwrap();
    std::fs::write(&src, &*made).unwrap();
    let boxed = para("0000000B", "Boxed Acme", "");
    let said = para("0000000A", "Said ", &two_copies(1, &boxed, &boxed));
    let comments = format!(
        r#"<w:comments xmlns:w="{}" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:comment w:id="0" w:author="Ann" w:initials="A">{said}</w:comment></w:comments>"#,
        docx_model::NSW
    );
    let path = dir.path().join("boxed.docx").to_str().unwrap().to_string();
    with_part(&src, &path, "word/comments.xml", &comments);
    assert_eq!(notes_at(&path, "text box"), ["comment:0"]);
    let found = listing(&path, "document", "comments").unwrap();
    assert_eq!(
        text_of(found[0].get("root").unwrap(), "text"),
        "Said Boxed Acme"
    );
    // The copy for older programs has no address.
    for (id, why) in [("0000000B", "a comment"), ("0000000B~2", "not found")] {
        let op = format!(r#"{{"op":"text.replace","at":"{id}","select":"Acme","with":"Zed"}}"#);
        let message = refused(&path, &op);
        assert!(message.contains(why), "{message}");
    }
}
