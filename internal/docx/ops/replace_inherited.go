package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// directParagraphAttrs names, for each paragraph CSS property read
// shows, the w:pPr child and the attributes of it that set the property
// directly.
var directParagraphAttrs = map[string]struct {
	el    string
	attrs []string
}{
	"margin-top":    {"spacing", []string{"before"}},
	"margin-bottom": {"spacing", []string{"after"}},
	"line-height":   {"spacing", []string{"line"}},
	"margin-left":   {"ind", []string{"left"}},
	"margin-right":  {"ind", []string{"right"}},
	"text-indent":   {"ind", []string{"firstLine", "hanging"}},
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
