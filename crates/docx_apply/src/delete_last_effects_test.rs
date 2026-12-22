//! paragraph.delete of the body's last paragraph where a paragraph mark
//! has w14 text effects.
use crate::laws_test::{read_file, run_plan, settle_file, write_docx};
use laws::{DIRECT, TRACK, TempDir};

/// EFFECTS are run properties with w14 text effects, as Word writes them
/// after the schema's own.
const EFFECTS: &str = r#"<w:sz w:val="40"/><w14:textOutline w14:w="9525"><w14:noFill/></w14:textOutline><w14:ligatures w14:val="standardContextual"/>"#;

/// para is a paragraph with id whose mark has the run properties mark.
fn para(id: &str, mark: &str, text: &str) -> String {
    format!(
        r#"<w:p w14:paraId="{id}"><w:pPr><w:rPr>{mark}</w:rPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}

/// mark_of is the content of the mark run properties of the last body
/// paragraph of the document at path.
fn mark_of(path: &str) -> String {
    let d = docx_model::open_document(&read_file(path)).unwrap();
    let doc = String::from_utf8(d.xml.root().unwrap().bytes().to_vec()).unwrap();
    let p = &doc[doc.rfind("<w:p ").unwrap()..];
    let ppr = &p[..p.find("</w:pPr>").unwrap()];
    let (from, to) = (ppr.find("<w:rPr>").unwrap(), ppr.rfind("</w:rPr>").unwrap());
    ppr[from + "<w:rPr>".len()..to].to_string()
}

/// What remains has the previous mark's run properties whole, text effects
/// included and in their order, whichever of the two marks has them;
/// tracked, accepting gives the same and rejecting gives back the last
/// paragraph's own.
#[test]
fn delete_last_mark_effects() {
    const PLAIN: &str = "<w:b/>";
    const DELETE: &str = r#"[{"op":"paragraph.delete","at":["3C000002"]}]"#;
    for (first, last) in [
        (EFFECTS, PLAIN),
        (PLAIN, EFFECTS),
        (EFFECTS, r#"<w:b/><w14:ligatures w14:val="none"/>"#),
        (r#"<w14:ligatures w14:val="none"/><w14:cntxtAlts/>"#, PLAIN),
    ] {
        let (_dir, src) = write_docx(
            &[
                para("3C000001", first, "Body one"),
                para("3C000002", last, "Body two"),
            ]
            .concat(),
        );
        let dir = TempDir::new();
        let direct = dir.file("direct.docx");
        run_plan(&src, &direct, DIRECT, DELETE).unwrap();
        assert_eq!(mark_of(&direct), first, "direct");
        let tracked = dir.file("tracked.docx");
        run_plan(&src, &tracked, TRACK, DELETE).unwrap();
        for (accept, want) in [(true, first), (false, last)] {
            let settled = dir.file("settled.docx");
            settle_file(&tracked, &settled, accept).unwrap();
            assert_eq!(mark_of(&settled), want, "accept {accept}");
        }
    }
}
