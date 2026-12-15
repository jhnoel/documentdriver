package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// Comment splits (rulings R2: a plan that makes something and deletes
// it again writes nothing). comment.add splits runs, and wrappers such
// as a hyperlink, at the edges of its anchor; deleting the comment
// removes its markers but not the splits, which read does not show and
// the input did not have. comment.add records, for a paragraph of the
// input it split, the paragraph as the split left it; comment.delete,
// finding the paragraph back in that state once the markers are gone,
// restores the input's bytes of what the split changed
// (core.Handle.Restore).

// CommentSplit is a paragraph comment.add split runs in, and its bytes
// just after the split, before the comment's markers went in.
type CommentSplit struct {
	// Para is the paragraph, an unchanged element of the input part
	// before the split.
	Para *tree.Node
	// Split is Para's serialisation after the split.
	Split string
}

// NoteCommentSplit records that adding comment id split runs in
// paragraph s.Para, leaving it as s.Split.
func (w *Workspace) NoteCommentSplit(id string, s CommentSplit) {
	if w.splits == nil {
		w.splits = map[string]CommentSplit{}
	}
	w.splits[id] = s
}

// TakeCommentSplit returns and forgets the split comment id's adding
// recorded, and false when it recorded none.
func (w *Workspace) TakeCommentSplit(id string) (CommentSplit, bool) {
	s, ok := w.splits[id]
	delete(w.splits, id)
	return s, ok
}
