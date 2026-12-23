package ops

import (
	"slices"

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
// tag, custom XML or a direction wrapper around runs. A simple field is
// not one: a change inside its result is a change of the field.
func keepsIdentity(n *tree.Node) bool {
	return model.IsW(n, "hyperlink") || model.IsW(n, "smartTag") || model.IsW(n, "customXml") || setsDirection(n)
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

// inner is where paragraph.replace (either mode) writes a change that lies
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
// a pure insertion; an insertion they do not share a wrapper around goes
// into the direction wrapper of the text before it, else after it
// (directionBeside). The new units of the change must be text, tabs and
// breaks outside any field, linked where the wrapper is (inside a
// hyperlink) so they can go into it as they are; the old ones of the
// change outside a field. False when there is no such wrapper: the
// change is written beside the paragraph's children.
func innerContainer(p *tree.Node, old, news []unit, kpre, ksuf int) (inner, bool) {
	nO, nN := len(old), len(news)
	a, b := kpre, nO-ksuf
	if nO == 0 {
		return inner{}, false
	}
	refs := old[a:b]
	near := old[min(a, nO-1)]
	var beside *tree.Node
	if a == b {
		refs = old[max(a-1, 0):min(b+1, nO)]
		near = refs[0]
		linked := !slices.ContainsFunc(news[a:nN-ksuf], func(u unit) bool { return u.ctx.link != near.ctx.link })
		beside = directionBeside(p, unitNode(near), linked)
		if a == 0 || b == nO {
			// The paragraph's own end is no place inside a wrapper but
			// one that gives the text there its direction.
			refs = nil
		}
	}
	c := beside
	if len(refs) > 0 {
		if w := sharedWrapper(p, refs); w != nil && (beside == nil || !within(beside, w)) {
			c = w
		}
	}
	if c == nil {
		return inner{}, false
	}
	var link html.Opt[string]
	for n := c; n != p; n = n.Parent() {
		if model.IsW(n, "hyperlink") {
			link = near.ctx.link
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

// sharedWrapper is the innermost wrapper of paragraph p that holds all
// of refs and keeps its identity (keepsIdentity), as every wrapper
// between it and p does; nil for none.
func sharedWrapper(p *tree.Node, refs []unit) *tree.Node {
	first := unitNode(refs[0])
	if first == nil {
		return nil
	}
	// The wrappers from p down to the first unit, outermost first, as
	// far as they keep their identity.
	var chain []*tree.Node
	for n := first.Parent(); n != nil && n != p; n = n.Parent() {
		chain = append(chain, n)
	}
	var c *tree.Node
	for _, w := range slices.Backward(chain) {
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
	return c
}

// keptEndsDeep is keptEnds over the children of c (the paragraph, or a
// wrapper in it) that hold the existing units old[s0:s1], given the
// paragraph's common start pre and end suf: it keeps the children
// wholly in either, and where the change begins (or ends) inside a
// wrapper that keeps its identity (keepsIdentity) and holds none of the
// common end (start), it keeps that wrapper's unchanged children the
// same way, so a change across a link's end keeps the link and its
// unchanged runs. It returns how many units of old[s0:s1] each kept end
// covers.
func keptEndsDeep(c *tree.Node, old []unit, s0, s1, pre, suf int, keep map[*tree.Node]bool) (keepPre, keepSuf int) {
	n := s1 - s0
	tops := make([]*tree.Node, n)
	for i := range tops {
		tops[i] = topChild(c, unitNode(old[s0+i]))
	}
	lp := min(max(pre-s0, 0), n)
	ls := min(max(suf-(len(old)-s1), 0), n)
	keepPre, keepSuf = keptEnds(c, tops, lp, ls, keep)
	// span is the local range of the units of child w of c.
	span := func(i int) (a, b int) {
		a, b = i, i
		for a > 0 && tops[a-1] == tops[i] {
			a--
		}
		for b < n && tops[b] == tops[i] {
			b++
		}
		return a, b
	}
	if keepPre < lp && keepPre < n-keepSuf {
		if w := tops[keepPre]; w != nil && keepsIdentity(w) {
			if a, b := span(keepPre); a == keepPre && b <= n-ls {
				in, _ := keptEndsDeep(w, old, s0+a, s0+b, pre, 0, keep)
				keepPre += in
			}
		}
	}
	if keepSuf < ls && n-keepSuf-1 >= keepPre {
		if w := tops[n-keepSuf-1]; w != nil && keepsIdentity(w) {
			if a, b := span(n - keepSuf - 1); b == n-keepSuf && a >= lp {
				_, in := keptEndsDeep(w, old, s0+a, s0+b, 0, suf, keep)
				keepSuf += in
			}
		}
	}
	return keepPre, keepSuf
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
