package cellfmt

// The reasons OfDxf gives for what a differential format (a dxfs/dxf
// entry, which conditional formats name by dxfId) holds that its
// fields do not show.
const (
	ReasonDxfFont   = "a conditional format's font property other than bold, italic, underline and colour (a size, a name, a strikethrough) is not shown"
	ReasonDxfNumFmt = "a conditional format's number format is not shown"
	ReasonDxfOther  = "a conditional format's alignment or protection is not shown"
	ReasonDxfFill   = "a conditional format's fill other than one solid colour (bgColor, as Excel stores it) is not shown"
)

// OfDxf returns differential format dxf (one <dxf> element's bytes) in
// range.format's fields and the reasons for what it holds that they do
// not show, in a fixed order without repeats. A dxf sets only what it
// names, so a false is shown too:
//   - bold, italic: the font's <b>, <i>: true when val is absent, "1" or
//     "true", false otherwise (Excel's <b val="0"/>);
//   - underline: <u> single (val absent) true, none false;
//   - color: the font's rgb="FFRRGGBB" colour as RRGGBB;
//   - fill: a patternFill whose patternType is absent or solid, its
//     bgColor rgb="FFRRGGBB" (a dxf's solid fill colour is its bgColor:
//     Excel writes <fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill>,
//     apache-poi NewStyleConditionalFormattings.xlsx), with no fgColor
//     or the automatic one (indexed 64);
//   - border, border_color: as Of reads a cell's border.
//
// Never shown, each with a reason: a number format, an alignment or
// protection, a font size, name or other property, a theme or indexed
// colour, a pattern or gradient fill, unequal border edges.
func OfDxf(dxf string) (Format, []string) {
	var f Format
	var why reasons
	e, err := parse(dxf)
	if err != nil {
		why.add(ReasonUnreadable)
		return f, why.list
	}
	kids, err := e.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return f, why.list
	}
	for _, c := range kids {
		switch c.local {
		case "font":
			dxfFont(c, &f, &why)
		case "fill":
			dxfFill(c, &f, &why)
		case "border":
			borderFields(c, &f, &why)
		case "numFmt":
			why.add(ReasonDxfNumFmt)
		case "alignment", "protection":
			why.add(ReasonDxfOther)
		case "extLst":
		default:
			why.add(ReasonUnreadable)
		}
	}
	return f, why.list
}

// dxfFont sets bold, italic, underline and color from a dxf's <font>.
func dxfFont(font element, f *Format, why *reasons) {
	kids, err := font.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return
	}
	for _, c := range kids {
		switch c.local {
		case "b":
			f.Bold = ptr(on(c))
		case "i":
			f.Italic = ptr(on(c))
		case "u":
			switch v, _ := c.attr("val"); v {
			case "", "single":
				f.Underline = ptr(true)
			case "none":
				f.Underline = ptr(false)
			default:
				why.add(ReasonUnderline)
			}
		case "color":
			if rgb, ok := opaqueRGB(c, why); ok {
				f.Color = &rgb
			} else {
				why.add(ReasonThemeColor) // an automatic colour too
			}
		default:
			why.add(ReasonDxfFont)
		}
	}
}

// dxfFill sets fill from a dxf's <fill>: a solid (or untyped)
// patternFill's bgColor.
func dxfFill(fill element, f *Format, why *reasons) {
	kids, err := fill.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return
	}
	for _, c := range kids {
		if c.local != "patternFill" {
			why.add(ReasonPattern)
			continue
		}
		switch t, _ := c.attr("patternType"); t {
		case "", "solid":
		case "none":
			why.add(ReasonDxfFill)
			continue
		default:
			why.add(ReasonPattern)
			continue
		}
		colours, err := c.children()
		if err != nil {
			why.add(ReasonUnreadable)
			return
		}
		var bg *string
		for _, g := range colours {
			switch g.local {
			case "bgColor":
				if rgb, ok := opaqueRGB(g, why); ok {
					bg = &rgb
				} else {
					why.add(ReasonThemeColor)
				}
			case "fgColor":
				if v, ok := g.attr("indexed"); ok && v == "64" {
					continue // the automatic colour
				}
				if v, ok := g.attr("auto"); ok && (v == "1" || v == "true") {
					continue
				}
				why.add(ReasonDxfFill)
				return
			}
		}
		if bg == nil {
			why.add(ReasonDxfFill)
			return
		}
		f.Fill = bg
	}
}
