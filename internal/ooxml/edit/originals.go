package edit

import (
	"errors"
	"fmt"
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Originals (docs/design.md R2(b): a write of the value the input held
// restores the input's own bytes for that unit, not a canonical form of
// it). The tree keeps every input element's bytes as parsed for as long
// as it lives, so the original of an element, and of each attribute of
// its start tag, is read from there however often the plan wrote it
// since; the record the core adds is the element each ReplaceWith took
// the place of, so the original of a replacement is the input element it
// replaced. A format layer compares the value it is about to write with
// the original (OriginalAttr, Original) and, when they read the same,
// puts the original back (RestoreAttr, Restore) instead of writing its
// own form of the value.

// ErrNotInput is returned when an original is asked of an element that
// did not come from the part as the plan opened it (one the plan built,
// parsed from a fragment or copied) and replaced none that did.
var ErrNotInput = errors.New("edit: element is not from the input")

// noteReplaced records that element n took the place of element old.
func (w *Workspace) noteReplaced(n, old *tree.Node) {
	if w.replaced == nil {
		w.replaced = map[*tree.Node]*tree.Node{}
	}
	w.replaced[n] = old
}

// inputOf returns the element of the input that n is, or that n
// replaced (through any chain of replacements), and nil when there is
// none: an element is of the input when it was parsed with doc.
func (w *Workspace) inputOf(doc *tree.Document, n *tree.Node) *tree.Node {
	for m := n; m != nil; m = w.replaced[m] {
		if _, _, ok := m.SpanIn(doc); ok {
			return m
		}
	}
	return nil
}

// Original returns the bytes element n had in the input, start tag to
// end tag, and true: n's own when n is an element of the handle's part
// as the plan opened it (whatever the plan changed in it since), else
// those of the input element n took the place of through ReplaceWith.
// It returns false for an element the plan made that replaced nothing
// of the input.
func (h *Handle) Original(n *tree.Node) (string, bool) {
	doc, err := h.w.Tree(h.part)
	if err != nil {
		return "", false
	}
	m := h.w.inputOf(doc, n)
	if m == nil {
		return "", false
	}
	s, e, _ := m.SpanIn(doc)
	return doc.OriginalString()[s:e], true
}

// OriginalAttr returns the decoded value attribute qname of element n
// had in the input, and false when n is not an element of the input or
// its input start tag had no such attribute.
func (h *Handle) OriginalAttr(n *tree.Node, qname string) (string, bool) {
	doc, err := h.w.Tree(h.part)
	if err != nil {
		return "", false
	}
	if _, _, ok := n.SpanIn(doc); !ok {
		return "", false
	}
	return n.OriginalAttr(qname)
}

// RestoreAttr puts attribute qname of element n back as the input wrote
// it (tree.Node.RestoreAttr), removing it when the input had none: the
// write a format makes when the value asked for reads as the input's.
// n must be one of the handle's branch elements or inside its own
// content, and an element of the input (ErrNotInput otherwise).
func (h *Handle) RestoreAttr(n *tree.Node, qname string) error {
	if !slices.Contains(h.br, n) {
		if err := h.owns(n); err != nil {
			return err
		}
	}
	doc, err := h.w.Tree(h.part)
	if err != nil {
		return err
	}
	if _, _, ok := n.SpanIn(doc); !ok {
		return fmt.Errorf("%w: %s", ErrNotInput, n.Name())
	}
	n.RestoreAttr(qname)
	return nil
}

// Restore puts the input's bytes back for element n of the handle's own
// content (Original): when n is unchanged input it returns n; otherwise
// it replaces n (ReplaceWith) with a copy parsed from those bytes, which
// is written byte for byte as the input's, records the copy as made from
// the input element, and returns it. It fails with ErrNotInput when n
// has no original.
func (h *Handle) Restore(n *tree.Node) (*tree.Node, error) {
	doc, err := h.w.Tree(h.part)
	if err != nil {
		return nil, err
	}
	m := h.w.inputOf(doc, n)
	if m == nil {
		return nil, fmt.Errorf("%w: %s", ErrNotInput, n.Name())
	}
	if m == n && !n.Modified() {
		return n, nil
	}
	if n.Parent() == nil {
		return nil, errors.New("edit: Restore takes an attached element")
	}
	s, e, _ := m.SpanIn(doc)
	nodes, err := tree.ParseFragment([]byte(doc.OriginalString()[s:e]), inScope(n.Parent()))
	if err != nil {
		return nil, fmt.Errorf("edit: restoring %s: %w", n.Name(), err)
	}
	if len(nodes) != 1 {
		return nil, errors.New("edit: restored bytes did not parse as one element")
	}
	c := nodes[0]
	if err := h.ReplaceWith(n, c); err != nil {
		return nil, err
	}
	h.w.noteCopy(c, m, true)
	return c, nil
}
