use crate::*;
use std::rc::Rc;

/// CommentAdd is comment.add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentAdd {
    #[tag(json = "at", doc = "The cell the comment is on: Budget!B2.")]
    pub at: CellAddress,
    #[tag(
        json = "text",
        doc = "The comment's text, as read --kind comments shows it; new lines are kept."
    )]
    pub text: String,
}

/// opCommentAdd is comment.add's entry in the operation table.
pub(crate) fn op_comment_add() -> OpDef {
    OpDef {
        rules: vec![comment_text_rule("comment.add", |o: &CommentAdd| &o.text)],
        refuses: vec![
        no("a cell that already has a comment (use comment.set)").detail("comment Budget!A1"),
        no("a cell with a threaded comment").detail("threaded comment Budget!A1"),
        no("a new comments part or VML drawing in a Strict workbook"),
        no("a VML drawing with a note shape on the cell already, or with no free shape id").detail("the note shape or the drawing"),
        no("comments, threaded comments or a VML drawing that cannot be read, or that two sheets share").unreadable(),
        CONTENT_TYPES,
    ],
        ..new_op::<CommentAdd>(
            "comment.add",
            "Adds a comment (a note, Excel's legacy comment) to a cell that has none. Its author is the plan's, which the plan must name beside ops: {\"author\": \"Ann\", \"ops\": [...]}. The note is hidden until the pointer rests on the cell, as Excel adds one; the cell's value and format are not changed.",
        )
    }
}

impl Spec for CommentAdd {
    /// Run adds the comment:
    ///
    ///   - not_found, unreadable_target: the sheet, its comments
    ///     (loadComments) or, when it must change, its VML drawing (path at);
    ///     invalid_operation at text past model.MaxText.
    ///   - operation_failed at at: the cell has a comment (threaded or not),
    ///     or a note shape without one; a Strict workbook without a comments
    ///     part or VML drawing for the sheet; a VML drawing with no free
    ///     shape id or without the VML prefixes on its root.
    ///   - The comments part gets a <comment ref authorId> in row-major
    ///     order with one <t> (CommentElement), and the author (matched
    ///     exactly) is appended to its authors when it is new; a sheet
    ///     without one gets a new part (NewComments, edit.AddCommentsPart).
    ///   - The VML drawing the sheet's legacyDrawing names gets a hidden
    ///     note shape for the cell (VMLAddNote), every other shape kept
    ///     (form controls); a sheet without one gets a new drawing
    ///     (NewVML, edit.AddVMLPart, its id block one past every block the
    ///     package's VML drawings use) and a legacyDrawing element.
    ///   - Changed: the cell, as a range unit.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let st = load_comments(env, &s)?;
        st.refuse_threaded(a.row, a.col)?;
        let found = st.find(a.row, a.col)?;
        let at = xlsx_model::cell(&s.name(), a.row, a.col);
        let failed = |msg: String, detail: String| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        if found.is_some() {
            return failed(
                format!("{at} already has a comment; use comment.set to change its text"),
                format!("comment {at}"),
            );
        }
        if (st.part.is_empty() || st.vml_part.is_empty()) && s.strict() {
            return failed(
                "the tool does not add comments parts or VML drawings to a Strict workbook".into(),
                String::new(),
            );
        }
        st.refuse_shared(&[&st.part, &st.vml_part])?;
        // The VML first: everything that can refuse is checked before a
        // part changes (the plan rolls back regardless).
        let vml = if !st.vml_part.is_empty() {
            if let Some(err) = &st.vml_err {
                return Err(st.vml_unreadable(err));
            }
            if st.vml.note(a.row, a.col).1 > 0 {
                return failed(
                    format!("the VML drawing already has a note shape on {at} without a comment"),
                    format!("note shape {at}"),
                );
            }
            let mut fresh = 0;
            if st.vml.id_map.is_empty() {
                fresh = next_id_block(env)?.wrapping_mul(1024).wrapping_add(1);
            }
            match vml_add_note(&st.vmlxml, &st.vml, a.row, a.col, fresh) {
                Ok(vml) => vml,
                Err(err) => return failed(err.to_string(), format!("VML drawing {}", st.vml_part)),
            }
        } else {
            new_vml(next_id_block(env)?, a.row, a.col)?
        };
        let ref_ = comment_ref(a.row, a.col);
        if st.part.is_empty() {
            s.add_comments_part(&new_comments(
                &s.namespace(),
                &env.author,
                &ref_,
                &self.text,
            )?)?;
        } else {
            add_to_comments(env, &st, &ref_, self)?;
        }
        if !st.vml_part.is_empty() {
            env.ws.set_part_text(&st.vml_part, &vml)?;
        } else {
            let (_, rid) = s.add_vml_part(&vml)?;
            let elem = legacy_element(&s.prefix(), &format!("<w{}>", s.root_declarations()), &rid)?;
            s.set_element("legacyDrawing", &elem)?;
        }
        env.changed_facts(
            &a.sheet,
            [a.row, a.col, a.row, a.col],
            xlsx_model::Shows::COMMENTS,
        );
        Ok(())
    }
}

