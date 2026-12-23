use crate::*;
use ooxml_ctypes::{REL_COMMENTS, REL_VML_DRAWING};
use std::collections::BTreeSet;
use std::rc::Rc;

/// commentState is a sheet's legacy comments as comment.add, comment.set
/// and comment.delete find them: the comments part (Part "" for none)
/// and its read, the cells with a threaded comment, and the legacy VML
/// drawing the sheet's legacyDrawing names (VMLPart "" for none).
#[derive(Clone)]
pub(crate) struct CommentState {
    pub(crate) s: Rc<xlsx_edit::Sheet>,
    /// RID, Part and XML are the comments relationship, part and text;
    /// List its read.
    pub rid: String,
    pub part: String,
    pub xml: String,
    pub list: xlsx_sheet::CommentsPart,
    /// Threaded holds each cell with a threaded comment.
    pub threaded: BTreeSet<[i64; 2]>,
    /// Legacy is the sheet's legacyDrawing element ("" for none);
    /// VMLRID, VMLPart and VMLXML its relationship, part and text; VML
    /// its read and VMLErr why it cannot be read (nil when it can).
    pub legacy: String,
    pub vmlrid: String,
    pub vml_part: String,
    pub vmlxml: String,
    pub vml: xlsx_sheet::VML,
    pub vml_err: Option<gostd::Error>,
}

/// unreadableComments is the sheet's comments failing to read: the op's
/// target cannot be edited safely (unreadable_target at at, detail why).
pub(crate) fn unreadable_comments(s: &xlsx_edit::Sheet, detail: impl Into<String>) -> gostd::Error {
    let msg = format!(
        "{} comments cannot be edited safely",
        xlsx_model::sheet_id(&s.name())
    );
    Rejection {
        detail: detail.into(),
        ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
    }
    .into()
}

/// loadComments reads sheet s's comments. unreadable_target at at: the
/// sheet's relationships, its comments part (two comments relationships,
/// a missing or malformed part) or a threaded comments part cannot be
/// read, or its legacyDrawing names no VML drawing of the sheet. A VML
/// drawing that does not read is VMLErr, for the op that must edit it.
pub(crate) fn load_comments(
    env: &Env,
    s: &Rc<xlsx_edit::Sheet>,
) -> std::result::Result<CommentState, gostd::Error> {
    let mut st = CommentState {
        s: s.clone(),
        rid: String::new(),
        part: String::new(),
        xml: String::new(),
        list: Default::default(),
        threaded: BTreeSet::new(),
        legacy: String::new(),
        vmlrid: String::new(),
        vml_part: String::new(),
        vmlxml: String::new(),
        vml: Default::default(),
        vml_err: None,
    };
    let rels = s.rel_parts(REL_COMMENTS).map_err(link_rels_err)?;
    if rels.len() > 1 {
        return Err(unreadable_comments(s, "the sheet has two comments parts"));
    }
    if let Some(r) = rels.into_iter().next() {
        (st.rid, st.part) = (r.rid, r.part);
        let cannot = |err: gostd::Error| {
            unreadable_comments(
                s,
                format!("the comments part {} cannot be read: {err}", st.part),
            )
        };
        st.xml = part_text(env, &st.part).map_err(cannot)?;
        st.list = xlsx_sheet::read_comments(&st.xml).map_err(cannot)?;
    }
    for t in s
        .rel_type_suffix("/threadedComment")
        .map_err(link_rels_err)?
    {
        let list = part_text(env, &t.part).and_then(|x| xlsx_sheet::read_threaded(&x)).map_err(|err| {
            unreadable_comments(s, format!("the threaded comments part {} cannot be read, so which comments are threaded is unknown: {err}", t.part))
        })?;
        st.threaded
            .extend(list.iter().filter(|c| c.cell_ok).map(|c| [c.row, c.col]));
    }
    let legacy = s
        .element("legacyDrawing")
        .map_err(|err| from_edit(err, "at"))?
        .unwrap_or_default();
    if legacy.is_empty() {
        return Ok(st);
    }
    let rid = legacy_rid(s, &legacy);
    st.legacy = legacy;
    for v in s.rel_parts(REL_VML_DRAWING).map_err(link_rels_err)? {
        if v.rid == rid {
            (st.vmlrid, st.vml_part) = (v.rid, v.part);
        }
    }
    if st.vml_part.is_empty() {
        return Err(unreadable_comments(
            s,
            "the sheet's legacyDrawing names no VML drawing of the sheet",
        ));
    }
    match part_text(env, &st.vml_part) {
        Ok(x) => {
            st.vmlxml = x;
            match xlsx_sheet::read_vml(&st.vmlxml) {
                Ok(m) => st.vml = m,
                Err(err) => st.vml_err = Some(err),
            }
        }
        Err(err) => st.vml_err = Some(err),
    }
    Ok(st)
}

