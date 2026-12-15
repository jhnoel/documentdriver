// Package theme reads a Visio theme part (MS-VSDX 2.3.3.11: a DrawingML
// a:theme with Visio's vt: extensions, MS-VSDX 2.3.4.2) and evaluates
// the bare THEMEVAL() of the cells read shows (MS-VSDX 2.5.3.160) for
// the subset whose rule is derived in docs/vsdx-design.md ("Theme
// resolution"): fill, line and text colours, line weight, fill and line
// patterns from the DrawingML fill and line kinds, and the Latin face
// when the theme's major and minor faces agree. Anything else is an
// error naming why, never a default. The part is parsed into a tree the
// tokenizer built (its depth is capped), and every walk here is a loop
// over one element's children.
package theme

import (
	"errors"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Scheme ids of a theme part: the schemeEnum of each component's
// vt:schemeID (MS-VSDX 2.2.7.4.1, 2.3.4.2.6), keyed by component.
const (
	CompColor     = "color"     // clrScheme's extension
	CompFont      = "font"      // fontScheme's extension
	CompEffect    = "effect"    // vt:fmtSchemeEx
	CompConnector = "connector" // vt:fmtConnectorSchemeEx
	CompTheme     = "theme"     // vt:themeScheme (the primary scheme)
)

// colorSlots are the clrScheme children, by name (ISO/IEC 29500-1
// 20.1.6.2).
var colorSlots = [...]string{"dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"}

// Theme is one parsed theme part: the colour scheme with its vt:bkgnd
// and variation colour lists, the effect and connector schemes' fill
// and line lists and font styles, the variation style lists, the
// major and minor Latin faces, and the scheme ids. It holds nodes of
// the parsed part; it is read only.
type Theme struct {
	ids       map[string]int
	colors    map[string]*tree.Node // slot name to its colour element
	bkgnd     *tree.Node
	varColors []varColors
	varStyles [][]varStyle
	effect    scheme
	connector scheme
	major     string
	minor     string
	hasFaces  bool
}

// scheme is one effect or connector scheme: its fill and line style
// lists (a:fillStyleLst, a:lnStyleLst children in order) and its font
// styles (vt:fontProps in order).
type scheme struct {
	present bool
	fills   []*tree.Node
	lines   []*tree.Node
	fonts   []*tree.Node
}

// varColors is one vt:variationClrScheme: its monotone attribute and
// its varColor1 to varColor7 colour elements (nil when absent).
type varColors struct {
	monotone bool
	colors   [7]*tree.Node
}

// varStyle is one vt:varStyle: its fill, line and font indexes, each
// with whether it parsed.
type varStyle struct {
	fill, line, font       int
	hasFill, hasLine, hasF bool
}

// ErrNotTheme is returned for a part whose root is not a:theme.
var ErrNotTheme = errors.New("not a DrawingML theme part")

// Parse reads the theme part whose root element is root. A part whose
// root is not a:theme, or that has no a:themeElements, is an error; a
// component that is missing or malformed is left out, so evaluation
// that needs it fails with its reason.
func Parse(root *tree.Node) (*Theme, error) {
	if root == nil || !root.Is(vsd.NSDrawingML, "theme") {
		return nil, ErrNotTheme
	}
	te := root.Child(vsd.NSDrawingML, "themeElements")
	if te == nil {
		return nil, errors.New("theme part has no themeElements")
	}
	t := &Theme{ids: map[string]int{}, colors: map[string]*tree.Node{}}
	if cs := te.Child(vsd.NSDrawingML, "clrScheme"); cs != nil {
		t.readColors(cs)
	}
	if fs := te.Child(vsd.NSDrawingML, "fontScheme"); fs != nil {
		t.readFonts(fs)
	}
	if fm := te.Child(vsd.NSDrawingML, "fmtScheme"); fm != nil {
		t.effect.present = true
		t.effect.fills, t.effect.lines = styleLists(fm)
	}
	for c := range extChildren(te) {
		t.readExtension(c)
	}
	return t, nil
}

// readColors reads clrScheme cs: each slot's colour element, and its
// extensions (the scheme id, vt:bkgnd, vt:variationClrSchemeLst).
func (t *Theme) readColors(cs *tree.Node) {
	for _, name := range colorSlots {
		if slot := cs.Child(vsd.NSDrawingML, name); slot != nil {
			if c := slot.FirstElement(); c != nil {
				t.colors[name] = c
			}
		}
	}
	for c := range extChildren(cs) {
		switch {
		case c.Is(vsd.NSTheme, "schemeID"):
			t.setID(CompColor, c)
		case c.Is(vsd.NSTheme, "bkgnd"):
			t.bkgnd = c.FirstElement()
		case c.Is(vsd.NSTheme, "variationClrSchemeLst"):
			for v := range c.ElementsSeq() {
				if !v.Is(vsd.NSTheme, "variationClrScheme") {
					continue
				}
				var vc varColors
				if m, ok := v.Attr("monotone"); ok {
					vc.monotone = m == "1" || m == "true"
				}
				for i := range vc.colors {
					if el := v.Child(vsd.NSTheme, "varColor"+strconv.Itoa(i+1)); el != nil {
						vc.colors[i] = el.FirstElement()
					}
				}
				t.varColors = append(t.varColors, vc)
			}
		}
	}
}

// readFonts reads fontScheme fs: the major and minor Latin faces and
// the scheme id.
func (t *Theme) readFonts(fs *tree.Node) {
	major := latinFace(fs.Child(vsd.NSDrawingML, "majorFont"))
	minor := latinFace(fs.Child(vsd.NSDrawingML, "minorFont"))
	if major != nil && minor != nil {
		t.major, t.minor, t.hasFaces = *major, *minor, true
	}
	for c := range extChildren(fs) {
		if c.Is(vsd.NSTheme, "schemeID") {
			t.setID(CompFont, c)
		}
	}
}

// latinFace returns the typeface of font's a:latin child, or nil when
// font or the child or the attribute is missing.
func latinFace(font *tree.Node) *string {
	if font == nil {
		return nil
	}
	l := font.Child(vsd.NSDrawingML, "latin")
	if l == nil {
		return nil
	}
	v, ok := l.Attr("typeface")
	if !ok {
		return nil
	}
	return &v
}

// readExtension reads one child of a themeElements extension: the
// connector scheme, the scheme ids of the effect, connector and
// primary schemes, the font styles and the variation style lists.
func (t *Theme) readExtension(c *tree.Node) {
	switch {
	case c.Is(vsd.NSTheme, "fmtConnectorScheme"):
		t.connector.present = true
		t.connector.fills, t.connector.lines = styleLists(c)
	case c.Is(vsd.NSTheme, "fmtSchemeEx"):
		t.setID(CompEffect, c.Child(vsd.NSTheme, "schemeID"))
	case c.Is(vsd.NSTheme, "fmtConnectorSchemeEx"):
		t.setID(CompConnector, c.Child(vsd.NSTheme, "schemeID"))
	case c.Is(vsd.NSTheme, "themeScheme"):
		t.setID(CompTheme, c.Child(vsd.NSTheme, "schemeID"))
	case c.Is(vsd.NSTheme, "fontStylesGroup"):
		if g := c.Child(vsd.NSTheme, "fontStyles"); g != nil {
			t.effect.fonts = elements(g, vsd.NSTheme, "fontProps")
		}
		if g := c.Child(vsd.NSTheme, "connectorFontStyles"); g != nil {
			t.connector.fonts = elements(g, vsd.NSTheme, "fontProps")
		}
	case c.Is(vsd.NSTheme, "variationStyleSchemeLst"):
		for v := range c.ElementsSeq() {
			if !v.Is(vsd.NSTheme, "variationStyleScheme") {
				continue
			}
			var list []varStyle
			for s := range v.ElementsSeq() {
				if !s.Is(vsd.NSTheme, "varStyle") {
					continue
				}
				var vs varStyle
				vs.fill, vs.hasFill = intAttr(s, "fillIdx")
				vs.line, vs.hasLine = intAttr(s, "lineIdx")
				vs.font, vs.hasF = intAttr(s, "fontIdx")
				list = append(list, vs)
			}
			t.varStyles = append(t.varStyles, list)
		}
	}
}

// styleLists returns the children of s's a:fillStyleLst and
// a:lnStyleLst, in order.
func styleLists(s *tree.Node) (fills, lines []*tree.Node) {
	if l := s.Child(vsd.NSDrawingML, "fillStyleLst"); l != nil {
		for c := range l.ElementsSeq() {
			fills = append(fills, c)
		}
	}
	if l := s.Child(vsd.NSDrawingML, "lnStyleLst"); l != nil {
		lines = elements(l, vsd.NSDrawingML, "ln")
	}
	return fills, lines
}

// elements returns the children of n that are elements uri:local, in
// order.
func elements(n *tree.Node, uri, local string) []*tree.Node {
	var out []*tree.Node
	for c := range n.ElementsSeq() {
		if c.Is(uri, local) {
			out = append(out, c)
		}
	}
	return out
}

// extChildren yields the children of every a:ext of n's a:extLst.
func extChildren(n *tree.Node) func(func(*tree.Node) bool) {
	return func(yield func(*tree.Node) bool) {
		lst := n.Child(vsd.NSDrawingML, "extLst")
		if lst == nil {
			return
		}
		for ext := range lst.ElementsSeq() {
			if !ext.Is(vsd.NSDrawingML, "ext") {
				continue
			}
			for c := range ext.ElementsSeq() {
				if !yield(c) {
					return
				}
			}
		}
	}
}

// setID records the schemeEnum of vt:schemeID element id as the id of
// component comp; a missing element or an attribute that is not an
// integer records nothing.
func (t *Theme) setID(comp string, id *tree.Node) {
	if id == nil {
		return
	}
	if n, ok := intAttr(id, "schemeEnum"); ok {
		t.ids[comp] = n
	}
}

// ID returns the scheme id of component comp (CompColor and the
// others), and false when the part does not state one.
func (t *Theme) ID(comp string) (int, bool) {
	if t == nil {
		return 0, false
	}
	n, ok := t.ids[comp]
	return n, ok
}

// intAttr returns attribute name of n as a non-negative integer of at
// most 9 digits, and false when it is absent or not one.
func intAttr(n *tree.Node, name string) (int, bool) {
	v, ok := n.Attr(name)
	if !ok || v == "" || len(v) > 9 {
		return 0, false
	}
	i, err := strconv.Atoi(v)
	if err != nil || i < 0 {
		return 0, false
	}
	return i, true
}
