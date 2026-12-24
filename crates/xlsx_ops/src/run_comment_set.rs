use crate::*;
use std::rc::Rc;

/// CommentSet is comment.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentSet {
    #[tag(json = "at", doc = "The cell whose comment changes: Budget!B2.")]
    pub at: CellAddress,
    #[tag(
        json = "text",
        doc = "The comment's new text, as read --kind comments shows it."
    )]
    pub text: String,
}

/// opCommentSet is comment.set's entry in the operation table.
pub(crate) fn op_comment_set() -> OpDef {
    OpDef {
        rules: vec![comment_text_rule("comment.set", |o: &CommentSet| &o.text)],
        refuses: vec![
        no("a cell without a comment").code(cli::CODE_NOT_FOUND),
        no("a cell with a threaded comment").detail("threaded comment Budget!A1"),
        no("comments or threaded comments that cannot be read, or that two sheets share (its VML drawing is not touched)").unreadable(),
    ],
        ..new_op::<CommentSet>(
            "comment.set",
            "Replaces the text of a cell's comment (a note). The author, the note's shape and the cell are not changed; the new text is plain (runs of bold or other formatting go). Sending back the text read --kind comments shows writes nothing.",
        )
    }
}

impl Spec for CommentSet {
    /// Run replaces the text: not_found at at for a cell without a comment;
    /// operation_failed at at for a threaded one; unreadable_target as
    /// loadComments. A text
    /// equal to the comment's plain text (as read shows it) is a no-op,
    /// whatever runs store it. Otherwise the comment's <text> becomes one
    /// <t> (CommentsSetText); its other children and attributes stay.
    /// Changed: the cell, as a range unit.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let st = load_comments(env, &s)?;
        st.refuse_threaded(a.row, a.col)?;
        let Some(i) = st.find(a.row, a.col)? else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!(
                    "{} has no comment",
                    xlsx_model::cell(&s.name(), a.row, a.col)
                ),
            )
            .into());
        };
        if st.list.comments[i as usize].text == self.text {
            return Ok(());
        }
        st.refuse_shared(&[&st.part])?;
        let out = comments_set_text(&st.xml, &st.list, i, &self.text)
            .map_err(|err| unreadable_comments(&s, err.to_string()))?;
        env.ws.set_part_text(&st.part, &out)?;
        env.changed_facts(
            &a.sheet,
            [a.row, a.col, a.row, a.col],
            xlsx_model::Shows::COMMENTS,
        );
        Ok(())
    }
}
