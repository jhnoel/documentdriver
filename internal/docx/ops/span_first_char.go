package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// firstCharacterRange returns where the text replacing the isolated
// span s of para goes (rulings B8: it takes the place of the first
// selected character): the all-view end of the selected characters from
// the first on that share its hyperlink or direction wrapper, the
// innermost, and that wrapper (nil when the first character is in
// none). A selection starting before a link
// puts the new text before the link; one starting in a link puts it in
// the link, after the link's deleted characters. Characters already
// deleted are passed over in finding the first. With no live character
// in s, it is s's end and no link.
func firstCharacterRange(para *span.Para, s span.Span) (end int, in *tree.Node) {
	end = s.End
	first := true
	for _, g := range para.Segs {
		if g.Start == g.End || g.Start < s.Start || g.End > s.End {
			continue
		}
		w := stayIn(g.Leaf)
		if first {
			if g.Wrap == model.WrapDel {
				continue
			}
			first, in, end = false, w, g.End
			continue
		}
		if w != in {
			break
		}
		end = g.End
	}
	return end, in
}

// stayIn is the innermost hyperlink or direction wrapper (setsDirection)
// around n in its paragraph, which text that replaces n stays in, or nil.
func stayIn(n *tree.Node) *tree.Node {
	for ; n != nil && !model.IsW(n, "p"); n = n.Parent() {
		if model.IsW(n, "hyperlink") || setsDirection(n) {
			return n
		}
	}
	return nil
}

// crossesDirection reports whether the current text of para in all-view
// span s lies in more than one direction wrapper, or in one and outside
// it: one new text cannot keep the direction of all of it.
func crossesDirection(para *span.Para, s span.Span) bool {
	first := true
	var in *tree.Node
	for _, g := range para.Segs {
		if g.Start == g.End || g.Start < s.Start || g.End > s.End || g.Wrap == model.WrapDel {
			continue
		}
		d := directionOf(g.Leaf)
		if !first && d != in {
			return true
		}
		first, in = false, d
	}
	return false
}

// besideDirection is the direction wrapper that text a replacement of
// final-view characters [s, e) of para adds at a goes into: that of the
// replaced text just before a, else just after it; nil for none.
func besideDirection(para *span.Para, a, s, e int) *tree.Node {
	switch {
	case a > s:
		a--
	case a >= e:
		return nil
	}
	return directionOf(leafAt(para, a))
}

// leafAt is the leaf of para that holds final-view character i, nil for
// none.
func leafAt(para *span.Para, i int) *tree.Node {
	to := para.Offsets(model.Current)
	if i < 0 || i >= len(to) {
		return nil
	}
	for _, g := range para.Segs {
		if g.Start <= to[i] && to[i] < g.End {
			return g.Leaf
		}
	}
	return nil
}

// anchorDirection is the direction wrapper that text.insert's text at
// final-view character a of para, t's paragraph, goes into: the
// innermost around the text it is placed beside (t.anchorAfter: the
// character before a, else the one at a). A wrapper in a hyperlink, a
// content control, another author's insertion or anything else the text
// goes outside of at its edge does not count. Nil for none, or for a
// target that is not text.insert's.
func (env *Env) anchorDirection(t *textTarget, para *span.Para, a int) *tree.Node {
	if !t.beside {
		return nil
	}
	if t.anchorAfter {
		a--
	}
	var c *tree.Node
	for n := leafAt(para, a); n != nil && n != t.p; n = n.Parent() {
		own := model.IsW(n, "ins") && model.AttrOr(n, "author") == env.Author
		switch {
		case c == nil && setsDirection(n):
			c = n
		case model.IsW(n, "hyperlink") || !own && !keepsIdentity(n):
			c = nil
		}
	}
	return c
}
