package edit

import (
	"math"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Ids the document uses and does not define.
//
// A paragraph can name a list, a note, a comment or a relationship the
// document has no definition of (contract section 10: a defect of the
// input that no edit elsewhere repairs). A new definition must not take
// such an id: the paragraph nobody targeted would then show the new
// list, note or link. The allocators pass over these ids; a document
// without them gets the ids it always got.

// idKind names one kind of numbered definition.
type idKind int

// The kinds of numbered definitions.
const (
	numKind idKind = iota
	abstractNumKind
	commentKindID
	footnoteKind
	endnoteKind
	idKinds
)

// idSets are ids by kind.
type idSets [idKinds]map[uint64]bool

// add records decimal id v of kind k; any other text is no id a new
// definition could take.
func (s *idSets) add(k idKind, v string) {
	n, err := strconv.ParseUint(v, 10, 64)
	if err != nil {
		return
	}
	if s[k] == nil {
		s[k] = map[uint64]bool{}
	}
	s[k][n] = true
}

// addUse records the id element n uses, when it is one that names a
// numbered definition.
func (s *idSets) addUse(n *tree.Node) {
	k, attr := idKinds, "id"
	switch n.Local() {
	case "numId":
		k, attr = numKind, "val"
	case "abstractNumId":
		k, attr = abstractNumKind, "val"
	case "commentRangeStart", "commentRangeEnd", "commentReference":
		k = commentKindID
	case "footnoteReference":
		k = footnoteKind
	case "endnoteReference":
		k = endnoteKind
	}
	if k != idKinds && model.IsW(n, n.Local()) {
		s.add(k, model.AttrOr(n, attr))
	}
}

// danglingIDs returns the ids of kind k that the stories, the styles or
// the numbering part use and no definition has. They are read once per
// workspace, when an id is first asked for: later uses are the plan's,
// of definitions it wrote. A part that cannot be read is passed over.
func (w *Workspace) danglingIDs(k idKind) (map[uint64]bool, error) {
	if w.dangling != nil {
		return w.dangling[k], nil
	}
	parts, err := w.StoryParts()
	if err != nil {
		return nil, err
	}
	var defined, used idSets
	for _, d := range []struct {
		kind             idKind
		rel, local, attr string
		uses             bool
	}{
		{numKind, ctypes.RelNumbering, "num", "numId", true},
		{abstractNumKind, ctypes.RelNumbering, "abstractNum", "abstractNumId", false},
		{commentKindID, ctypes.RelComments, "comment", "id", false},
		{footnoteKind, ctypes.RelFootnotes, "footnote", "id", false},
		{endnoteKind, ctypes.RelEndnotes, "endnote", "id", false},
	} {
		related, err := w.relatedParts(d.rel)
		if err != nil {
			return nil, err
		}
		if len(related) == 0 {
			continue
		}
		recs, err := w.commentRecords(related[0], d.local)
		if err != nil {
			continue
		}
		for _, e := range recs {
			defined.add(d.kind, model.AttrOr(e, d.attr))
		}
		if d.uses {
			parts = append(parts, related[0])
		}
	}
	styles, err := w.relatedParts(ctypes.RelStyles)
	if err != nil {
		return nil, err
	}
	for _, part := range append(parts, styles...) {
		doc, err := w.Tree(part)
		if err != nil {
			continue
		}
		doc.Node().Walk(func(n *tree.Node) bool {
			if n.Kind() == tree.ElementNode {
				used.addUse(n)
			}
			return true
		})
	}
	for i := range used {
		for id := range defined[i] {
			delete(used[i], id)
		}
	}
	w.dangling = &used
	return used[k], nil
}

// maxID is the largest id a new definition gets: Word reads these ids as
// 32-bit signed numbers.
const maxID = math.MaxInt32

// IDs hands out fresh ids of one kind of numbered definition: one more
// than the largest defined, then counting up, passing over the ids the
// document uses without a definition (danglingIDs) and those handed out.
// Defined ids above maxID do not count, and after maxID come the
// smallest unused ones.
type IDs struct {
	low, floor, next         uint64
	defined, dangling, given map[uint64]bool
}

// newIDs returns the ids of kind k above those attribute local has on
// the children of part's root that keep reports true, and at least low.
func (w *Workspace) newIDs(k idKind, part string, keep func(*tree.Node) bool, local string, low uint64) (*IDs, error) {
	doc, err := w.Tree(part)
	if err != nil {
		return nil, err
	}
	next, defined := low, map[uint64]bool{}
	if r := doc.Root(); r != nil {
		for c := range r.ElementsSeq() {
			if !keep(c) {
				continue
			}
			if v, err := strconv.ParseUint(model.AttrOr(c, local), 10, 64); err == nil && v <= maxID {
				defined[v] = true
				next = max(next, v+1)
			}
		}
	}
	dangling, err := w.danglingIDs(k)
	if err != nil {
		return nil, err
	}
	return &IDs{low: low, floor: next, next: next, defined: defined, dangling: dangling, given: map[uint64]bool{}}, nil
}

// Next returns a fresh id.
func (s *IDs) Next() uint64 {
	for {
		if s.next > maxID {
			s.next = s.low
		}
		if !s.defined[s.next] && !s.dangling[s.next] && !s.given[s.next] {
			break
		}
		s.next++
	}
	id := s.next
	s.given[id] = true
	s.next++
	return id
}

// Claim takes id, one the plan names, and reports whether it was free:
// no lower than the first fresh id, not used without a definition and not
// handed out before.
func (s *IDs) Claim(id uint64) bool {
	if id < s.floor || s.dangling[id] || s.given[id] {
		return false
	}
	s.given[id] = true
	return true
}

// NumIDs returns the fresh w:numIds of the numbering part, from 1.
func (w *Workspace) NumIDs(numbering string) (*IDs, error) {
	return w.newIDs(numKind, numbering, func(e *tree.Node) bool { return model.IsW(e, "num") }, "numId", 1)
}

// AbstractNumIDs returns the fresh w:abstractNumIds of the numbering
// part, from 1.
func (w *Workspace) AbstractNumIDs(numbering string) (*IDs, error) {
	return w.newIDs(abstractNumKind, numbering, func(e *tree.Node) bool { return model.IsW(e, "abstractNum") }, "abstractNumId", 1)
}

// NoteIDs returns the fresh ids of the notes part of relationship type
// rel (ctypes.RelFootnotes or ctypes.RelEndnotes), from 1.
func (w *Workspace) NoteIDs(rel, part string) (*IDs, error) {
	k, local := footnoteKind, "footnote"
	if ctypes.Is(rel, ctypes.RelEndnotes) {
		k, local = endnoteKind, "endnote"
	}
	return w.newIDs(k, part, func(e *tree.Node) bool { return model.IsW(e, local) }, "id", 1)
}
