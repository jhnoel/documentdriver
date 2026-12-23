package ops

// BookmarkRename is bookmark.rename (docxdriver's bookmark_rename).
type BookmarkRename struct {
	At   BookmarkAddress `json:"at"`
	Name string          `json:"name" doc:"The new name."`
}

// opBookmarkRename is bookmark.rename's entry in the operation table.
var opBookmarkRename = OpDef{
	Name: "bookmark.rename", New: func() Spec { return &BookmarkRename{} },
	Rules: bookmarkRenameRules, Track: Untracked, Direct: Same,
}

// Run renames a bookmark of any story (bookmarks.rs rename): the new name
// may be the old one in another case, but no other bookmark's. Renaming
// to the name it has writes nothing. The bookmark's copy in the other
// branch of an mc:AlternateContent is renamed with it.
func (o *BookmarkRename) Run(env *Env) error {
	name, _ := o.At.Name()
	b, known, err := env.findBookmark(name)
	if err != nil {
		return err
	}
	if err := unusedName(known, o.Name, "name", b.starts()); err != nil {
		return err
	}
	if b.name == o.Name {
		return nil
	}
	h, err := env.storyHandle(b.part)
	if err != nil {
		return err
	}
	for _, n := range b.starts() {
		if err := h.SetNodeAttr(n, qualified(n, "name"), o.Name); err != nil {
			return err
		}
	}
	return nil
}
