use crate::*;
use std::rc::Rc;

/// RejectRevisions is revision.reject (docxdriver's revision_settle with
/// action reject).
#[derive(Clone, Default, godrive::Plan)]
pub struct RejectRevisions {
    #[tag(
        json = "at",
        doc = "One revision (`revision:7`), or the body paragraph, or list of them, whose revisions are settled. Not with `all`.",
        default_ = "null"
    )]
    pub at: Option<RevisionScope>,
    #[tag(
        json = "all,omitzero",
        doc = "Every revision: those of the body, of the headers and footers the sections use, and of footnotes and endnotes.",
        default_ = "false"
    )]
    pub all: bool,
    #[tag(
        json = "author",
        doc = "Only this author's revisions (with all or paragraphs).",
        default_ = "null"
    )]
    pub author: Option<RevisionAuthor>,
}

impl Spec for RejectRevisions {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opRevisionReject is revision.reject's entry in the operation table.
pub(crate) fn op_revision_reject() -> OpDef {
    OpDef {
        name: "revision.reject".into(),
        new: Some(Rc::new(|| Box::new(RejectRevisions::default()))),
        rules: revision_rules(
            |a: &RejectRevisions| (a.at.clone(), a.all, a.author.clone()),
            "revision.reject",
        ),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl RejectRevisions {
    /// Run rejects the revisions (the shared settle is in
    /// run_revision_accept.rs).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.settle(self.at.as_ref(), self.author.as_ref(), false)
    }
}
