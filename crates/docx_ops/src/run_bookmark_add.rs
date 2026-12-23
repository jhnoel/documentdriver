use crate::*;
use std::rc::Rc;

/// BookmarkAdd is bookmark.add (docxdriver's bookmark_add).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct BookmarkAdd {
    #[tag(
        json = "at",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: ParagraphAddress,
    #[tag(
        json = "name",
        doc = "A letter, then letters, digits or _, 40 characters at most; not one the document has."
    )]
    pub name: String,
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

impl Spec for BookmarkAdd {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opBookmarkAdd is bookmark.add's entry in the operation table.
pub(crate) fn op_bookmark_add() -> OpDef {
    OpDef {
        name: "bookmark.add".into(),
        new: Some(Rc::new(|| Box::new(BookmarkAdd::default()))),
        rules: bookmark_add_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl BookmarkAdd {
    /// Run adds a bookmark around a paragraph or a span of its final view
    /// (bookmarks.rs add), in any story: a name no bookmark uses yet (ignoring
    /// case), the next bookmark id of the document, and markers beside the
    /// span's first and last run, outside every wrapper whose edge is the
    /// span's (the bookmarked text is the same either way).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (part, p, pid) = env.text_paragraph(&self.at)?;
        let known = env.bookmarks()?;
        unused_name(&known, &self.name, "name", &[])?;
        let id = env.work().bookmark_id()?;
        env.place_bookmark(
            &part,
            p,
            &pid,
            &id,
            &self.name,
            self.select.as_ref(),
            self.occurrence.as_ref(),
        )
    }
}
