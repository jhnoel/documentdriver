package ops

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// revisionMatch is one revision a revision address may name: its part,
// that part's working tree and the revision element.
type revisionMatch struct {
	part string
	x    *model.XML
	rev  *tree.Node
}

// revisionAt resolves the revision address `revision:id` as read --kind
// revisions lists revisions (docs/contract.md, section 6; ruling B39):
// among those revise.Revisions lists in the body (x), then in the header
// and footer parts the sections use (view.ChromePartNames), then in the
// footnotes and endnotes read shows and numbers (noteFilter: Holds and
// not Collides; a note revision whose id an earlier story holds has no
// number and is not listed, so it never matches), the one whose w:id is
// id. It returns that revision with its part and tree. No such revision
// is not_found; two or more are ambiguous, because an address names one
// thing and read shows them all under the same number; an id only notes
// read does not show hold is operation_failed (ruling R3).
// revision.accept, revision.reject and revision.convert_to_formatting
// refuse alike, and a paragraph list or all reaches them. The notes are
// rendered only when the body and the headers and footers have no
// revision with the id and a notes part has one.
func (env *Env) revisionAt(snap *model.Package, main string, x *model.XML, id string) (part string, px *model.XML, rev *tree.Node, err error) {
	chrome := view.ChromePartNames(snap, x)
	found := env.revisionsWithID(append([]string{main}, chrome...), main, x, id)
	if len(found) == 0 {
		stories, err := env.revisionStoryParts(snap, x)
		if err != nil {
			return "", nil, nil, err
		}
		inNotes := env.revisionsWithID(stories[len(chrome):], main, x, id)
		if len(inNotes) == 0 {
			return "", nil, nil, reject("not_found", "at", "revision not found: %s", id)
		}
		shown, err := env.noteFilter(snap)
		if err != nil {
			return "", nil, nil, err
		}
		for _, c := range inNotes {
			if shown.Holds(c.rev) && !shown.Collides(c.rev) {
				found = append(found, c)
			}
		}
		if len(found) == 0 {
			return "", nil, nil, unshownNoteRevision(id)
		}
	}
	if len(found) == 1 {
		return found[0].part, found[0].x, found[0].rev, nil
	}
	return "", nil, nil, reject("ambiguous", "at",
		"revision:%s names %s revisions (read lists each with this id); settle them by paragraph (at: [paragraph ids]) or with all",
		id, strconv.Itoa(len(found)))
}

// revisionsWithID returns the revisions revise.Revisions lists in parts,
// in order, whose w:id is id; main is the main part, whose working tree
// is x.
func (env *Env) revisionsWithID(parts []string, main string, x *model.XML, id string) []revisionMatch {
	var out []revisionMatch
	for _, name := range parts {
		sx := x
		if name != main {
			var ok bool
			if sx, ok = env.part(name); !ok {
				continue
			}
		}
		for _, n := range revise.Revisions(revise.Scope(sx)) {
			if v, ok := model.Attr(n, "id"); ok && v == id {
				out = append(out, revisionMatch{part: name, x: sx, rev: n})
			}
		}
	}
	return out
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
// revisionAt asks only once a notes part has a revision with the id.
func (env *Env) noteFilter(snap *model.Package) (*view.ShownNotes, error) {
	d, err := model.NewDocument(snap, env.Source)
	if err != nil {
		return nil, err
	}
	return view.NotesShownOf(d, view.Options{Equation: math.OMMLToLaTeX, SectionInventory: true})
}
