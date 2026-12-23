package text

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// Object is what the text operations need from an edit.Handle, which
// implements it (ReplaceParagraphs is the mutator the text operations
// added to it).
type Object interface {
	// Branches returns the number of mc:AlternateContent branch elements
	// of the object (1 outside mc:AlternateContent).
	Branches() int
	// Elem returns the element of branch i (0 is the projected branch)
	// for reading.
	Elem(i int) *tree.Node
	// TextBody returns branch i's text body for reading (the object's
	// p:txBody, or a table cell's a:txBody), nil when it has none.
	TextBody(i int) *tree.Node
	// OriginalTextBody returns branch i's text body as the input held
	// it, detached, for reading; nil when the input had none (the
	// object or its text body is the plan's).
	OriginalTextBody(i int) (*tree.Node, error)
	// Ensure makes sure the element at parent has a child named c, in
	// every branch, placed in schema order (edit.Handle.Ensure).
	Ensure(parent edit.Path, c edit.Name) error
	// ReplaceParagraphs replaces, in each branch i with frags[i] not nil,
	// the children of the text body (TextBody) from its first a:p to its
	// last a:p inclusive (whatever lies between them included) with the
	// nodes parsed from frags[i]: a sequence of a:p elements whose
	// prefixes are in scope at the p:txBody or declared on the elements
	// themselves. When the p:txBody has no a:p, the nodes go after
	// a:lstStyle, else after a:bodyPr. a:bodyPr and a:lstStyle are never
	// touched. A nil frags[i] leaves branch i as it is. Nothing changes
	// unless every listed branch can be changed: each must have a
	// p:txBody with an a:bodyPr and each fragment must parse as one or
	// more a:p elements.
	ReplaceParagraphs(frags [][]byte) error
}

// Rels is what text.set needs of the relationships of the object's part:
// reading hyperlink targets (Ctx; colours are not displayed, so Color
// returns ("", true)), finding or adding an external hyperlink
// relationship, and removing relationships nothing refers to any more.
type Rels interface {
	Ctx
	// Hyperlink returns the id of an external hyperlink relationship to
	// target: an existing one with the same target (PowerPoint shares one
	// among the runs of a link), else a new one with the next free id.
	Hyperlink(target string) (string, error)
	// Prune removes each of the relationships rids that nothing in the
	// part refers to any more.
	Prune(rids []string) error
}

// linkIDs returns the relationship ids of the click hyperlinks in body.
func linkIDs(body *tree.Node) []string {
	var out []string
	if body == nil {
		return nil
	}
	var walk func(n *tree.Node)
	walk = func(n *tree.Node) {
		for _, c := range n.Elements() {
			if derive.Is(c, derive.DML, "hlinkClick") {
				if id, ok := derive.AttrNS(c, derive.REL, "id"); ok && id != "" {
					out = append(out, id)
				}
				continue
			}
			walk(c)
		}
	}
	walk(body)
	return out
}

// txBody returns the p:txBody of an object element, or nil.
func txBody(e *tree.Node) *tree.Node { return derive.Child(e, derive.PML, "txBody") }

// Set is text.set: it makes the object's text body show html. The
// object's a:bodyPr and a:lstStyle are kept as they are; a shape without
// a text body gets one with an empty a:bodyPr. When the body read shows
// (the projected mc:AlternateContent branch) already shows html (colours
// compared as written, not as displayed), nothing is touched, in any
// branch. After writing it reads every branch back and fails with
// ErrInexpressible unless each shows html. Without the part's
// relationships, hyperlinks show as unresolved and none can be created:
// see SetWith.
func Set(o Object, html string) error { return SetWith(o, html, nil) }

// SetWith is Set with the relationships of the object's part (an
// edit.PartRels from Handle.Rels), through which hyperlinks are read,
// reused or added; relationships of links the body no longer holds are
// removed when nothing else in the part refers to them. Equations are
// addressed as equation:n (see SetAt).
func SetWith(o Object, html string, rels Rels) error { return SetAt(o, html, rels, "", nil) }

