//! Drawings whose page list has defects.
use crate::files::*;
use gostd::json::{self, Value};

/// A drawing without document relationships is read with no pages and a note
/// that says why; a page whose part cannot be found shows no object count,
/// never 0, and a note.
#[test]
fn defective_page_lists() {
    const DOCUMENT: &str = "visio/_rels/document.xml.rels";
    const PAGES: &str = "visio/pages/_rels/pages.xml.rels";
    for (name, body, at, want) in [
        (
            DOCUMENT,
            None,
            "/visio/_rels/document.xml.rels",
            "is not in the package",
        ),
        (
            PAGES,
            Some(""),
            "/visio/pages/pages.xml",
            "visio/pages/_rels/pages.xml.rels is not well-formed XML",
        ),
    ] {
        let text = ok(
            name,
            &["vsdx", "read", &changed(&drawing(), &[(name, body)])],
        );
        assert!(!text.contains("vsdx:"), "{name}: {text}");
        assert!(
            notes(&text).iter().any(|n| n.0 == at && n.1.contains(want)),
            "{name}: no note at {at} says {want:?}: {text}"
        );
        let v = json::parse(text.as_bytes()).unwrap();
        for page in v.get("pages").and_then(Value::as_array).unwrap_or_default() {
            assert!(
                page.get("objects").is_none(),
                "{name}: objects of a page that was not found: {text}"
            );
        }
    }
}
