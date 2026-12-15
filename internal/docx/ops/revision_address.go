package ops

import (
	"strconv"
	"strings"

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

// revisionAt resolves the revision address `revision:number` as read
// --kind revisions lists and numbers revisions (docs/contract.md, section
// 6; rulings B39 and B46): number is a stored w:id, with "~k" for the kth
// listed revision with that id. The list is revise.Revisions over the
// body (x), then over the header and footer parts the sections use
// (view.ChromePartNames), then over the footnotes and endnotes parts,
// keeping the revisions inside a note read shows (noteFilter); revisionAt
// returns the kth of them whose w:id is the id, with its part and tree.
// It counts against the document as it stands, so `~k` is positional,
// as for a repeated paragraph id. Fewer than k is not_found; an id only
// notes read does not show hold is operation_failed (ruling R3).
// revision.accept, revision.reject and revision.convert_to_formatting
// resolve alike. The notes are rendered only when the body and the
// headers and footers hold fewer than k revisions with the id and a
// notes part has one.
func (env *Env) revisionAt(snap *model.Package, main string, x *model.XML, number string) (part string, px *model.XML, rev *tree.Node, err error) {
	id, k := splitRevisionNumber(number)
	if k < 1 {
		return "", nil, nil, reject("not_found", "at", "revision not found: %s", number)
	}
	chrome := view.ChromePartNames(snap, x)
	found := env.revisionsWithID(append([]string{main}, chrome...), main, x, id)
	if len(found) < k {
		stories, err := env.revisionStoryParts(snap, x)
		if err != nil {
			return "", nil, nil, err
		}
		inNotes := env.revisionsWithID(stories[len(chrome):], main, x, id)
		listed := len(found)
		if len(inNotes) > 0 {
			shown, err := env.noteFilter(snap)
			if err != nil {
				return "", nil, nil, err
			}
			for _, c := range inNotes {
				if shown.Holds(c.rev) {
					found = append(found, c)
				}
			}
		}
		if listed == 0 && len(found) == 0 && len(inNotes) > 0 {
			return "", nil, nil, unshownNoteRevision(number)
		}
		if len(found) < k {
			return "", nil, nil, reject("not_found", "at", "revision not found: %s", number)
		}
	}
	c := found[k-1]
	return c.part, c.x, c.rev, nil
}

// splitRevisionNumber returns the stored id and the k of a revision
// number as read shows it ("7" is 7 and 1, "7~2" is 7 and 2); the
// decoder has checked its form (isRevisionNumber).
func splitRevisionNumber(number string) (id string, k int) {
	id, dup, ok := strings.Cut(number, "~")
	if !ok {
		return id, 1
	}
	n, err := strconv.Atoi(dup)
	if err != nil || n < 2 {
		return id, 0
	}
	return id, n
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
// math.OMMLToLaTeX), whose Holds places a note revision among those a
// revision address counts. It renders the document, so
// revisionAt asks only once a notes part has a revision with the id.
func (env *Env) noteFilter(snap *model.Package) (*view.ShownNotes, error) {
	d, err := model.NewDocument(snap, env.Source)
	if err != nil {
		return nil, err
	}
	return view.NotesShownOf(d, view.Options{Equation: math.OMMLToLaTeX, SectionInventory: true})
}
