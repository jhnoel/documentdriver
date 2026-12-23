use crate::*;
use std::rc::Rc;

/// BookmarkDelete is bookmark.delete (docxdriver's bookmark_delete).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct BookmarkDelete {
    #[tag(
        json = "at",
        doc = "The bookmark, bookmark:Name as read --kind bookmarks shows it; upper and lower case are not told apart, as in Word."
    )]
    pub at: BookmarkAddress,
}

impl Spec for BookmarkDelete {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opBookmarkDelete is bookmark.delete's entry in the operation table.
pub(crate) fn op_bookmark_delete() -> OpDef {
    OpDef {
        name: "bookmark.delete".into(),
        new: Some(Rc::new(|| Box::new(BookmarkDelete::default()))),
        rules: bookmark_delete_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl BookmarkDelete {
    /// Run removes a bookmark of any story, its start and every end with its
    /// id (bookmarks.rs delete); the text is unchanged.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let name = self.at.name().unwrap_or_default();
        let (b, _) = env.find_bookmark(&name)?;
        let h = env.story_handle(&b.part)?;
        remove_bookmark(&h, &b)
    }
}
