//! The shape id of a new note.
use crate::laws_comments_test::{cm_book, cm_vml};
use crate::laws_test::*;
use xlsx_ops::{CommentAdd, at_cell};

/// A new note's shape id is none the drawing has, whether on a shape of a
/// group or as the o:spid of a named shape.
#[test]
fn comment_shape_id_free() {
    for (shapes, id) in [
        (r#"<v:shape id="Button_1" o:spid="_x0000_s1025"/>"#, 1026),
        (
            r#"<v:group id="_x0000_s1025"><v:shape id="_x0000_s1026"/><v:group id="g"><v:shape id="_x0000_s1027"/></v:group></v:group>"#,
            1028,
        ),
        (
            r#"<v:shape id="_x0000_s1025"/><v:shape id="Button_1" o:spid="_x0000_s1030"/>"#,
            1026,
        ),
    ] {
        let mut b = cm_book();
        b.sheets[0].rels.remove(0);
        b.parts[1].body = cm_vml(1, shapes);
        let add = law_op(CommentAdd {
            at: at_cell("Budget!B2"),
            text: "x".into(),
            author: "Ada".into(),
        });
        let after = book_run(&b, &[add]).unwrap();
        let d = &after["/xl/drawings/vmlDrawing1.vml"];
        let want = format!(r##"<v:shape id="_x0000_s{id}" type="#_x0000_t202""##);
        assert!(d.contains(&want), "no note shape {id} in\n{d}");
    }
}
