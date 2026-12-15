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
	// unnumbered are the revisions inside these notes the markup
	// writes with no number (Collides).
	unnumbered map[*tree.Node]bool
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
	s.unnumbered = r.unnumbered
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

// Collides reports whether rev, a revision inside one of s's notes,
// repeats the id of a revision another story holds: the body, a header
// or footer part the sections use, or a note s shows earlier in story
// order (the footnotes part, then the endnotes part, each in document
// order). The markup s came from writes such a revision with no number,
// so read does not list it and revision:N never names it (T37, ruling
// Q1 (c)); only all settles it. A nil s reports nothing.
func (s *ShownNotes) Collides(rev *tree.Node) bool {
	return s != nil && s.unnumbered[rev]
}
