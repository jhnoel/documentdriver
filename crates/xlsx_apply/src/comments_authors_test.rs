//! The authors list of a comments part.
use crate::laws_comments_test::cm_book;
use crate::laws_test::*;
use xlsx_ops::{CommentAdd, at_cell};

/// A new author is not appended to a list that a comment's author index is
/// past the end of; a listed author is used.
#[test]
fn comment_author_past_list() {
    let mut b = cm_book();
    b.parts[0].body = b.parts[0]
        .body
        .replace(r#"ref="C3" authorId="1""#, r#"ref="C3" authorId="2""#);
    let add = |author: &str| {
        let op = law_op(CommentAdd {
            at: at_cell("Budget!B2"),
            text: "x".into(),
        });
        let dir = laws::TempDir::new();
        let (src, dst) = (b.write(&dir, "in.xlsx")?, dir.file("out.xlsx"));
        law_run_by(author, &src, &dst, &[op])
    };
    let e = refusal(&add("Cy").unwrap_err()).unwrap();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        (cli::CODE_UNREADABLE_TARGET, "ops[0].at")
    );
    add("Bob").unwrap();
}
