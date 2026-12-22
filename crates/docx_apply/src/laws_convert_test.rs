//! The laws of revision.convert_to_formatting.
use crate::laws_test::*;
use docx_model as model;
use laws::{TempDir, private};

/// first_revision is the id of the first revision the listing shows.
fn first_revision(d: &model::Document) -> Option<String> {
    let ids = docx_revise::revisions(d.xml.body()?)
        .into_iter()
        .filter_map(|n| model::attr(n, "id"));
    ids.map(String::from)
        .find(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

/// first_author is the author of the first revision the body lists.
fn first_author(d: &model::Document) -> Option<String> {
    let authors = d
        .xml
        .revision_elements()
        .into_iter()
        .filter_map(|n| model::attr(n, "author"));
    authors
        .map(String::from)
        .find(|a| !a.is_empty() && !a.contains(['"', '\\']))
}

/// It writes no revision, so both modes give one result, for every
/// revision, one author's, the first revision and the first paragraph's.
/// Converting everything leaves no revision, so a second conversion, and
/// settling either way, write nothing more.
#[test]
fn convert_laws() {
    let mut converted = 0;
    for input in law_inputs() {
        let d = model::open_document(&read_file(&input)).unwrap();
        let all = r#"[{"op":"revision.convert_to_formatting","all":true}]"#;
        let mut targets = vec![r#""all":true"#.to_string()];
        targets.extend(first_revision(&d).map(|id| format!(r#""at":"revision:{id}""#)));
        targets.extend(first_author(&d).map(|a| format!(r#""all":true,"author":"{a}""#)));
        targets.extend(
            body_paragraph_ids(&input)
                .first()
                .map(|id| format!(r#""at":["{id}"]"#)),
        );
        for target in targets {
            let ops = format!(r#"[{{"op":"revision.convert_to_formatting",{target}}}]"#);
            same_modes(&ops, &ops).check(&input);
        }
        let doc = private(&input);
        match run_plan(&doc.path, &doc.path, laws::DIRECT, all) {
            Err(e) if refusal(&e).is_some() => continue,
            r => r.unwrap_or_else(|e| panic!("{input}: {e}")),
        }
        let once = read_file(&doc.path);
        run_plan(&doc.path, &doc.path, laws::DIRECT, all)
            .unwrap_or_else(|e| panic!("{input}: again: {e}"));
        assert!(
            once == read_file(&doc.path),
            "{input}: converting everything again wrote changes"
        );
        let shown = project_no_source(&doc.path).unwrap();
        for accept in [true, false] {
            let dir = TempDir::new();
            let settled = dir.file("settled.docx");
            settle_file(&doc.path, &settled, accept).unwrap();
            assert!(
                project_no_source(&settled).unwrap() == shown,
                "{input}: settling (accept {accept}) a converted document changed it"
            );
        }
        converted += 1;
    }
    assert!(converted > 0, "every input refused the conversion");
}
