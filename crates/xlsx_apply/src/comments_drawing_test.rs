//! A drawing the sheet's notes share with its header and footer pictures.
use crate::laws_comments_test::{cm_book, cm_note, cm_vml};
use crate::laws_test::*;
use ooxml_ctypes::REL_VML_DRAWING;
use xlsx_ops::{CommentAdd, CommentDelete, at_cell};

/// Deleting a sheet's last note keeps the drawing, emptied, when
/// legacyDrawingHF uses it, by the same relationship or by its own; a note
/// can be added again.
#[test]
fn comments_drawing_of_header() {
    for rid in ["rIdV1", "rIdH1"] {
        let mut b = cm_book();
        b.parts[0].body = b.parts[0].body.replace(
            r#"<comment ref="C3" authorId="1"><text><t>Plain note</t></text></comment>"#,
            "",
        );
        b.parts[1].body = cm_vml(1, &cm_note(1025, 0, 0));
        b.sheets[0].end += &format!(r#"<legacyDrawingHF r:id="{rid}"/>"#);
        if rid == "rIdH1" {
            b.sheets[0].rels.push(format!(
                r#"<Relationship Id="rIdH1" Type="{REL_VML_DRAWING}" Target="../drawings/vmlDrawing1.vml"/>"#
            ));
        }
        let del = law_op(CommentDelete {
            at: at_cell("Budget!A1"),
        });
        let after = book_run(&b, std::slice::from_ref(&del)).unwrap();
        let x = &after["/xl/worksheets/sheet1.xml"];
        assert!(
            !x.contains("<legacyDrawing ")
                && x.contains(&format!(r#"<legacyDrawingHF r:id="{rid}"/>"#)),
            "{rid}: sheet\n{x}"
        );
        let rels = &after["/xl/worksheets/_rels/sheet1.xml.rels"];
        assert!(
            rels.contains(&format!("\"{rid}\""))
                && !rels.contains("rIdC1")
                && rels.contains("\"rIdV1\"") == (rid == "rIdV1"),
            "{rid}: relationships\n{rels}"
        );
        let d = &after["/xl/drawings/vmlDrawing1.vml"];
        assert!(!d.contains("<v:shape "), "{rid}: drawing\n{d}");
        let add = law_op(CommentAdd {
            at: at_cell("Budget!B2"),
            text: "y".into(),
            author: "Ada".into(),
        });
        let after = book_run(&b, &[del, add]).unwrap();
        assert!(
            after
                .iter()
                .any(|(name, x)| name.starts_with("/xl/comments") && x.contains(r#"ref="B2""#)),
            "{rid}: no comment after delete and add"
        );
    }
}
