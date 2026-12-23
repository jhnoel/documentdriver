//! The numbering a paragraph was given is a revision like the others.
use crate::boxcopies_test::{para, reviewed};
use crate::laws_test::{listing, write_docx};
use crate::*;
use laws::DIRECT;

/// inserted is a run Ann inserted, with the revision id.
pub(crate) fn inserted(id: &str, text: &str) -> String {
    format!(
        r#"<w:ins w:id="{id}" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:t>{text}</w:t></w:r></w:ins>"#
    )
}

/// text_of is the string o holds under key.
pub(crate) fn text_of<'a>(o: &'a gostd::json::Value, key: &str) -> &'a str {
    o.get(key).and_then(|v| v.as_str()).unwrap()
}

/// main_of is the main document r's output holds.
pub(crate) fn main_of(r: &ApplyResult) -> String {
    let d = r.output.as_ref().expect("the plan wrote something");
    d.xml.root().unwrap().raw_string().to_string()
}

/// The numbering a paragraph was given is in the list of revisions, and is
/// settled by its id and by its author.
#[test]
fn inserted_numbering() {
    let numbering = r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/>"#;
    let (_dir, path) = write_docx(&format!(
        r#"<w:p w14:paraId="00000001"><w:pPr>{numbering}<w:ins w:id="51" w:author="Bob" w:date="2026-01-02T03:04:05Z"/></w:numPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p>{}"#,
        para("00000002", "two ", &inserted("52", "new"))
    ));
    let revisions = listing(&path, "revisions", "revisions").unwrap();
    assert_eq!(revisions.len(), 2);
    let said = ["id", "kind", "author", "locator"].map(|k| text_of(&revisions[0], k));
    assert_eq!(said, ["revision:51", "ins", "Bob", "numbering"]);
    let kept = format!("{numbering}</w:numPr>");
    for (op, want) in [
        (r#"{"op":"revision.accept","at":"revision:51"}"#, &*kept),
        (
            r#"{"op":"revision.accept","all":true,"author":"Bob"}"#,
            &kept,
        ),
        (
            r#"{"op":"revision.convert_to_formatting","at":"revision:51"}"#,
            &kept,
        ),
        (
            r#"{"op":"revision.reject","at":"revision:51"}"#,
            r#"<w:p w14:paraId="00000001"><w:r>"#,
        ),
    ] {
        let r = reviewed(&path, DIRECT, op);
        assert_ne!(r.outcome, REJECTED, "{op}: {:?}", r.diagnostic);
        let out = main_of(&r);
        assert!(out.contains(want), "{op}: {out}");
        assert!(!out.contains(r#"w:id="51""#), "{op}: {out}");
        assert!(out.contains(r#"w:id="52""#), "{op}: {out}");
    }
}
