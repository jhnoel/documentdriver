package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// noteRevisions are the revisions of one footnote or endnote, as
// revise.Revisions lists them.
type noteRevisions struct {
	note *tree.Node
	revs []*tree.Node
}

// noteCollisions returns the revisions inside the notes the asides show
// that repeat the id of a revision another story holds (ShownNotes.Collides):
// the body, a header or footer part the sections use, or a note shown
// earlier in story order. Revisions within one note that share an id are
// not collisions (a story's own duplicates, as the body's). It costs one
// walk of the notes parts when they hold no revision, and renders the
// document once more (to learn which notes are shown) only when two
// stories' ids meet.
func (r *renderer) noteCollisions(ids map[*tree.Node]model.ParaID) map[*tree.Node]bool {
	var notes []noteRevisions
	inNotes := map[string]int{}
	for _, part := range []string{footnotesPart, endnotesPart} {
		x, ok := r.part(part)
		if !ok || x.Root() == nil {
			continue
		}
		for note := range x.Root().ChildrenSeq() {
			if !model.IsW(note, "footnote") && !model.IsW(note, "endnote") {
				continue
			}
			revs := revise.Revisions(note)
			if len(revs) == 0 {
				continue
			}
			notes = append(notes, noteRevisions{note: note, revs: revs})
			seen := map[string]bool{}
			for _, rev := range revs {
				id := model.AttrOr(rev, "id")
				if !seen[id] {
					seen[id] = true
					inNotes[id]++
				}
			}
		}
	}
	if len(notes) == 0 {
		return nil
	}
	taken := map[string]bool{}
	add := func(revs []*tree.Node) {
		for _, rev := range revs {
			taken[model.AttrOr(rev, "id")] = true
		}
	}
	add(revise.Revisions(revise.Scope(r.main)))
	for _, name := range ChromePartNames(r.pkg, r.main) {
		if x, ok := r.part(name); ok && x.Root() != nil {
			add(revise.Revisions(x.Root()))
		}
	}
	meet := false
	for id, n := range inNotes {
		if n > 1 || taken[id] {
			meet = true
			break
		}
	}
	if !meet {
		return nil
	}
	pre := newRenderer(r.doc, r.main, r.view, r.opt, r.overlay, r.agent)
	pre.numbersDecided = true
	shown := NotesShown(pre.renderParts(ids, nil))
	if pre.err != nil {
		r.err = pre.err
		return nil
	}
	out := map[*tree.Node]bool{}
	for _, nr := range notes {
		if !shown.set[nr.note] {
			continue
		}
		for _, rev := range nr.revs {
			if taken[model.AttrOr(rev, "id")] {
				out[rev] = true
			}
		}
		add(nr.revs)
	}
	return out
}

// markNumber is the escaped number a paragraph mark's revision m shows
// as data-break-ins or data-break-del: its w:id, empty when it is a note
// revision whose id another story holds (noteCollisions).
func (c *partCtx) markNumber(m *tree.Node) string {
	if c.r.unnumbered[m] {
		return ""
	}
	return escapeAttr(model.AttrOr(m, "id"))
}
