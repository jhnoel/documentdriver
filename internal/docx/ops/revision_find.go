package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// revisionFound is the revision a revision address names: its part,
// that part's working tree and the revision element.
type revisionFound struct {
	part string
	x    *model.XML
	rev  *tree.Node
}

// findRevision resolves revision:id (docs/contract.md section 6): the
// first revision revise.FindRevisions finds with that id in story order,
// the main document, then the header and footer parts the sections use
// (view.ChromePartNames), then the footnotes and endnotes parts
// (revisionStoryParts after the chrome), where only a revision inside a
// note read shows, and that read numbers, counts (noteFilter: ShownNotes.Holds, and not
// ShownNotes.Collides). It is not_found at at when no story has one, and
// operation_failed at at when only notes read does not show have one
// (ruling R3).
func (env *Env) findRevision(snap *model.Package, main string, x *model.XML, id string) (revisionFound, error) {
	chrome := view.ChromePartNames(snap, x)
	for i, part := range append([]string{main}, chrome...) {
		px := x
		if i > 0 {
			var ok bool
			if px, ok = env.part(part); !ok {
				continue
			}
		}
		if revs := revise.FindRevisions(revise.Scope(px), id); len(revs) > 0 {
			rev := revs[0]
			return revisionFound{part: part, x: px, rev: rev}, nil
		}
	}
	stories, err := env.revisionStoryParts(snap, x)
	if err != nil {
		return revisionFound{}, err
	}
	notes := stories[len(chrome):]
	var found []revisionFound
	for _, part := range notes {
		px, ok := env.part(part)
		if !ok {
			continue
		}
		for _, n := range revise.Revisions(revise.Scope(px)) {
			if v, ok := model.Attr(n, "id"); ok && v == id {
				found = append(found, revisionFound{part: part, x: px, rev: n})
			}
		}
	}
	if len(found) == 0 {
		return revisionFound{}, reject("not_found", "at", "revision not found: %s", id)
	}
	shown, err := env.noteFilter(snap)
	if err != nil {
		return revisionFound{}, err
	}
	for _, c := range found {
		if shown.Holds(c.rev) && !shown.Collides(c.rev) {
			return c, nil
		}
	}
	return revisionFound{}, unshownNoteRevision(id)
}

// unshownNoteRevision is the refusal of a revision address whose only
// revisions are in notes read does not show (ruling R3).
func unshownNoteRevision(id string) error {
	return reject("operation_failed", "at", "revision %s is in a footnote or endnote read does not show (nothing references it)", id)
}

// noteFilter returns the notes read shows in the working document
// (view.NotesShownOf over the working package, snap, with
// math.OMMLToLaTeX), whose Holds and Collides place a note revision
// among those a revision address names. It renders the document, so
// callers ask only once a notes part has a revision with the id.
func (env *Env) noteFilter(snap *model.Package) (*view.ShownNotes, error) {
	d, err := model.NewDocument(snap, env.Source)
	if err != nil {
		return nil, err
	}
	return view.NotesShownOf(d, view.Options{Equation: math.OMMLToLaTeX, SectionInventory: true})
}
