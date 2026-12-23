use crate::*;
use std::rc::Rc;

/// BookmarkMove is bookmark.move (docxdriver's bookmark_move).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct BookmarkMove {
    #[tag(
        json = "at",
        doc = "The bookmark, bookmark:Name as read --kind bookmarks shows it; upper and lower case are not told apart, as in Word."
    )]
    pub at: BookmarkAddress,
    #[tag(json = "to", doc = "The paragraph the bookmark moves to.")]
    pub to: ParagraphAddress,
    #[tag(
        json = "select",
        default_ = "null",
        doc = "The exact text, as read shows it. Left out: the whole paragraph."
    )]
    pub select: Option<String>,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of select, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
}

impl Spec for BookmarkMove {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opBookmarkMove is bookmark.move's entry in the operation table.
pub(crate) fn op_bookmark_move() -> OpDef {
    OpDef {
        name: "bookmark.move".into(),
        new: Some(Rc::new(|| Box::new(BookmarkMove::default()))),
        rules: bookmark_move_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl BookmarkMove {
    /// Run moves a bookmark to a paragraph or a span of one, in any story
    /// (bookmarks.rs move_to): its markers are removed and placed anew with its
    /// id and name, as bookmark.add places them.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let name = self.at.name().unwrap_or_default();
        let (b, _) = env.find_bookmark(&name)?;
        let (part, p, pid) = env.text_paragraph(&self.to).map_err(|err| {
            amend_rejection(err, |r| {
                if r.field == "at" {
                    r.field = "to".into();
                }
            })
        })?;
        let h = env.story_handle(&b.part)?;
        remove_bookmark(&h, &b)?;
        env.place_bookmark(
            &part,
            p,
            &pid,
            &b.id,
            &b.name,
            self.select.as_ref(),
            self.occurrence.as_ref(),
        )
    }
}
