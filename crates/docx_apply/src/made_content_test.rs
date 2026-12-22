//! What deleted lists of content a plan made, and lists of the paragraphs
//! a plan made.
use crate::laws_test::{read_file, run_plan, run_text, view_opt, write_docx};
use crate::track_sequence_test::main_xml;
use crate::{COMMITTED, Options};

/// deleted does not list the equation of a paragraph the plan inserted
/// (docs/contract.md §4); an equation of the input it lists.
#[test]
fn deleted_content_of_inserted_paragraph() {
    let doc = write_docx(
        r#"<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath></w:p>"#,
    );
    let text = format!(
        r#"{{"base":"{}","author":"Ann","change_mode":"direct","ops":[{{"op":"paragraph.insert","at":"0000000A","position":"after","html":"a <equation display=\"inline\">x^2</equation> b","as":"n"}},{{"op":"equation.delete","at":"$n"}},{{"op":"equation.delete","at":"0000000A"}}]}}"#,
        docx_read::source_hash(&read_file(&doc.1))
    );
    let opt = Options {
        commit: true,
        now: "2026-01-01T00:00:00Z".into(),
        view: view_opt(),
        ..Default::default()
    };
    let r = run_text(&doc.1, &text, opt).unwrap();
    assert_eq!(r.outcome, COMMITTED, "{:?}", r.diagnostic);
    assert_eq!(r.deleted, ["0000000A/equation:1"]);
}

/// A revision operation's paragraph list takes the group alias of a list
/// paragraph.insert, as paragraph.delete's does.
#[test]
fn revision_group_alias() {
    for (op, want) in [("accept", true), ("reject", false)] {
        let doc = write_docx(r#"<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r></w:p>"#);
        let ops = format!(
            r#"[{{"op":"paragraph.insert","at":"0000000A","position":"after","html":["new1","new2"],"as":"g"}},{{"op":"revision.{op}","at":["$g"]}}]"#
        );
        run_plan(&doc.1, &doc.1, "track", &ops).unwrap();
        let x = main_xml(&doc.1);
        let has = |s: &str| x.contains(s);
        assert_eq!(
            (has("new1"), has("new2"), has("<w:ins ")),
            (want, want, false),
            "{op}: {x}"
        );
    }
}
