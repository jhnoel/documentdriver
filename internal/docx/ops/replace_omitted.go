package ops

import (
	"maps"
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Rulings B10 (2026-12-15): replaced, a paragraph takes its block
// element's CSS as its own. A paragraph property read shows on it that
// the html leaves out is removed, so the paragraph inherits it; a
// property it sets directly to the value it inherits is not shown and
// stays, as do the properties read never shows (w:keepNext, ...).

// indentSide is the side of data-indent-chars each indent property is.
var indentSide = map[string]func(*html.IndentChars) *html.Opt[int64]{
	"margin-left":  func(c *html.IndentChars) *html.Opt[int64] { return &c.Left },
	"margin-right": func(c *html.IndentChars) *html.Opt[int64] { return &c.Right },
	"text-indent":  func(c *html.IndentChars) *html.Opt[int64] { return &c.FirstLine },
}

// declaredParagraphCSS is the set of paragraph properties the block
// element a states: its style's declarations, and an indent its
// data-indent-chars gives.
func declaredParagraphCSS(a html.ParaAttrs) map[string]bool {
	out := map[string]bool{}
	if a.CSS.OK {
		decls, err := html.Declarations(a.CSS.V)
		if err == nil {
			for _, d := range decls {
				out[d.Name] = true
			}
		}
	}
	if a.IndentChars.OK {
		for name, side := range indentSide {
			if side(&a.IndentChars.V).OK {
				out[name] = true
			}
		}
	}
	return out
}

// omittedProperties returns the paragraph CSS properties, in sorted
// order, that paragraph p sets directly, that read shows on it under
// style (has false: the paragraph names none), and that the block
// element a leaves out: their values (and, for an indent, its character
// units) differ from what the paragraph inherits.
func omittedProperties(a html.ParaAttrs, p *tree.Node, styles *view.Styles, style string, has bool) []string {
	ppr := model.ChildW(p, "pPr")
	if ppr == nil {
		return nil
	}
	declared := declaredParagraphCSS(a)
	shown, inherited := styles.ResolvedParagraph(style, has, ppr), styles.InheritedParagraph(style, has)
	charsShown, charsInherited := indentChars(styles.ResolvedIndentChars(style, has, ppr)), indentChars(styles.ResolvedIndentChars(style, has, nil))
	var out []string
	for _, name := range slices.Sorted(maps.Keys(directParagraphAttrs)) {
		if declared[name] || !setsDirectly(ppr, name) {
			continue
		}
		v, ok := shown[name]
		w, inh := inherited[name]
		differs := ok != inh || ok && !sameParagraphCSS(name, v, w)
		if side, ok := indentSide[name]; ok && *side(&charsShown) != *side(&charsInherited) {
			differs = true
		}
		if differs {
			out = append(out, name)
		}
	}
	return out
}

// indentChars parses a data-indent-chars value read shows ("" for
// none); a value that does not parse counts as none.
func indentChars(s string) html.IndentChars {
	c, err := html.ParseIndentChars(s)
	if s == "" || err != nil {
		return html.IndentChars{}
	}
	return c
}

// removeProperties removes from paragraph properties ppr, through h, the
// attributes that set each of names directly (directParagraphAttrs; a
// line height's w:lineRule goes with its w:line), and an element left
// with no attribute and no content.
func removeProperties(h *core.Handle, ppr *tree.Node, names []string) error {
	for _, name := range names {
		da := directParagraphAttrs[name]
		el := model.ChildW(ppr, da.el)
		if el == nil {
			continue
		}
		attrs := da.attrs
		if name == "line-height" {
			attrs = append(slices.Clone(attrs), "lineRule")
		}
		for _, local := range attrs {
			if _, ok := model.Attr(el, local); ok {
				if err := h.RemoveNodeAttr(el, qname(el, local)); err != nil {
					return err
				}
			}
		}
		if len(el.Attrs()) == 0 && el.FirstChild() == nil {
			if err := h.RemoveNode(el); err != nil {
				return err
			}
		}
	}
	return nil
}
