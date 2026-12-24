use crate::*;
use std::rc::Rc;

/// CommentDelete is comment.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentDelete {
    #[tag(json = "at", doc = "The cell whose comment goes: Budget!B2.")]
    pub at: CellAddress,
}

/// opCommentDelete is comment.delete's entry in the operation table.
pub(crate) fn op_comment_delete() -> OpDef {
    OpDef {
        refuses: vec![
        no("a cell without a comment").code(cli::CODE_NOT_FOUND),
        no("a cell with a threaded comment").detail("threaded comment Budget!A1"),
        no("comments, threaded comments or a VML drawing that cannot be read, or that two sheets share").unreadable(),
    ],
        ..new_op::<CommentDelete>(
            "comment.delete",
            "Deletes a cell's comment (a note) and its shape. The sheet's last comment takes the comments part with it, and the VML drawing too when nothing else (a form control) is left in it.",
        )
    }
}

impl Spec for CommentDelete {
    /// Run deletes the comment: not_found at at for a cell without one;
    /// operation_failed at at for a threaded one; unreadable_target as
    /// loadComments, and for a VML drawing that does not read (ReadVML).
    ///
    ///   - The comment element goes; so does the last author when only it
    ///     named that author (AuthorUnused: no authorId shifts). The last
    ///     comment takes the comments part and its relationship.
    ///   - Every note shape on the cell goes from the VML drawing the
    ///     sheet's legacyDrawing names. A drawing left with no shape (other
    ///     than the shape layout and types) goes with its relationship and
    ///     the legacyDrawing element; it stays, emptied, when the sheet's
    ///     legacyDrawingHF uses it too.
    ///   - A comments part or drawing another sheet uses too is refused.
    ///   - Changed: the cell, as a range unit.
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
        st.refuse_shared(&[&st.part, &st.vml_part])?;
        if let (false, Some(err)) = (st.vml_part.is_empty(), &st.vml_err) {
            return Err(st.vml_unreadable(err));
        }
        if st.list.comments.len() == 1 {
            s.drop_rel_part(&st.rid, &st.part)?;
        } else {
            let out = comments_delete(&st.xml, &st.list, i, author_unused(&st.list, i))
                .map_err(|err| unreadable_comments(&s, err.to_string()))?;
            env.ws.set_part_text(&st.part, &out)?;
        }
        if !st.vml_part.is_empty() {
            drop_note_shapes(env, &st, a.row, a.col)?;
        }
        env.changed_facts(
            &a.sheet,
            [a.row, a.col, a.row, a.col],
            xlsx_model::Shows::COMMENTS,
        );
        Ok(())
    }
}

/// dropNoteShapes removes every note shape on cell (row, col) from the
/// sheet's VML drawing, and the drawing when no shape is left
/// (drop_drawing).
pub(crate) fn drop_note_shapes(
    env: &Env,
    st: &CommentState,
    row: i64,
    col: i64,
) -> std::result::Result<(), gostd::Error> {
    let (xml, removed) = vml_delete_notes(&st.vmlxml, &st.vml, row, col)?;
    if removed == 0 {
        return Ok(());
    }
    if removed == st.vml.shapes.len() as i64 {
        return st.drop_drawing(env, &xml);
    }
    env.ws.set_part_text(&st.vml_part, &xml)
}
