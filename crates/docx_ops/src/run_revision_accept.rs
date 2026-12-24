use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// AcceptRevisions is revision.accept (docxdriver's revision_settle with
/// action accept).
#[derive(Clone, Default, godrive::Plan)]
pub struct AcceptRevisions {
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

impl Spec for AcceptRevisions {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opRevisionAccept is revision.accept's entry in the operation table.
pub(crate) fn op_revision_accept() -> OpDef {
    OpDef {
        name: "revision.accept".into(),
        new: Some(Rc::new(|| Box::new(AcceptRevisions::default()))),
        rules: revision_rules(
            |a: &AcceptRevisions| (a.at.clone(), a.all, a.author.clone()),
            "revision.accept",
        ),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl AcceptRevisions {
    /// Run accepts the revisions.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.settle(self.at.as_ref(), self.author.as_ref(), true)
    }
}

impl Env {
    /// settle settles revisions (revisions.rs accept_reject_all and
    /// accept_reject_one_typed): the one revision at names (revisionAt: in
    /// the body, a header or footer, or a footnote or endnote read shows; an
    /// id two listed revisions share is refused as ambiguous, where
    /// docxdriver settles the first), or a
    /// selection: every revision of the body, of the header and footer parts
    /// the sections use and of the notes parts (all), or those of the body paragraphs at lists,
    /// narrowed to one author's when author is given. A rejection then drops
    /// the list definitions it orphaned. It writes no revision, so both change
    /// modes run it alike.
    pub(crate) fn settle(
        self: &Rc<Self>,
        at: Option<&RevisionScope>,
        author: Option<&RevisionAuthor>,
        accept: bool,
    ) -> std::result::Result<(), gostd::Error> {
        let (main, x) = self.main()?;
        let snap = self.read_model();
        let main_name = main.strip_prefix('/').unwrap_or(&main);
        let numbering = snap.numbering_part_name();
        let referenced = || {
            let mut roots: Vec<Node> = x.root().into_iter().collect();
            roots.extend(self.word_parts(main_name, &numbering));
            docx_revise::referenced_num_ids(&roots)
        };
        let before = if accept {
            Default::default()
        } else {
            referenced()
        };
        match at {
            Some(at) if !at.id.is_empty() => self.settle_one(&snap, &main, &x, &at.id, accept)?,
            _ => {
                self.settle_selected(&snap, &main, &x, at, author, accept)?;
            }
        }
        if accept {
            return Ok(());
        }
        let after = referenced();
        let orphaned = docx_revise::orphaned(&before, &after);
        if orphaned.is_empty() {
            return Ok(());
        }
        let Some(nx) = self.part(&numbering) else {
            return Ok(());
        };
        let h = self.work().core().part(&numbering)?;
        docx_revise::drop_orphaned_lists(&h, nx.root(), &orphaned)?;
        Ok(())
    }

    /// settleOne settles the one revision revision:id names (revisionAt: the
    /// revision read lists under that number, "N" or "N~k", in the body, a
    /// header or footer the sections use, or a footnote or endnote read
    /// shows; none is not_found, only in notes read does not show
    /// operation_failed).
    pub(crate) fn settle_one(
        self: &Rc<Self>,
        snap: &Rc<docx_model::Package>,
        main: &str,
        x: &docx_model::XML,
        id: &str,
        accept: bool,
    ) -> std::result::Result<(), gostd::Error> {
        let (part, px, rev) = self.revision_at(snap, main, x, id)?;
        self.settle_part(&part, &px, Some(Rc::new(move |n| n == rev)), accept)?;
        Ok(())
    }

    /// settleSelected settles every revision of the body and of the other
    /// stories all covers (revisionStoryParts: the header and footer parts
    /// the sections use and the footnotes and endnotes parts, as Word's
    /// Accept All and Reject All do; docxdriver 0.5.2 leaves the notes), or, when at lists paragraphs, those of the listed body
    /// paragraphs (revise.Owners); author narrows either. A header, footer or
    /// notes part is opened as a region only when it has a revision to settle
    /// under a narrowed selection, so that an untouched part stays
    /// undeclared. It returns how many revisions it settled.
    pub(crate) fn settle_selected(
        self: &Rc<Self>,
        snap: &docx_model::Package,
        main: &str,
        x: &docx_model::XML,
        at: Option<&RevisionScope>,
        author: Option<&RevisionAuthor>,
        accept: bool,
    ) -> std::result::Result<i64, gostd::Error> {
        let mut paragraphs: Option<HashMap<Node, bool>> = None;
        if let Some(at) = at.filter(|at| at.id.is_empty()) {
            let set = paragraphs.insert(HashMap::new());
            for a in &at.paragraphs {
                let (p, _) = self.paragraph(a)?;
                set.insert(p, true);
            }
        }
        let by_paragraph = paragraphs.is_some();
        let sel = docx_revise::selection(paragraphs, author.map(|a| a.0.as_str()));
        let mut count = self.settle_part(main, x, sel.clone(), accept)?;
        if by_paragraph {
            return Ok(count);
        }
        for part in self.revision_story_parts(snap, x)? {
            let Some(px) = self.part(&part) else {
                continue;
            };
            if sel.is_some()
                && !docx_revise::scope(&px).is_some_and(|scope| has_revision(scope, sel.as_deref()))
            {
                continue;
            }
            count += self.settle_part(&part, &px, sel.clone(), accept)?;
        }
        Ok(count)
    }

    /// settle_part settles the revisions sel picks (None: all) in the story
    /// of part, whose tree is x, with the workspace's join hook, and returns
    /// how many it settled.
    fn settle_part(
        self: &Rc<Self>,
        part: &str,
        x: &docx_model::XML,
        select: Option<Rc<dyn Fn(Node) -> bool>>,
        accept: bool,
    ) -> std::result::Result<i64, gostd::Error> {
        let Some(scope) = docx_revise::scope(x) else {
            return Ok(0);
        };
        let env = self.clone();
        let o = docx_revise::Options {
            accept,
            select,
            join: Some(Rc::new(
                move |h: &ooxml_edit::Handle, survivor, absorbed, restored| {
                    env.join(h, survivor, absorbed, restored)
                },
            )),
            drop_emptied_links: true,
            ..Default::default()
        };
        docx_revise::settle(&self.story(part, scope), scope, &o)
    }

    /// part returns the working tree of a part that exists and parses.
    pub(crate) fn part(&self, name: &str) -> Option<Rc<docx_model::XML>> {
        let ws = self.work();
        if !ws.package().has(name) {
            return None;
        }
        let doc = ws.tree(name).ok()?;
        doc.root()?;
        Some(Rc::new(docx_model::XML { doc }))
    }

    /// join records a paragraph join of any story (the body, a header, a
    /// footer, the notes) with the workspace (identity and the gone id), before
    /// settling moves the content: one identity rule in every story (ruling
    /// B37).
    pub(crate) fn join(
        &self,
        h: &ooxml_edit::Handle,
        survivor: Node,
        absorbed: Node,
        restored: bool,
    ) -> std::result::Result<(), gostd::Error> {
        self.work()
            .join_paragraphs(h, survivor, absorbed, restored)?;
        Ok(())
    }
}
