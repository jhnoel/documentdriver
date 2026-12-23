package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// A text direction read does not show is kept by a rewrite: a run's
// (w:rtl) by the new run that takes its place (build's keptForNewText),
// a wrapper's (w:bdo, w:dir) by writing the new text inside it. New text
// that would take the place of text inside and outside such a wrapper is
// refused: neither place keeps both directions.

// setsDirection reports whether n is a wrapper that gives the text in it
// a direction: w:bdo (forced) or w:dir (embedded).
func setsDirection(n *tree.Node) bool {
	return model.IsW(n, "bdo") || model.IsW(n, "dir")
}

// directionOf is the innermost wrapper around n that gives it a
// direction (setsDirection), or nil. The walk ends at n's paragraph.
func directionOf(n *tree.Node) *tree.Node {
	for ; n != nil && !model.IsW(n, "p"); n = n.Parent() {
		if setsDirection(n) {
			return n
		}
	}
	return nil
}

// directionBeside is the direction wrapper of paragraph p that text
// inserted beside its content n goes into: the innermost around n, with
// only wrappers that keep their identity between it and p, and no
// hyperlink unless linked is set (the inserted text links where the
// text beside it does). Nil for none.
func directionBeside(p, n *tree.Node, linked bool) *tree.Node {
	var c *tree.Node
	for ; n != nil && n != p; n = n.Parent() {
		switch {
		case c == nil:
			if setsDirection(n) {
				c = n
			}
		case !keepsIdentity(n):
			return nil
		case model.IsW(n, "hyperlink") && !linked:
			c = nil
		}
	}
	return c
}

// losesDirection reports whether text written into wrapper c (nil: the
// paragraph itself) in place of the units olds loses the direction of
// one of them: a wrapper that gives it one does not hold c.
func losesDirection(olds []unit, c *tree.Node) bool {
	for _, u := range olds {
		if d := directionOf(unitNode(u)); d != nil && !within(c, d) {
			return true
		}
	}
	return false
}

// refuseDirection is the refusal, at field, of text that would take the
// place of text inside and outside a direction wrapper.
func refuseDirection(field, id string) error {
	return reject("operation_failed", field, "blocked in paragraph %s: the new text would replace text that has a text direction of its own (w:bdo or w:dir) in one piece with text around it, and lose that direction — change the text on each side by itself, with text.replace", id)
}

// sharedDirection is the direction wrapper that holds all the text old
// of paragraph p, where the content atoms written in its place goes
// (directionBeside), or nil: there is none, or atoms sends back existing
// content, which keeps its own place.
func sharedDirection(p *tree.Node, old []unit, atoms []html.Atom) *tree.Node {
	if len(old) == 0 || slices.ContainsFunc(atoms, isKept) {
		return nil
	}
	c := directionBeside(p, unitNode(old[0]), false)
	for _, u := range old {
		if c == nil || directionOf(unitNode(u)) != c {
			return nil
		}
	}
	return c
}

// currentUnits lists the text of paragraph p's current view, one unit
// per character with its run, for content oldUnits does not follow: it
// aligns new text with the runs it replaces and keeps none of them.
func currentUnits(p *tree.Node) []unit {
	para := span.Read(p)
	text := []rune(para.Text(model.Current))
	out := make([]unit, 0, len(text))
	k := 0
	for i, at := range para.Offsets(model.Current)[:len(text)] {
		for k < len(para.Segs) && para.Segs[k].End <= at {
			k++
		}
		u := unit{kind: html.AtomChar, r: text[i], ctx: &unitCtx{}}
		switch text[i] {
		case '\t':
			u.kind, u.r = html.AtomTab, 0
		case '\n':
			u.kind, u.r = html.AtomBr, 0
		case span.Object:
			u.kind, u.r = html.AtomOpaque, 0
		}
		if k < len(para.Segs) {
			u.leaf, u.ctx.run = para.Segs[k].Leaf, para.Segs[k].Run
		}
		out = append(out, u)
	}
	return out
}

// seedDirection seeds atoms, new content that replaces the current text
// old of a paragraph oldUnits does not follow, where the run at their
// place sets a direction (w:rtl), with seedOf that run; the rest stays
// unseeded.
func seedDirection(old []unit, atoms []html.Atom, seedOf func(*tree.Node) *html.RunSeed) []html.Atom {
	if !anyDirected(old) {
		return atoms
	}
	news := newUnits(atoms)
	nO, nN := len(old), len(news)
	pre, suf := textEnds(old, news, 0, 0)
	return seededAtoms(news, 0, nN, func(j int) *html.RunSeed {
		if i := alignedUnit(j, pre, suf, nO, nN); i >= 0 && runDirected(old[i].ctx.run) {
			return seedOf(old[i].ctx.run)
		}
		return nil
	})
}

// textEnds extends the common start pre and end suf of the existing units
// old and the new units news over the units whose text alone is the same,
// whatever their formatting: a run's direction goes with its text.
func textEnds(old, news []unit, pre, suf int) (textPre, textSuf int) {
	same := func(n, o unit) bool { return n.kind == o.kind && n.r == o.r }
	nO, nN := len(old), len(news)
	for pre < nO-suf && pre < nN-suf && same(news[pre], old[pre]) {
		pre++
	}
	for suf < nO-pre && suf < nN-pre && same(news[nN-1-suf], old[nO-1-suf]) {
		suf++
	}
	return pre, suf
}

// anyDirected reports whether the run of one of the existing units old
// sets its text's direction (runDirected).
func anyDirected(old []unit) bool {
	return slices.ContainsFunc(old, func(u unit) bool { return runDirected(u.ctx.run) })
}

// runDirected reports whether run r (nil: false) sets its text's
// direction itself (w:rtl, on or off).
func runDirected(r *tree.Node) bool {
	return r != nil && setsRTL(model.ChildW(r, "rPr"))
}

// setsRTL reports whether run properties rpr (nil: false) set a text
// direction (w:rtl, on or off).
func setsRTL(rpr *tree.Node) bool {
	return rpr != nil && model.ChildW(rpr, "rtl") != nil
}

// seededAtoms are the atoms of the units news[from:to], each character, tab and
// break seeded with seedAt its index; the characters of one atom with
// one seed stay one atom.
func seededAtoms(news []unit, from, to int, seedAt func(j int) *html.RunSeed) []html.Atom {
	var out []html.Atom
	for j := from; j < to; j++ {
		u := news[j]
		a := *u.ctx.atom
		if a.Kind == html.AtomChar || a.Kind == html.AtomTab || a.Kind == html.AtomBr {
			a.Seed = seedAt(j)
		}
		if a.Kind == html.AtomChar {
			end := j + 1
			for end < to && news[end].ctx == u.ctx && seedAt(end) == a.Seed {
				end++
			}
			stop := len(a.Text)
			if end < len(news) && news[end].ctx == u.ctx {
				stop = int(news[end].off)
			}
			a.Text = a.Text[u.off:stop]
			j = end - 1
		}
		out = append(out, a)
	}
	return out
}
