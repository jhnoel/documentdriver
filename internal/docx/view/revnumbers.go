package view

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// RevisionNumber is the number read shows the kth listed revision (k
// from 1) with the stored w:id id under (docs/contract.md, section 6;
// ruling B46): the id for the first, "id~k" for each later one, as a
// repeated paragraph id is numbered.
func RevisionNumber(id string, k int) string {
	if k <= 1 {
		return id
	}
	return id + "~" + strconv.Itoa(k)
}

// RevisionNumbers are the numbers of the revisions whose id an earlier
// listed revision holds: the kth with an id (k from 2) maps to "id~k".
// A revision it does not hold is shown under its stored id. Nil when no
// listed id repeats.
type RevisionNumbers map[*tree.Node]string

// Of returns the number read shows revision rev under.
func (m RevisionNumbers) Of(rev *tree.Node) string {
	if v, ok := m[rev]; ok {
		return v
	}
	return model.AttrOr(rev, "id")
}

// numberRevisions numbers revs, read --kind revisions' list in order:
// the first revision with an id keeps it, the kth after it is "id~k".
// It returns nil when no id repeats.
func numberRevisions(revs []*tree.Node) RevisionNumbers {
	seen := make(map[string]int, len(revs))
	var out RevisionNumbers
	for _, rev := range revs {
		id := model.AttrOr(rev, "id")
		seen[id]++
		if k := seen[id]; k > 1 {
			if out == nil {
				out = RevisionNumbers{}
			}
			out[rev] = RevisionNumber(id, k)
		}
	}
	return out
}

// storyRevisions lists, in read --kind revisions' order, the revisions
// of the main document x and of the header and footer parts the
// sections use (ChromePartNames), read with part: per part
// revise.Revisions, the one walk the list and the revision address
// resolver share.
func storyRevisions(pkg *model.Package, x *model.XML, part func(string) (*model.XML, bool)) []*tree.Node {
	out := revise.Revisions(revise.Scope(x))
	for _, name := range ChromePartNames(pkg, x) {
		if px, ok := part(name); ok && px.Root() != nil {
			out = append(out, revise.Revisions(px.Root())...)
		}
	}
	return out
}

// noteRevisions lists the revisions of the footnotes and endnotes parts,
// read with part, in read --kind revisions' order (each part's
// revise.Revisions from its root), keeping those keep accepts.
func noteRevisions(part func(string) (*model.XML, bool), keep func(*tree.Node) bool) []*tree.Node {
	var out []*tree.Node
	for _, name := range []string{footnotesPart, endnotesPart} {
		x, ok := part(name)
		if !ok || x.Root() == nil {
			continue
		}
		for _, rev := range revise.Revisions(x.Root()) {
			if keep(rev) {
				out = append(out, rev)
			}
		}
	}
	return out
}

// StoryRevisionNumbers numbers the revisions of the body and of the
// header and footer parts the sections use, as read's markup shows them
// when the footnotes and endnotes hold no revision (with note revisions,
// NotesShownOf's Number). Nil when no id repeats.
func StoryRevisionNumbers(pkg *model.Package, x *model.XML) RevisionNumbers {
	if !idsRepeat(append([]*model.XML{x}, partsOf(pkg.Part, ChromePartNames(pkg, x))...)) {
		return nil
	}
	return numberRevisions(storyRevisions(pkg, x, pkg.Part))
}

// partsOf returns the parsed parts of names that part finds.
func partsOf(part func(string) (*model.XML, bool), names []string) []*model.XML {
	var out []*model.XML
	for _, name := range names {
		if x, ok := part(name); ok {
			out = append(out, x)
		}
	}
	return out
}

// idsRepeat reports whether two revision-like elements of xs (an
// insertion, deletion or move wrapper, a cell mark, or an element whose
// local name ends in "Change") carry the same w:id: a cheap test, over a superset
// of the listed revisions, that numbering can find no repeat when it is
// false. One walk of each tree; no list of paragraphs is built.
func idsRepeat(xs []*model.XML) bool {
	seen := map[string]bool{}
	repeat := false
	for _, x := range xs {
		if x == nil || x.Root() == nil {
			continue
		}
		x.Root().Walk(func(n *tree.Node) bool {
			if !model.IsElement(n) || !(model.IsRevIns(n) || model.IsRevDel(n) || strings.HasSuffix(n.Local(), "Change") ||
				strings.HasPrefix(n.Local(), "cell")) {
				return !repeat
			}
			id, ok := model.Attr(n, "id")
			if !ok {
				return !repeat
			}
			repeat = repeat || seen[id]
			seen[id] = true
			return !repeat
		})
		if repeat {
			return true
		}
	}
	return false
}

// revisionNumbers returns the numbers the markup shows revisions under
// (ruling B46): read --kind revisions' list (the body, the header and
// footer parts the sections use, then the revisions inside the
// footnotes and endnotes the asides show) numbered by numberRevisions.
// It is nil, after one walk of those parts, when no id repeats; it
// renders the document once more (to learn which notes are shown) only
// when a note revision's id repeats.
func (r *renderer) revisionNumbers(ids map[*tree.Node]model.ParaID) RevisionNumbers {
	parts := append([]*model.XML{r.main}, partsOf(r.part, ChromePartNames(r.pkg, r.main))...)
	notes := partsOf(r.part, []string{footnotesPart, endnotesPart})
	if !idsRepeat(append(parts, notes...)) {
		return nil
	}
	revs := storyRevisions(r.pkg, r.main, r.part)
	all := noteRevisions(r.part, func(*tree.Node) bool { return true })
	if len(all) == 0 || !idsRepeatIn(revs, all) {
		return numberRevisions(revs)
	}
	opt := r.opt
	opt.StoriesOnce = true // as in NotesShownOf
	pre := newRenderer(r.doc, r.main, r.view, opt, r.overlay, r.agent)
	pre.numbersDecided = true
	shown := NotesShown(pre.renderParts(ids, nil))
	if pre.err != nil {
		r.err = pre.err
		return nil
	}
	return numberRevisions(append(revs, noteRevisions(r.part, shown.Holds)...))
}

// idsRepeatIn reports whether a revision of notes repeats the id of a
// revision of stories or of another of notes: whether the notes' numbers
// depend on which notes are shown.
func idsRepeatIn(stories, notes []*tree.Node) bool {
	seen := map[string]bool{}
	for _, rev := range stories {
		seen[model.AttrOr(rev, "id")] = true
	}
	for _, rev := range notes {
		id := model.AttrOr(rev, "id")
		if seen[id] {
			return true
		}
		seen[id] = true
	}
	return false
}

// number is the escaped number revision rev shows in the markup
// (RevisionNumbers.Of over the render's numbers).
func (r *renderer) number(rev *tree.Node) string {
	return escapeAttr(r.numbers.Of(rev))
}
