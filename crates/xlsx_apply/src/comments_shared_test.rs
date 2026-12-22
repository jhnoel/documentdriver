//! Comments parts and drawings more than one sheet uses.
use crate::laws_comments_test::cm_book;
use crate::laws_test::*;
use xlsx_ops::{CommentAdd, CommentDelete, CommentSet, at_cell};

/// An edit of comments or a drawing another sheet uses too is refused; a
/// set to the text the comment has is still nothing to do, and a set leaves
/// a drawing alone.
#[test]
fn comments_part_of_two_sheets() {
    let mut both = cm_book();
    both.sheets[1].end = both.sheets[0].end.clone();
    both.sheets[1].rels = both.sheets[0].rels.clone();
    let mut drawing = both.clone();
    drawing.sheets[1].rels.remove(0);
    let add = || {
        law_op(CommentAdd {
            at: at_cell("Budget!B2"),
            text: "x".into(),
            author: "Ada".into(),
        })
    };
    let set = |text: &str| {
        law_op(CommentSet {
            at: at_cell("Budget!C3"),
            text: text.into(),
        })
    };
    let del = || {
        law_op(CommentDelete {
            at: at_cell("Budget!C3"),
        })
    };
    let shared = Some(cli::CODE_UNREADABLE_TARGET.to_string());
    for (name, book, ops, want) in [
        ("add", &both, vec![add()], &shared),
        ("set", &both, vec![set("x")], &shared),
        ("delete", &both, vec![del()], &shared),
        ("same text", &both, vec![set("Plain note")], &None),
        ("drawing add", &drawing, vec![add()], &shared),
        ("drawing set", &drawing, vec![set("x")], &None),
        ("drawing delete", &drawing, vec![del()], &shared),
        (
            "not shared",
            &cm_book(),
            vec![add(), set("x"), del()],
            &None,
        ),
    ] {
        let got = book_run(book, &ops).err();
        let code = got.as_ref().map(|e| refusal(e).expect(name).code);
        assert_eq!(&code, want, "{name}: {got:?}");
    }
}
