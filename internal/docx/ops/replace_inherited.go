package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// directParagraphAttrs names, for each paragraph CSS property read
// shows, the w:pPr child and the attributes of it that set the property
// directly (an indent in any of its forms: strict names and character
// units included).
var directParagraphAttrs = map[string]struct {
	el    string
	attrs []string
}{
	"margin-top":    {"spacing", []string{"before"}},
	"margin-bottom": {"spacing", []string{"after"}},
	"line-height":   {"spacing", []string{"line"}},
	"margin-left":   {"ind", []string{"left", "start", "leftChars", "startChars"}},
	"margin-right":  {"ind", []string{"right", "end", "rightChars", "endChars"}},
	"text-indent":   {"ind", []string{"firstLine", "hanging", "firstLineChars", "hangingChars"}},
	"text-align":    {"jc", []string{"val"}},
}

// withoutInherited drops from css, a paragraph's inline style the html
// gives, each paragraph property that paragraph p does not set directly
// and whose value is the one it inherits (inherited: the document
// defaults and its style's chain, as read resolves them), so that
// sending back what read shows writes nothing for it, as for a run's
// inherited formatting (reuseContent). Values are the same when they
// write the same w:pPr XML. A property p sets directly stays: its
// value is compared with the direct one when it is written (mergeAttrs).
// css has been checked (html.ParagraphProperties).
func withoutInherited(css string, p *tree.Node, inherited map[string]string) string {
	decls, err := html.Declarations(css)
	if err != nil {
		return css
	}
	ppr := model.ChildW(p, "pPr")
	var b strings.Builder
	for _, d := range decls {
		if in, ok := inherited[d.Name]; ok && !setsDirectly(ppr, d.Name) && sameParagraphCSS(d.Name, d.Value, in) {
			continue
		}
		b.WriteString(d.Name + ":" + d.Value + ";")
	}
	return b.String()
}

// setsDirectly reports whether paragraph properties ppr (nil for none)
// set paragraph CSS property name directly.
func setsDirectly(ppr *tree.Node, name string) bool {
	da, ok := directParagraphAttrs[name]
	if !ok || ppr == nil {
		return false
	}
	el := model.ChildW(ppr, da.el)
	if el == nil {
		return false
	}
	for _, a := range da.attrs {
		if _, ok := model.Attr(el, a); ok {
			return true
		}
	}
	return false
}

// sameParagraphCSS reports whether values a and b of paragraph CSS
// property name write the same paragraph properties.
func sameParagraphCSS(name, a, b string) bool {
	if _, ok := directParagraphAttrs[name]; !ok {
		return false
	}
	x, err := html.ParagraphProperties(name + ":" + a)
	if err != nil {
		return false
	}
	y, err := html.ParagraphProperties(name + ":" + b)
	return err == nil && x == y
}

// withoutShownIndent drops from css, a paragraph's inline style the html
// gives (checked by html.ParagraphProperties), each indent (margin-left,
// margin-right, text-indent) whose value is the one read shows for the
// paragraph with its own properties under its new style (shown,
// view.Styles.ResolvedParagraph): that indent is unchanged whatever
// form the paragraph states it in (w:start, a zero character unit,
// one inherited), so read's markup sent back writes nothing for it.
func withoutShownIndent(css string, shown map[string]string) string {
	decls, err := html.Declarations(css)
	if err != nil {
		return css
	}
	var b strings.Builder
	for _, d := range decls {
		if da, ok := directParagraphAttrs[d.Name]; ok && da.el == "ind" {
			if v, ok := shown[d.Name]; ok && sameParagraphCSS(d.Name, d.Value, v) {
				continue
			}
		}
		b.WriteString(d.Name + ":" + d.Value + ";")
	}
	return b.String()
}

// withoutShownChars drops from sent, a paragraph's data-indent-chars
// (html.ParaAttrs.IndentChars), each indent whose value is the one read
// shows for the paragraph with its own properties under its new style
// (shown, view.Styles.ResolvedIndentChars): that indent is unchanged
// whatever form or layer states it, so read's markup sent back writes
// nothing for it.
func withoutShownChars(sent html.IndentChars, shown string) html.IndentChars {
	if shown == "" {
		return sent
	}
	was, err := html.ParseIndentChars(shown)
	if err != nil {
		return sent
	}
	for _, k := range []struct{ sent, was *html.Opt[int64] }{
		{&sent.Left, &was.Left}, {&sent.Right, &was.Right}, {&sent.FirstLine, &was.FirstLine},
	} {
		if *k.sent == *k.was {
			*k.sent = html.Opt[int64]{}
		}
	}
	return sent
}
