use crate::*;
use std::rc::Rc;

/// CommentSetStatus is comment.set_status (docxdriver's comment_set_status).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentSetStatus {
    #[tag(json = "at", doc = "The comment (comment:N).")]
    pub at: CommentAddress,
    #[tag(json = "status", doc = "The state of the comment's whole thread.")]
    pub status: CommentStatus,
}

impl Commented for CommentSetStatus {}

impl Spec for CommentSetStatus {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCommentSetStatus is comment.set_status's entry in the operation table.
pub(crate) fn op_comment_set_status() -> OpDef {
    OpDef {
        name: "comment.set_status".into(),
        new: Some(Rc::new(|| Box::new(CommentSetStatus::default()))),
        rules: comment_at_rules::<CommentSetStatus>(
            r#"{"op":"comment.set_status","at":"comment:x1","status":"open"}"#,
        ),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl CommentSetStatus {
    /// Run resolves or reopens a comment (comments.rs resolve_comment_typed):
    /// w15:done on its commentsExtended record, written where it has none,
    /// and the commentsExtended part added where the document has none
    /// (docxdriver registers the comment parts and writes none of them, W1).
    /// A comment already so writes nothing; one without a paragraph id gets
    /// one.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let ws = env.work();
        env.existing_comment_parts()?;
        let mut c = env.comment(&self.at)?;
        let want = self.status.0 == "resolved";
        if ws.comment_done(&c)?.unwrap_or_default() == want {
            return Ok(());
        }
        // A comment without a paragraph id gets one, so that a
        // commentsExtended record can carry its status (docxdriver writes
        // a record naming the empty id, which its gate refuses).
        c = ws.ensure_comment_para_id(&c)?;
        if c.para_id.is_empty() {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "comment {} has no paragraph, so no commentsExtended record can carry its status",
                    c.id
                ),
            ));
        }
        ws.set_comment_done(&c, want).map_err(|err| {
            if err.is(&opc::err_content_types()) {
                return unreadable(
                    "",
                    "the comment's status needs a new part (commentsExtended), but the package's content types cannot register it",
                    fault_text(&err),
                );
            }
            err
        })
    }
}
