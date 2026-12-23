package edit

import (
	"cmp"
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/plan"
)

// Created-node recording. Every element the core makes new (Ensure, the
// placed inserts, Insert of a parsed or copied unit, and the structural
// verbs SplitAt, SplitText and Wrap) is recorded with its part, so that
// operations can tell what this plan created from what the document
// already held.
//
// The record serves three purposes: write-set verification (a new
// element needs no declaration of its own), id assignment (a created
// paragraph gets a fresh w14:paraId, a created revision a fresh w:id),
// and removing what this plan itself made once nothing uses it (a
// net-nothing plan writes nothing). It must never decide which revisions
// to accept or reject: isolating a span splits runs and wrappers, so a
// created element can carry an existing revision that belongs to another
// author, and a Reviser that settled "what this plan created" would
// accept that foreign revision too. Revisions are told apart by their own
// ids and authors, not by this record.

// record notes nodes as created in part, elements only.
func (w *Workspace) record(part string, nodes ...*tree.Node) {
	k := plan.PartKey(part)
	for _, n := range nodes {
		if n == nil || n.Kind() != tree.ElementNode {
			continue
		}
		in, ok := w.created[n]
		if !ok {
			if w.seq == nil {
				w.seq = map[*tree.Node]int{}
			}
			w.seq[n] = len(w.created)
		}
		if !ok || in != k {
			w.order[k] = append(w.order[k], n)
			w.moved = w.moved || ok
		}
		w.created[n] = k
	}
}

// Created reports whether element n was created by this workspace: n or
// one of its ancestors was inserted new by the core. An element that
// existed when the plan started reports false even after it was moved,
// renamed or had children added. See the type's notes for what the
// answer may be used for: write-set verification, id assignment and
// removing what this plan made once nothing uses it, never choosing which
// revisions to accept.
func (w *Workspace) Created(n *tree.Node) bool {
	for p := n; p != nil; p = p.Parent() {
		if _, ok := w.created[p]; ok {
			return true
		}
	}
	return false
}

// Made reports whether element n is one the plan made: it was inserted
// new by the core, or lies inside an element that was, and it was not
// moved there from the document. Unlike Created, an element of the
// input that a verb moved into a new element (Move or a handle move
// into a new group, Wrap, the new half of SplitAt) reports false, and
// an element the plan made reports true wherever it is moved. Result
// builders use it to tell a unit the plan created from one the input
// held at the same address.
func (w *Workspace) Made(n *tree.Node) bool {
	for p := n; p != nil; p = p.Parent() {
		if _, ok := w.created[p]; ok {
			return true
		}
		if made, ok := w.placed[p]; ok {
			return made
		}
	}
	return false
}

// notePlaced records, before a verb moves each element of nodes to a
// new parent, whether the plan had made it (Made), so that the move
// does not change the answer.
func (w *Workspace) notePlaced(nodes ...*tree.Node) {
	for _, n := range nodes {
		if n == nil || n.Kind() != tree.ElementNode {
			continue
		}
		if w.placed == nil {
			w.placed = map[*tree.Node]bool{}
		}
		w.placed[n] = w.Made(n)
	}
}

// CreatedIn returns the elements the core created in part that are still
// in its tree, outermost only (an element whose ancestor is also listed is
// left out), in creation order. Elements created and later removed are
// left out.
func (w *Workspace) CreatedIn(part string) ([]*tree.Node, error) {
	doc, err := w.Tree(part)
	if err != nil {
		return nil, err
	}
	order := w.order[plan.PartKey(part)]
	if w.moved {
		order = slices.Clone(order)
		slices.SortFunc(order, func(a, b *tree.Node) int { return cmp.Compare(w.seq[a], w.seq[b]) })
		order = slices.Compact(order)
	}
	var out []*tree.Node
	for _, n := range order {
		if w.createdNow(doc, part, n) {
			out = append(out, n)
		}
	}
	return out, nil
}

