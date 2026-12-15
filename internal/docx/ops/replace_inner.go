package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// unitNode is the node that holds existing unit u: its text leaf, its
// run, or a placeholder's or equation's own element (nil for new
// content).
func unitNode(u unit) *tree.Node {
	switch {
	case u.leaf != nil:
		return u.leaf
	case u.ctx.run != nil:
		return u.ctx.run
	}
	return u.ctx.at
}

// keepsIdentity reports whether n is an inline wrapper that a change
// inside it keeps, writing the change inside it: a hyperlink, a smart
// tag or custom XML around runs. A simple field is not one: a change
// inside its result is a change of the field.
func keepsIdentity(n *tree.Node) bool {
	return model.IsW(n, "hyperlink") || model.IsW(n, "smartTag") || model.IsW(n, "customXml")
}

// within reports whether n lies inside c (or is c).
func within(n, c *tree.Node) bool {
	for ; n != nil; n = n.Parent() {
		if n == c {
			return true
		}
	}
	return false
}

// inner is where a tracked paragraph.replace writes a change that lies
// wholly inside an inline wrapper of the paragraph (innerContainer).
type inner struct {
	// c is the innermost wrapper that holds the change.
	c *tree.Node
	// link is the href of the hyperlink c is or lies in (unset for
	// none): the new content goes in without it.
	link html.Opt[string]
}

// innerContainer finds the innermost inline wrapper of paragraph p that
// keeps its identity (keepsIdentity, every wrapper between it and p
// too) and holds the whole change: the existing units between the kept
// start kpre and end ksuf of old, or the two units around the place of
// a pure insertion. The new units of the change must be text, tabs and
// breaks outside any field, linked where the wrapper is (inside a
// hyperlink) so they can go into it as they are; the old ones of the
// change outside a field. False when there is no such wrapper: the
// change is written beside the paragraph's children.
func innerContainer(p *tree.Node, old, news []unit, kpre, ksuf int) (inner, bool) {
	nO, nN := len(old), len(news)
	a, b := kpre, nO-ksuf
	refs := old[a:b]
	if a == b {
		if a == 0 || b == nO {
			return inner{}, false
		}
		refs = old[a-1 : b+1]
	}
	first := unitNode(refs[0])
	if first == nil {
		return inner{}, false
	}
	// The wrappers from p down to the first unit, outermost first, as
	// far as they keep their identity.
	var chain []*tree.Node
	for n := first.Parent(); n != nil && n != p; n = n.Parent() {
		chain = append(chain, n)
	}
	var c *tree.Node
	for i := len(chain) - 1; i >= 0; i-- {
		w := chain[i]
		if !keepsIdentity(w) {
			break
		}
		all := true
		for _, u := range refs {
			if n := unitNode(u); n == nil || !within(n, w) {
				all = false
				break
			}
		}
		if !all {
			break
		}
		c = w
	}
	if c == nil {
		return inner{}, false
	}
	var link html.Opt[string]
	for n := c; n != p; n = n.Parent() {
		if model.IsW(n, "hyperlink") {
			link = refs[0].ctx.link
			break
		}
	}
	for _, u := range old[a:b] {
		if u.ctx.field.OK || link.OK && u.ctx.link != link {
			return inner{}, false
		}
	}
	for _, u := range news[a : nN-ksuf] {
		switch u.kind {
		case html.AtomChar, html.AtomTab, html.AtomBr:
		default:
			return inner{}, false
		}
		if u.ctx.field.OK || link.OK && u.ctx.link != link {
			return inner{}, false
		}
	}
	return inner{c: c, link: link}, true
}

// keptEndsInner keeps, for a change that lies inside wrapper c of
// paragraph p (innerContainer), every child of p and of each wrapper on
// the way down to c but the one leading to c, and of c the children
// wholly in the common start (the first pre units of old) or end (the
// last suf); it returns how many units each kept end covers and the
// first kept child of c after the change (nil for c's end).
func keptEndsInner(p, c *tree.Node, old []unit, pre, suf int, keep map[*tree.Node]bool) (keepPre, keepSuf int, before *tree.Node) {
	for w := c; w != p; w = w.Parent() {
		for _, s := range w.Parent().Elements() {
			if s != w {
				keep[s] = true
			}
		}
	}
	cs, ce := -1, -1
	var tops []*tree.Node
	for i, u := range old {
		n := unitNode(u)
		if n == nil || !within(n, c) {
			continue
		}
		if cs < 0 {
			cs = i
		}
		ce = i + 1
		tops = append(tops, topChild(c, n))
	}
	nO := len(old)
	inPre, inSuf := keptEnds(c, tops, pre-cs, suf-(nO-ce), keep)
	if inSuf > 0 {
		before = tops[len(tops)-inSuf]
	}
	return cs + inPre, nO - ce + inSuf, before
}