/// addToComments puts the comment into the sheet's comments part,
/// appending its author when the part does not list it: unreadable_target
/// at at when a comment there names an author past the end of the list,
/// since it would take the new author's name.
pub(crate) fn add_to_comments(
    env: &Env,
    st: &CommentState,
    ref_: &str,
    o: &CommentAdd,
) -> std::result::Result<(), gostd::Error> {
    let list = &st.list;
    let (id, author) = match list.authors.iter().position(|name| **name == *env.author) {
        Some(k) => (k, String::new()),
        None => {
            let id = list.authors.len();
            let past = |c: &&xlsx_sheet::Comment| c.author_ok && c.author_id >= id as i64;
            if let Some(c) = list.comments.iter().find(past) {
                return Err(unreadable_comments(
                    &st.s,
                    format!(
                        "the comment on {} names an author the comments part does not list",
                        c.ref_
                    ),
                ));
            }
            (id, author_element(&list.prefix, &env.author)?)
        }
    };
    let elem = comment_element(&list.prefix, ref_, id as i64, &o.text)?;
    let out = comments_add(&st.xml, list, o.at.row, o.at.col, &elem, &author)?;
    env.ws.set_part_text(&st.part, &out)
}

/// nextIDBlock is the o:idmap block of a new VML drawing: one past the
/// largest block any VML drawing of the package uses (1 when none). A
/// drawing whose blocks cannot be read is unreadable_target at at (a
/// shape id the new drawing gave could clash with one of its own).
pub(crate) fn next_id_block(env: &Env) -> std::result::Result<i64, gostd::Error> {
    let mut block = 0;
    for p in env.ws.parts_of_type(ooxml_ctypes::CT_VML_DRAWING)? {
        let ids = env
            .ws
            .part_text(&p)
            .and_then(|x| vmlid_blocks(&x))
            .map_err(|err| {
                let msg = format!(
                    "the VML drawing {p} cannot be read, so a free shape id block is unknown"
                );
                Rejection {
                    detail: err.to_string(),
                    ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
                }
            })?;
        block = ids.into_iter().fold(block, i64::max);
    }
    Ok(block.wrapping_add(1))
}

/// legacyElement returns a <legacyDrawing r:id=rid/> in prefix p, with
/// the relationships prefix root (the worksheet's start tag) binds, or
/// declaring one when it binds none.
pub(crate) fn legacy_element(
    p: &str,
    root: &str,
    rid: &str,
) -> std::result::Result<String, gostd::Error> {
    let (mut prefix, ns) = rel_prefix(&[root]);
    let mut w = ooxml_splice::Writer::default();
    w.start(&format!("{p}legacyDrawing"));
    if prefix.is_empty() {
        prefix = "r".into();
        w.attr("xmlns:r", &ns);
    }
    w.attr(&format!("{prefix}:id"), rid);
    w.end();
    w.string()
}