// SetAt is SetWith for the text of the address at (as RenderAt shows
// it), with the equations the html leaves out listed in del. Each
// equation of the projected branch must be sent back, as the placeholder
// read shows (data-ref at/equation:n), exactly once, or listed in del,
// which deletes it; anything else is a *RefError or a *MissingError, and
// writes nothing. A placeholder keeps its equation's bytes wherever the
// html places it.
//
// Another branch holding the same equations follows every edit. A picture
// of the text (PictureFallback, as PowerPoint writes it) is left as it is:
// text written there would show on top of the picture. One without the
// equations and no picture is written with the html's text alone. In both
// every equation must stay, in its order: a delete or a reorder, which
// would leave the branch showing what the choice no longer holds, fails
// with ErrUnsupported.
//
// A line feed in the html's text is written as a space (spaced).
//
// also are other names of the text (an alias, $d, of an object the plan
// made), which data-refs and del entries may use in place of at.
func SetAt(o Object, html string, rels Rels, at string, del []string, also ...string) error {
	want, err := ParseEdit(html)
	if err != nil {
		return err
	}
	body0 := o.TextBody(0)
	eqs0 := eqList(body0)
	gone, err := resolve(&want, append([]string{at}, also...), len(eqs0), del)
	if err != nil {
		return err
	}
	want = spaced(body0, want)
	// Read shows the projected branch: html it already shows touches no
	// branch, even one that shows something else (an equation's picture
	// fallback, a choice with text of its own).
	if body0 != nil {
		if _, changed, err := build(body0, want, carryAll, rels, gone); err == nil && !changed {
			return nil
		}
	}
	// What each branch is made to show.
	wants := make([]Body, o.Branches())
	pictures := pictureBranches(o)
	for i := range wants {
		wants[i] = want
		if i == 0 || sameEquations(eqs0, eqList(o.TextBody(i))) {
			continue
		}
		if len(gone) > 0 || !inOrder(want, len(eqs0)) {
			return fmt.Errorf("%w: the object's other mc:AlternateContent version does not hold the text's equations (PowerPoint keeps a picture of them there), so it cannot follow an equation's deletion or reordering", ErrUnsupported)
		}
		wants[i] = withoutEquations(want)
	}
	need := false
	for i := range o.Branches() {
		if o.TextBody(i) == nil && !pictures[i] {
			need = true
		}
	}
	if need {
		if err := o.Ensure(nil, edit.P("txBody")); err != nil {
			return err
		}
		if err := o.Ensure(edit.Path{edit.P("txBody")}, edit.A("bodyPr")); err != nil {
			return err
		}
	}
	var ctx Ctx
	if rels != nil {
		ctx = rels
	}
	frags := make([][]byte, o.Branches())
	dirty := false
	var before []string
	for i := range frags {
		if pictures[i] {
			continue
		}
		body := o.TextBody(i)
		before = append(before, linkIDs(body)...)
		g := gone
		if !sameEquations(eqs0, eqList(body)) {
			g = nil
		}
		frag, changed, err := build(body, wants[i], carryAll, rels, g)
		if err != nil {
			return inVersion(i, err)
		}
		if !changed {
			continue
		}
		// Sent back to what the input held: the input's own bytes.
		orig, err := originalParas(o, i, body, wants[i], rels, g)
		if err != nil {
			return inVersion(i, err)
		}
		if orig != nil {
			frag = orig
		}
		frags[i], dirty = frag, true
	}
	if !dirty {
		return nil
	}
	if err := o.ReplaceParagraphs(frags); err != nil {
		return err
	}
	for i := range o.Branches() {
		if pictures[i] {
			continue
		}
		body := o.TextBody(i)
		if body == nil {
			return inVersion(i, fmt.Errorf("%w: the text body is missing after writing", ErrInexpressible))
		}
		// Equations are numbered where they now stand.
		if got, k := key(ReadBodyWith(body, ctx)), key(renumbered(wants[i])); got != k {
			return inVersion(i, fmt.Errorf("%w: the text reads back as %s, want %s", ErrInexpressible, got, k))
		}
	}
	if rels != nil && len(before) > 0 {
		if err := rels.Prune(before); err != nil {
			return err
		}
	}
	return nil
}

// ReplaceText is text.replace on an object: Replace in every branch,
// which must hold the same number of matches, except a picture of the text
// (PictureFallback), which is left as it is. It returns the number of
// matches found (per branch). occurrence picks one match, counting from 1
// (0: the only one). Replacing a text with itself checks the
// matches and touches nothing.
func ReplaceText(o Object, find, with string, all bool, occurrence int) (int, error) {
	frags := make([][]byte, o.Branches())
	n := -1
	pictures := pictureBranches(o)
	for i := range frags {
		if pictures[i] {
			continue
		}
		body := o.TextBody(i)
		if body == nil {
			return 0, inVersion(i, ErrNoBody)
		}
		frag, k, err := Replace(body, find, with, all, occurrence)
		if err != nil {
			return 0, inVersion(i, err)
		}
		if n >= 0 && k != n {
			return 0, fmt.Errorf("%w: %d matches in the text, %d in the object's other mc:AlternateContent version", edit.ErrBranch, n, k)
		}
		n = k
		frags[i] = frag
	}
	if find == with {
		return n, nil
	}
	if err := o.ReplaceParagraphs(frags); err != nil {
		return 0, err
	}
	return n, nil
}

// ErrNoBody is returned by text.replace on an object with no text body.
var ErrNoBody = errors.New("the object has no text body")

// inVersion returns err for the projected mc:AlternateContent version
// of an object (i 0, the one read shows) as it is, and for another
// version i with that said, in the plan's terms (no branch number).
func inVersion(i int, err error) error {
	if i == 0 {
		return err
	}
	return fmt.Errorf("in the object's other mc:AlternateContent version: %w", err)
}