// createdNow reports whether CreatedIn lists n for part, whose tree is
// doc: it is recorded there, in the tree, and in no element also created.
func (w *Workspace) createdNow(doc *tree.Document, part string, n *tree.Node) bool {
	if w.created[n] != plan.PartKey(part) {
		return false
	}
	top := n
	for p := n.Parent(); p != nil; p = p.Parent() {
		if _, ok := w.created[p]; ok {
			return false
		}
		top = p
	}
	return top == doc.Node()
}

// CreatedNew is CreatedIn for a caller that asks after each operation
// and keeps what it was given: it returns the elements of CreatedIn that
// no earlier call with the same cursor returned, in no order; one that was
// recorded in another part in between is new again. Its cost is that of
// the elements recorded since and of those it could not return yet, which
// a later operation may put in the tree.
func (w *Workspace) CreatedNew(part string, c *Cursor) ([]*tree.Node, error) {
	doc, err := w.Tree(part)
	if err != nil {
		return nil, err
	}
	order := w.order[plan.PartKey(part)]
	c.open = append(c.open, order[c.read:]...)
	c.read = len(order)
	var out []*tree.Node
	open := c.open[:0]
	for _, n := range c.open {
		if w.createdNow(doc, part, n) {
			out = append(out, n)
		} else {
			open = append(open, n)
		}
	}
	c.open = open
	return out, nil
}

// Cursor is how far a caller of CreatedNew has read one part's created
// elements: how many of those recorded, and which of them were not in the
// part's tree or lay inside another. The zero value has read none.
type Cursor struct {
	read int
	open []*tree.Node
}

// Created reports whether element n was created by this plan (see
// Workspace.Created).
func (h *Handle) Created(n *tree.Node) bool { return h.w.Created(n) }

// Copy provenance. An element the core made as a copy of another (the
// new half of SplitAt and SplitText takes the split element's start tag;
// Copy reparses an element's bytes) records the element it was made
// from, and each descendant of a Copy its counterpart. The integrity gate
// reads it: a copy carries the faults its source had, while an element
// parsed or placed fresh never does, however much it resembles one.

// noteCopy records that element c was made from element src and, when
// deep and their subtrees have the same elements by name in document
// order, each descendant of c from its counterpart in src.
func (w *Workspace) noteCopy(c, src *tree.Node, deep bool) {
	if c == nil || src == nil || c.Kind() != tree.ElementNode || src.Kind() != tree.ElementNode {
		return
	}
	if w.source == nil {
		w.source = map[*tree.Node]*tree.Node{}
	}
	if !deep {
		w.source[c] = src
		return
	}
	a, b := elementsOf(c), elementsOf(src)
	if len(a) != len(b) {
		w.source[c] = src
		return
	}
	for i := range a {
		if a[i].Name() != b[i].Name() {
			w.source[c] = src
			return
		}
	}
	for i := range a {
		w.source[a[i]] = b[i]
	}
}

// elementsOf returns n and its descendant elements in document order.
func elementsOf(n *tree.Node) []*tree.Node {
	var out []*tree.Node
	n.Walk(func(e *tree.Node) bool {
		if e.Kind() != tree.ElementNode {
			return false
		}
		out = append(out, e)
		return true
	})
	return out
}

// RecordCopy records that element c, built by a format layer from the
// bytes of element src (a property snapshot, rebuilt properties), is a
// copy of it, and each descendant of c a copy of its counterpart when
// the two subtrees have the same elements. Use it only for a true copy:
// the gate lets a copy keep its source's faults.
func (w *Workspace) RecordCopy(c, src *tree.Node) { w.noteCopy(c, src, true) }

// RecordCopies records that the element children of parent, built from
// the bytes of the elements from in order (properties rebuilt without
// some of their children), are copies of them, each with its
// descendants. It records nothing when the counts differ.
func (w *Workspace) RecordCopies(parent *tree.Node, from []*tree.Node) {
	kids := parent.Elements()
	if len(kids) != len(from) {
		return
	}
	for i := range kids {
		w.noteCopy(kids[i], from[i], true)
	}
}

// SourceOf returns the element n was copied or split from, or nil when n
// was not made as a copy (it existed in the input, or was parsed or
// placed fresh). The source may itself be a copy; follow the chain to an
// element of the input.
func (w *Workspace) SourceOf(n *tree.Node) *tree.Node { return w.source[n] }
