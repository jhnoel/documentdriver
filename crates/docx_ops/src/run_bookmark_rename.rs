use crate::*;
use std::rc::Rc;

/// BookmarkRename is bookmark.rename (docxdriver's bookmark_rename).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct BookmarkRename {
    #[tag(
        json = "at",
        doc = "The bookmark, bookmark:Name as read --kind bookmarks shows it; upper and lower case are not told apart, as in Word."
    )]
    pub at: BookmarkAddress,
    #[tag(json = "name", doc = "The new name.")]
    pub name: String,
}

impl Spec for BookmarkRename {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opBookmarkRename is bookmark.rename's entry in the operation table.
pub(crate) fn op_bookmark_rename() -> OpDef {
    OpDef {
        name: "bookmark.rename".into(),
        new: Some(Rc::new(|| Box::new(BookmarkRename::default()))),
        rules: bookmark_rename_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl BookmarkRename {
    /// Run renames a bookmark of any story (bookmarks.rs rename): the new name
    /// may be the old one in another case, but no other bookmark's. Renaming
    /// to the name it has writes nothing. The bookmark's copy in the other
    /// branch of an mc:AlternateContent is renamed with it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let name = self.at.name().unwrap_or_default();
        let (b, known) = env.find_bookmark(&name)?;
        unused_name(&known, &self.name, "name", &b.starts())?;
        if b.name == self.name {
            return Ok(());
        }
        let h = env.story_handle(&b.part)?;
        for n in b.starts() {
            h.set_node_attr(n, &qualified(n, "name"), &self.name)?;
        }
        let names = [&b.name, &self.name].map(|name| format!("bookmark:{name}"));
        env.renamed.borrow_mut().push(names.into());
        Ok(())
    }
}
