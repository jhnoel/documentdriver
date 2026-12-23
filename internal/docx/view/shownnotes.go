package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// ShownNote is a footnote or endnote whose body read's aside shows: the
// notes part it is in (as Region.Part) and its w:footnote or w:endnote
// element.
type ShownNote struct {
	Part string
	Note *tree.Node
}

// ShownNotes are the notes one render's asides show.
type ShownNotes struct {
	// Order lists them as the markup does: footnotes, then endnotes,
	// each in the aside's order.
	Order []ShownNote
	set   map[*tree.Node]bool
	// numbers are the numbers the render's markup shows revisions
	// under whose id repeats (Number).
	numbers RevisionNumbers
}

// NotesShown returns the notes r's asides show: for each note region
// (Region.Kind RegionNote) the w:footnote or w:endnote element holding
// its paragraphs, each once, in region order. The asides' choice of
// notes (surface.go's renderParts) is the only rule; a note whose body
// renders no block has no region and is not listed.
func NotesShown(r *Rendered) *ShownNotes {
	s := &ShownNotes{set: map[*tree.Node]bool{}}
	if r == nil {
		return s
	}
	s.numbers = r.numbers
	for _, g := range r.Regions {
		if g.Kind != RegionNote {
			continue
		}
		for _, p := range g.Paragraphs {
			note := noteOf(p)
			if note == nil || s.set[note] {
				continue
			}
			s.set[note] = true
			s.Order = append(s.Order, ShownNote{Part: g.Part, Note: note})
		}
	}
	return s
}

// NotesShownOf renders d as agents read it (RenderAgent, the Markup
// view, opt) and returns NotesShown of that render.
func NotesShownOf(d *model.Document, opt Options) (*ShownNotes, error) {
	opt.StoriesOnce = true // a note is shown once, whatever refers to it
	r, err := RenderAgent(d, Markup, opt)
	if err != nil {
		return nil, err
	}
	return NotesShown(r), nil
}

// Holds reports whether n is inside one of s's notes: the nearest
// w:footnote or w:endnote ancestor of n (n itself included) is in s.
// A nil s holds nothing.
func (s *ShownNotes) Holds(n *tree.Node) bool {
	if s == nil {
		return false
	}
	note := noteOf(n)
	return note != nil && s.set[note]
}

// noteOf returns the nearest w:footnote or w:endnote ancestor of n, n
// itself included, or nil when n is in no note.
func noteOf(n *tree.Node) *tree.Node {
	for a := n; a != nil; a = a.Parent() {
		if model.IsW(a, "footnote") || model.IsW(a, "endnote") {
			return a
		}
	}
	return nil
}

// Number returns the number the markup s came from shows revision rev
// under (ruling B46): its w:id, with "~k" when it is the kth revision
// with that id in read --kind revisions' order (the body, the header and
// footer parts the sections use, then the revisions of the notes s
// shows). A nil s gives the stored id.
func (s *ShownNotes) Number(rev *tree.Node) string {
	if s == nil {
		return model.AttrOr(rev, "id")
	}
	return s.numbers.Of(rev)
}
