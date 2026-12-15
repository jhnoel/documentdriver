package theme

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Prop is a dynamic theme property (vDynamicThemeString, MS-VSDX
// 2.5.9.12) that Value evaluates.
type Prop string

// The properties Value evaluates. Every other property is not derived.
const (
	FillColor   Prop = "FillColor"
	LineColor   Prop = "LineColor"
	TextColor   Prop = "TextColor"
	LineWeight  Prop = "LineWeight"
	LinePattern Prop = "LinePattern"
	FillPattern Prop = "FillPattern"
	LatinFont   Prop = "LatinFont"
)

// Theme index and quick style cell names (MS-VSDX 2.4.4).
const (
	CellThemeIndex     = "ThemeIndex"
	CellColorScheme    = "ColorSchemeIndex"
	CellEffectScheme   = "EffectSchemeIndex"
	CellConnScheme     = "ConnectorSchemeIndex"
	CellFontScheme     = "FontSchemeIndex"
	CellVarColor       = "VariationColorIndex"
	CellVarStyle       = "VariationStyleIndex"
	CellQSLineColor    = "QuickStyleLineColor"
	CellQSFillColor    = "QuickStyleFillColor"
	CellQSFontColor    = "QuickStyleFontColor"
	CellQSLineMatrix   = "QuickStyleLineMatrix"
	CellQSFillMatrix   = "QuickStyleFillMatrix"
	CellQSFontMatrix   = "QuickStyleFontMatrix"
	CellQSType         = "QuickStyleType"
	CellQSVariation    = "QuickStyleVariation"
	PageIndex          = 65534 // the index cell's value is the page sheet's
	CustomSchemeIndex  = 65535 // a custom (master) colour scheme
	noThemeFill        = "#96AFCF"
	noThemeLine        = "#1F477D"
	noThemeText        = "#000000"
	noThemeBackground  = "#FFFFFF"
	contrastMin        = 0.1666
	backgroundLightMax = 0.7292
)

// PropOf returns the property the bare THEMEVAL() of a cell evaluates
// (MS-VSDX 2.5.3.160: "the dynamic theme property value of the
// Cell_Type element that it resides in"): FillForegnd, LineColor,
// LineWeight, LinePattern, FillPattern, and the Character section's
// Color and Font, by the vDynamicThemeString table. Any other cell
// reports false.
func PropOf(section, cell string) (Prop, bool) {
	if section == vsd.SectionCharacter {
		switch cell {
		case vsd.CellCharColor:
			return TextColor, true
		case vsd.CellCharFont:
			return LatinFont, true
		}
		return "", false
	}
	if section != "" {
		return "", false
	}
	switch cell {
	case vsd.CellFillForegnd:
		return FillColor, true
	case vsd.CellLineColor:
		return LineColor, true
	case vsd.CellLineWeight:
		return LineWeight, true
	case vsd.CellLinePattern:
		return LinePattern, true
	case vsd.CellFillPattern:
		return FillPattern, true
	}
	return "", false
}

// Context is what Value needs of the shape whose cell it evaluates.
type Context struct {
	// Index returns the effective value of a theme index or quick
	// style cell of the shape (one of the Cell names above) as an
	// integer, with 65534 already replaced by the page sheet's value
	// and a cell no sheet stores as 0 (MS-VSDX 2.2.5.3.3.1); an error
	// when it cannot be derived.
	Index func(name string) (int, error)
	// Root returns the root style sheet's value of the host cell of
	// p (MS-VSDX 2.2.5.2.4.1), for the No Theme column and a quick
	// style matrix of 0; an error when it is not stored or not
	// derived.
	Root func(p Prop) (string, error)
	// Connector reports whether the shape inherits from the style
	// sheet named Connector (MS-VSDX 2.2.7.4.9).
	Connector bool
}

// Value evaluates the bare THEMEVAL() of the cell of property p for
// the shape of c with theme t (nil when the document has no theme
// part), as Visio stores the value: a colour "#RRGGBB", a weight in
// inches, a pattern number, a face name. An error says why it is not
// derived. The rules and their sources are in docs/vsdx-design.md
// (Theme resolution).
func Value(t *Theme, p Prop, c Context) (string, error) {
	var ix [3]int
	for i, name := range [...]string{CellThemeIndex, CellColorScheme, CellFontScheme} {
		v, err := c.Index(name)
		if err != nil {
			return "", err
		}
		ix[i] = v
	}
	if ix[0] == 0 || ix[1] == 0 || ix[2] == 0 {
		return noTheme(p, c)
	}
	if t == nil {
		return "", fmt.Errorf("the document has no theme part")
	}
	if err := t.check(CompTheme, ix[0]); err != nil {
		return "", err
	}
	e := eval{t: t, c: c}
	switch p {
	case FillColor, LineColor, TextColor:
		if err := t.check(CompColor, ix[1]); err != nil {
			return "", err
		}
		col, err := e.colour(p)
		if err != nil {
			return "", err
		}
		bg, err := t.color(t.bkgnd, nil)
		if err != nil {
			return "", fmt.Errorf("background colour: %w", err)
		}
		return variation(p, col, bg, c)
	case LineWeight, LinePattern:
		ln, err := e.line()
		if err != nil {
			return "", err
		}
		if ln == nil {
			return root(p, c)
		}
		if p == LineWeight {
			return lineWeight(ln)
		}
		return linePattern(ln)
	case FillPattern:
		f, err := e.fill()
		if err != nil {
			return "", err
		}
		if f == nil {
			return root(p, c)
		}
		return fillPattern(f)
	case LatinFont:
		if err := t.check(CompFont, ix[2]); err != nil {
			return "", err
		}
		if !t.hasFaces {
			return "", fmt.Errorf("the theme part has no major and minor Latin face")
		}
		if t.major != t.minor {
			return "", fmt.Errorf("major face %q and minor face %q differ: which one applies is not derived", t.major, t.minor)
		}
		return t.major, nil
	}
	return "", fmt.Errorf("theme property %s not derived", p)
}

// root returns the root style sheet's value of p, for a quick style
// matrix of 0 (MS-VSDX 2.4.4.272 and the other matrix cells).
func root(p Prop, c Context) (string, error) {
	v, err := c.Root(p)
	if err != nil {
		return "", fmt.Errorf("matrix 0: root style sheet: %w", err)
	}
	return v, nil
}

// noTheme is Value for a shape whose ThemeIndex, ColorSchemeIndex or
// FontSchemeIndex is 0: the "No Theme" column of vDynamicThemeString
// (MS-VSDX 2.5.9.12), a literal colour (with QuickStyleVariation
// applied against the No Theme background) or the root style sheet's
// cell for the others.
func noTheme(p Prop, c Context) (string, error) {
	var hex string
	switch p {
	case FillColor:
		hex = noThemeFill
	case LineColor:
		hex = noThemeLine
	case TextColor:
		hex = noThemeText
	default:
		v, err := c.Root(p)
		if err != nil {
			return "", fmt.Errorf("no theme: root style sheet: %w", err)
		}
		return v, nil
	}
	col, _ := ParseHex(hex)
	bg, _ := ParseHex(noThemeBackground)
	return variation(p, col, bg, c)
}

// variation applies QuickStyleVariation (MS-VSDX 2.4.4.278) to colour
// col of p against background bg: with the property's bit set (0x2
// text, 0x4 line, 0x8 fill) and a luminance difference under 16.66%,
// white when the background's luminance is at most 72.92%; the other
// branch (the colour of largest difference) is not derived. A value
// above 15 is not derived.
func variation(p Prop, col, bg RGB, c Context) (string, error) {
	v, err := c.Index(CellQSVariation)
	if err != nil {
		return "", err
	}
	if v > 15 {
		return "", fmt.Errorf("%s %d not derived", CellQSVariation, v)
	}
	bit := map[Prop]int{TextColor: 2, LineColor: 4, FillColor: 8}[p]
	if v&bit == 0 {
		return col.Hex(), nil
	}
	d := col.Lum() - bg.Lum()
	if d < 0 {
		d = -d
	}
	if d >= contrastMin {
		return col.Hex(), nil
	}
	if bg.Lum() <= backgroundLightMax {
		return RGB{255, 255, 255}.Hex(), nil
	}
	return "", fmt.Errorf("%s contrast colour against a light background not derived", CellQSVariation)
}

// eval evaluates one property of one shape against one theme.
type eval struct {
	t *Theme
	c Context
}

// connector reports whether the shape's fill, line and effect
// matrices refer to the connector scheme, by QuickStyleType (MS-VSDX
// 2.4.4.277): 0 by the shape's connector-ness, 1 and 2 never, 3
// always; other values are an error.
func (e eval) connector() (bool, error) {
	qt, err := e.c.Index(CellQSType)
	if err != nil {
		return false, err
	}
	switch qt {
	case 0:
		return e.c.Connector, nil
	case 1, 2:
		return false, nil
	case 3:
		return true, nil
	}
	return false, fmt.Errorf("%s %d not derived", CellQSType, qt)
}

// scheme returns the effect or connector scheme (conn) after checking
// its index cell against the theme part.
func (e eval) scheme(conn bool) (*scheme, error) {
	comp, cell, s := CompEffect, CellEffectScheme, &e.t.effect
	if conn {
		comp, cell, s = CompConnector, CellConnScheme, &e.t.connector
	}
	v, err := e.c.Index(cell)
	if err != nil {
		return nil, err
	}
	if err := e.t.check(comp, v); err != nil {
		return nil, err
	}
	if !s.present {
		return nil, fmt.Errorf("the theme part has no %s scheme", comp)
	}
	return s, nil
}

// matrix returns the 1-based quick style slice of matrix cell name
// (MS-VSDX 2.4.4.27x): 1 to 6 as stored, 100 to 103 through the
// varStyle of VariationStyleIndex (pick chooses its index), and 0 for
// the root style sheet (reported by root true).
func (e eval) matrix(name string, pick func(varStyle) (int, bool)) (m int, root bool, err error) {
	v, err := e.c.Index(name)
	if err != nil {
		return 0, false, err
	}
	switch {
	case v == 0:
		return 0, true, nil
	case v >= 1 && v <= 6:
		return v, false, nil
	case v >= 100 && v <= 103:
		vs, err := e.c.Index(CellVarStyle)
		if err != nil {
			return 0, false, err
		}
		if vs < 0 || vs >= len(e.t.varStyles) || v-100 >= len(e.t.varStyles[vs]) {
			return 0, false, fmt.Errorf("%s %d: variation style %d not in the theme part", name, v, vs)
		}
		n, ok := pick(e.t.varStyles[vs][v-100])
		if !ok {
			return 0, false, fmt.Errorf("%s %d: variation style index not stated", name, v)
		}
		if n < 1 {
			// The indexes are 1-based positions in the style lists
			// (theme slices 1 to 6); what 0 means is not stated.
			return 0, false, fmt.Errorf("%s %d: variation style index %d not derived", name, v, n)
		}
		return n, false, nil
	}
	return 0, false, fmt.Errorf("%s %d not derived", name, v)
}

// slot returns the colour of quick style colour cell name (the
// QuickStyleFillColor table, MS-VSDX 2.4.4.271): 0 to 7 dk1, lt1,
// accent1 to accent6; 8 vt:bkgnd; 100 to 106 the variation colour
// scheme of VariationColorIndex (varColor1 for a monotone scheme,
// otherwise varColor1 to varColor7). Other values are not derived.
func (e eval) slot(name string) (RGB, error) {
	q, err := e.c.Index(name)
	if err != nil {
		return RGB{}, err
	}
	var el *tree.Node
	switch {
	case q >= 0 && q <= 7:
		el = e.t.colors[[...]string{"dk1", "lt1", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"}[q]]
	case q == 8:
		el = e.t.bkgnd
	case q >= 100 && q <= 106:
		vc, err := e.c.Index(CellVarColor)
		if err != nil {
			return RGB{}, err
		}
		if vc < 0 || vc >= len(e.t.varColors) {
			return RGB{}, fmt.Errorf("%s %d: variation colour scheme %d not in the theme part", name, q, vc)
		}
		v := e.t.varColors[vc]
		if v.monotone {
			el = v.colors[0]
		} else {
			el = v.colors[q-100]
		}
	default:
		return RGB{}, fmt.Errorf("%s %d not derived", name, q)
	}
	c, err := e.t.color(el, nil)
	if err != nil {
		return RGB{}, fmt.Errorf("%s %d: %w", name, q, err)
	}
	return c, nil
}

// withSlot evaluates colour element el with phClr the colour of quick
// style colour cell name; the slot is evaluated only when el uses it.
func (e eval) withSlot(el *tree.Node, name string) (RGB, error) {
	if !usesPh(el) {
		return e.t.color(el, nil)
	}
	ph, err := e.slot(name)
	if err != nil {
		return RGB{}, err
	}
	return e.t.color(el, &ph)
}

// usesPh reports whether colour element el is schemeClr phClr.
func usesPh(el *tree.Node) bool {
	if el == nil || el.Local() != "schemeClr" {
		return false
	}
	v, _ := el.Attr("val")
	return v == "phClr"
}

// colour evaluates FillColor, LineColor or TextColor before
// QuickStyleVariation.
func (e eval) colour(p Prop) (RGB, error) {
	switch p {
	case FillColor:
		f, err := e.fill()
		if err != nil {
			return RGB{}, err
		}
		if f == nil {
			return e.rootColour(p)
		}
		if !f.Is(vsd.NSDrawingML, "solidFill") {
			return RGB{}, fmt.Errorf("fill style %s not derived", f.Local())
		}
		return e.withSlot(f.FirstElement(), CellQSFillColor)
	case LineColor:
		ln, err := e.line()
		if err != nil {
			return RGB{}, err
		}
		if ln == nil {
			return e.rootColour(p)
		}
		sf := ln.Child(vsd.NSDrawingML, "solidFill")
		if sf == nil {
			return RGB{}, fmt.Errorf("line style without solidFill not derived")
		}
		return e.withSlot(sf.FirstElement(), CellQSLineColor)
	}
	s, err := e.scheme(e.c.Connector)
	if err != nil {
		return RGB{}, err
	}
	m, root, err := e.matrix(CellQSFontMatrix, func(v varStyle) (int, bool) { return v.font, v.hasF })
	if err != nil {
		return RGB{}, err
	}
	if root {
		return e.rootColour(p)
	}
	if m > len(s.fonts) {
		return RGB{}, fmt.Errorf("font style %d not in the theme part", m)
	}
	cl := s.fonts[m-1].Child(vsd.NSTheme, "color")
	if cl == nil {
		return RGB{}, fmt.Errorf("font style %d has no colour", m)
	}
	return e.withSlot(cl.FirstElement(), CellQSFontColor)
}

// rootColour returns the root style sheet's colour of p, for a quick
// style matrix of 0.
func (e eval) rootColour(p Prop) (RGB, error) {
	v, err := e.c.Root(p)
	if err != nil {
		return RGB{}, fmt.Errorf("matrix 0: root style sheet: %w", err)
	}
	c, ok := ParseHex(v)
	if !ok {
		return RGB{}, fmt.Errorf("matrix 0: root style sheet colour %q not derived", v)
	}
	return c, nil
}

// fill returns the fill style of the shape's QuickStyleFillMatrix in
// its scheme, or nil for matrix 0 (the root style sheet).
func (e eval) fill() (*tree.Node, error) {
	conn, err := e.connector()
	if err != nil {
		return nil, err
	}
	s, err := e.scheme(conn)
	if err != nil {
		return nil, err
	}
	m, root, err := e.matrix(CellQSFillMatrix, func(v varStyle) (int, bool) { return v.fill, v.hasFill })
	if err != nil || root {
		return nil, err
	}
	if m > len(s.fills) {
		return nil, fmt.Errorf("fill style %d not in the theme part", m)
	}
	return s.fills[m-1], nil
}

// line returns the a:ln of the shape's QuickStyleLineMatrix in its
// scheme, or nil for matrix 0 (the root style sheet).
func (e eval) line() (*tree.Node, error) {
	conn, err := e.connector()
	if err != nil {
		return nil, err
	}
	s, err := e.scheme(conn)
	if err != nil {
		return nil, err
	}
	m, root, err := e.matrix(CellQSLineMatrix, func(v varStyle) (int, bool) { return v.line, v.hasLine })
	if err != nil || root {
		return nil, err
	}
	if m > len(s.lines) {
		return nil, fmt.Errorf("line style %d not in the theme part", m)
	}
	return s.lines[m-1], nil
}

// lineWeight returns the width of a:ln ln (EMU, ISO/IEC 29500-1
// 20.1.2.2.24) in inches.
func lineWeight(ln *tree.Node) (string, error) {
	w, ok := intAttr(ln, "w")
	if !ok {
		return "", fmt.Errorf("line style has no width")
	}
	return strconv.FormatFloat(float64(w)/vsd.EMUPerInch, 'g', -1, 64), nil
}

// linePattern returns the Visio LinePattern of a:ln ln: 0 for
// a:noFill, 1 for a:solidFill with no dash or a:prstDash solid (ISO/IEC
// 29500-1 20.1.8.48); any other line is not derived.
func linePattern(ln *tree.Node) (string, error) {
	if ln.Child(vsd.NSDrawingML, "noFill") != nil {
		return "0", nil
	}
	if ln.Child(vsd.NSDrawingML, "solidFill") == nil {
		return "", fmt.Errorf("line style fill not derived")
	}
	if ln.Child(vsd.NSDrawingML, "custDash") != nil {
		return "", fmt.Errorf("custom dash not derived")
	}
	if d := ln.Child(vsd.NSDrawingML, "prstDash"); d != nil {
		if v, _ := d.Attr("val"); v != "solid" {
			return "", fmt.Errorf("dash %s not derived", v)
		}
	}
	return "1", nil
}

// fillPattern returns the Visio FillPattern of fill style f: 0 for
// a:noFill, 1 for a:solidFill; any other fill (gradients, patterns,
// pictures) is not derived.
func fillPattern(f *tree.Node) (string, error) {
	switch {
	case f.Is(vsd.NSDrawingML, "noFill"):
		return "0", nil
	case f.Is(vsd.NSDrawingML, "solidFill"):
		return "1", nil
	}
	return "", fmt.Errorf("fill style %s not derived", f.Local())
}

// check reports whether index value v of component comp names the
// theme part's scheme: 65535 (a custom master scheme) and a value
// other than the part's schemeEnum are errors, as is a part that
// states no id for comp.
func (t *Theme) check(comp string, v int) error {
	if v == CustomSchemeIndex {
		return fmt.Errorf("custom %s scheme (%d) not derived", comp, v)
	}
	id, ok := t.ID(comp)
	if !ok {
		return fmt.Errorf("the theme part states no %s scheme id", comp)
	}
	if id != v {
		return fmt.Errorf("%s scheme %d is not the theme part's (%d)", comp, v, id)
	}
	return nil
}