/// partText is a small part's text; a part the package does not have is
/// an error.
pub(crate) fn part_text(env: &Env, part: &str) -> std::result::Result<String, gostd::Error> {
    if !env.ws.package().has(part) {
        return Err(err_missing_part());
    }
    env.ws.part_text(part)
}

gostd::sentinel! {
    /// errMissingPart is a relationship's target part that is not in the
    /// package.
    pub(crate) fn err_missing_part = "the part is missing"
}

/// legacyRID is the r:id of a legacyDrawing element (decoded), in the
/// scope of the sheet's root declarations; "" when it has none.
pub(crate) fn legacy_rid(s: &xlsx_edit::Sheet, legacy: &str) -> String {
    let t = match ooxml_xmlscan::next(legacy, 0) {
        Ok(t) if t.is_element() => t,
        _ => return String::new(),
    };
    let (prefix, _) = rel_prefix(&[
        &format!("<w{}>", s.root_declarations()),
        &legacy[t.start as usize..t.end as usize],
    ]);
    if prefix.is_empty() {
        return String::new();
    }
    ooxml_xmlscan::find_attr(legacy, t, &format!("{prefix}:id"))
        .map_or(String::new(), |a| a.value(legacy).into_owned())
}

impl CommentState {
    /// vmlUnreadable is the VML drawing an op must edit failing to read
    /// (unreadable_target at at).
    pub(crate) fn vml_unreadable(&self, err: &gostd::Error) -> gostd::Error {
        unreadable_comments(
            &self.s,
            format!(
                "the VML drawing {} cannot be edited safely: {err}",
                self.vml_part
            ),
        )
    }

    /// find returns the index of the comment on cell (row, col) of the
    /// comments part; two comments on the cell are unreadable_target.
    pub(crate) fn find(
        &self,
        row: i64,
        col: i64,
    ) -> std::result::Result<Option<i64>, gostd::Error> {
        let mut on = self
            .list
            .comments
            .iter()
            .enumerate()
            .filter(|(_, c)| c.cell_ok && c.row == row && c.col == col);
        let first = on.next().map(|(k, _)| k as i64);
        if on.next().is_some() {
            return Err(unreadable_comments(
                &self.s,
                format!("two comments are on {}", comment_ref(row, col)),
            ));
        }
        Ok(first)
    }

    /// refuseThreaded is operation_failed at at for a cell whose comment is
    /// threaded: the tool writes legacy comments (notes) only.
    pub(crate) fn refuse_threaded(
        &self,
        row: i64,
        col: i64,
    ) -> std::result::Result<(), gostd::Error> {
        if !self.threaded.contains(&[row, col]) {
            return Ok(());
        }
        let at = xlsx_model::cell(&self.s.name(), row, col);
        let msg = format!(
            "the comment on {at} is a threaded comment; the tool writes notes (legacy comments) only"
        );
        Err(Rejection {
            detail: format!("threaded comment {at}"),
            ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
        }
        .into())
    }
}
