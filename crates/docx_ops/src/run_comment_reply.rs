use crate::*;
use std::collections::BTreeMap;
use std::rc::Rc;

/// CommentReply is comment.reply (docxdriver's comment_reply).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentReply {
    #[tag(json = "at", doc = "The comment replied to (comment:N).")]
    pub at: CommentAddress,
    #[tag(
        json = "text",
        chars = "xml",
        doc = "The reply, plain text; \\n starts a new paragraph."
    )]
    pub text: String,
}

impl Commented for CommentReply {}

impl Spec for CommentReply {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCommentReply is comment.reply's entry in the operation table.
pub(crate) fn op_comment_reply() -> OpDef {
    OpDef {
        name: "comment.reply".into(),
        new: Some(Rc::new(|| Box::new(CommentReply::default()))),
        rules: comment_reply_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl CommentReply {
    /// Run replies to a comment (comments.rs reply_comment_typed): the reply's
    /// records in all four comment parts, threaded under the parent's
    /// paragraph id, and its anchor where Word puts one: its range markers
    /// right after the parent's and its reference run right after the
    /// parent's, in whichever story the parent is anchored. A parent without
    /// a commentsExtended record gets one, so the reply's names it.
    /// docxdriver anchors only a parent whose three anchors are all in the
    /// body, and leaves the reply unanchored otherwise (W2). A parent with no
    /// reference run is refused; one without a paragraph id gets one.
    /// Comments are not tracked, so both change modes write the same.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let ws = env.work();
        env.existing_comment_parts()?;
        let mut parent = env.comment(&self.at)?;
        // The reply's records go to all four parts: a missing one must be
        // registrable, checked before any change.
        env.comment_parts()?;
        let anchors = env.anchors(&BTreeMap::from([(parent.id.clone(), true)]))?;
        let first = |local: &str| anchors.iter().find(|a| docx_model::is_w(a.n, local));
        let start = first("commentRangeStart");
        let end = first("commentRangeEnd");
        let Some(reference) = first("r") else {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "comment {} has no reference in the document, so a reply has nowhere to be anchored",
                    parent.id
                ),
            ));
        };
        // A parent without a paragraph id gets one, and one without a
        // commentsExtended record gets one, so the reply's paraIdParent
        // names it.
        parent = ws.ensure_comment_para_id(&parent)?;
        if parent.para_id.is_empty() {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "comment {} has no paragraph, so a reply cannot be threaded under it",
                    parent.id
                ),
            ));
        }
        if ws.comment_done(&parent)?.is_none() {
            ws.set_comment_done(&parent, false)?;
        }
        let id = ws.comment_id()?;
        let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
        let place = |a: &Anchor, frag: &str| -> std::result::Result<(), gostd::Error> {
            let h = env.editor(&a.part, a.n);
            let Some(at) = a.n.parent() else {
                return Err(gostd::errors::new(
                    "comment.reply: the anchor has no parent",
                ));
            };
            let nodes = h.workspace().parse(at, frag.as_bytes(), &ns)?;
            h.place_at(at, nodes.first().copied(), docx_model::next_element(a.n))
        };
        let w = format!(r#"w:id="{id}""#);
        // A range needs both markers: the reply gets one only where the
        // parent has both.
        if let (Some(start), Some(end)) = (start, end) {
            place(start, &format!("<w:commentRangeStart {w}/>"))?;
            place(end, &format!("<w:commentRangeEnd {w}/>"))?;
        }
        place(
            reference,
            &format!(
                r#"<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference {w}/></w:r>"#
            ),
        )?;
        let para_id = ws.comment_para_id()?;
        let durable = ws.durable_id(&para_id, &env.author, &self.text)?;
        ws.add_comment_records(&docx_edit::NewComment {
            id,
            para_id,
            parent_para_id: parent.para_id,
            author: env.author.clone(),
            initials: initials(&env.author),
            date: env.now.utc().format(docx_revise::DATE_LAYOUT),
            text: self.text.clone(),
            durable_id: durable,
        })
        .map_err(|err| {
            if err.is(&opc::err_content_types()) {
                return unreadable(
                    "",
                    "a comments part must be added, but the package's content types cannot register it",
                    fault_text(&err),
                );
            }
            err
        })
    }
}
