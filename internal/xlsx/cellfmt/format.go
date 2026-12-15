package cellfmt

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/numfmt"
)

// Format is a cell format in range.format's fields. A nil field is one
// the format leaves at Excel's default (General, not bold, no fill, no
// border, general and bottom alignment, no wrap) or one that cannot be
// shown faithfully in these fields (Of says why); a set one is what
// range.format would write to give a cell that format.
type Format struct {
	NumberFormat *string `json:"number_format,omitempty"`
	Bold         *bool   `json:"bold,omitempty"`
	Italic       *bool   `json:"italic,omitempty"`
	Underline    *bool   `json:"underline,omitempty"`
	Color        *string `json:"color,omitempty"`
	Fill         *string `json:"fill,omitempty"`
	Align        *string `json:"align,omitempty"`
	Valign       *string `json:"valign,omitempty"`
	Wrap         *bool   `json:"wrap,omitempty"`
	Border       *string `json:"border,omitempty"`
	BorderColor  *string `json:"border_color,omitempty"`
}

// Lists are the styles part's lists as stored: custom number formats by
// id, and the bytes of each font, fill, border and cellXfs xf element
// in order (an element's index is its id).
type Lists struct {
	NumFmts                    map[int]string
	Fonts, Fills, Borders, XFs []string
	// Dxfs are the bytes of each dxfs entry (the differential formats
	// conditional formats name by dxfId), in index order: sml.Entries,
	// as for the other lists, so an mc:AlternateContent is its
	// Fallback's dxf (Hancell wraps entries so, apache-poi
	// style-alternate-content.xlsx).
	Dxfs []string
	// DxfsAmbiguous is a dxfs list holding an mc:AlternateContent whose
	// branches differ in entries (sml.Entries): Dxfs holds the entries
	// before it, and which entry a dxfId at or past len(Dxfs) names is
	// not derived, so none is shown there and none is appended. It
	// blocks no other style, unlike Ambiguous.
	DxfsAmbiguous bool
	// Ambiguous names the first of fonts, fills, borders and cellXfs
	// whose entries cannot be indexed ("" when all can): it holds an
	// mc:AlternateContent whose branches differ in entries
	// (sml.Entries). Its list holds the entries before it only.
	Ambiguous string
	// Strict is a styles part in the Strict namespace.
	Strict bool
}

// The reasons Of gives for a field it leaves out (a note's reason: no
// document text but a style id).
const (
	ReasonThemeColor   = "a font, fill or border colour from the theme or the indexed palette is not shown (range.format writes RRGGBB)"
	ReasonUnderline    = "an underline other than single is not shown"
	ReasonPattern      = "a fill other than a solid colour is not shown"
	ReasonBorderEdges  = "a border whose four edges differ is not shown (range.format sets all four)"
	ReasonUnreadable   = "a style that does not parse or names a font, fill or border the styles part does not have is not shown"
	ReasonNoFormatCode = "a number format id with no code is not shown"
	ReasonOutOfCellXfs = "a cell whose style index is not in cellXfs is not shown"
	ReasonBadValue     = "an alignment or border style the schema does not allow is not shown"
	ReasonFontFace     = "a font name or size other than the workbook's default font is not shown"
)

// Of returns cellXfs entry xf's format and the reasons for each field it
// leaves out, in a fixed order without repeats. Rules, each the inverse
// of what range.format writes:
//   - number_format: the xf's numFmtId as a code (a custom numFmt, else
//     the built-in one); General is the default and is not shown.
//   - bold, italic, underline: the font's <b>, <i>, <u> (val absent,
//     "1" or "true"; underline "single"); false is not shown.
//   - color, fill, border_color: an rgb="FFRRGGBB" colour as RRGGBB,
//     upper case; fill only for patternType="solid" (its fgColor).
//   - border: the style of all four edges (left or start, right or end,
//     top, bottom) when they are the same and not none.
//   - align, valign, wrap: the xf's <alignment> horizontal (not
//     general), vertical (not bottom) and wrapText.
func Of(l Lists, xf int) (Format, []string) {
	var f Format
	var why reasons
	if xf < 0 || xf >= len(l.XFs) {
		why.add(ReasonOutOfCellXfs)
		return f, why.list
	}
	e, err := parse(l.XFs[xf])
	if err != nil {
		why.add(ReasonUnreadable)
		return f, why.list
	}
	numberFormat(l, e, &f, &why)
	if font, ok := listed(l.Fonts, e, "fontId", &why); ok {
		var base element
		if len(l.Fonts) > 0 {
			base, _ = parse(l.Fonts[0]) // a default font that does not parse is no font
		}
		fontFields(font, base, &f, &why)
	}
	if fill, ok := listed(l.Fills, e, "fillId", &why); ok {
		fillField(fill, &f, &why)
	}
	if border, ok := listed(l.Borders, e, "borderId", &why); ok {
		borderFields(border, &f, &why)
	}
	alignment(e, &f, &why)
	return f, why.list
}

// reasons collects distinct reasons in the order first given.
type reasons struct{ list []string }

// add records reason once.
func (r *reasons) add(reason string) {
	for _, s := range r.list {
		if s == reason {
			return
		}
	}
	r.list = append(r.list, reason)
}

// listed returns the element of list that xf's attribute attr names (0
// when absent); false, with a reason, when it is out of range or does
// not parse.
func listed(list []string, xf element, attr string, why *reasons) (element, bool) {
	id := 0
	if v, ok := xf.attr(attr); ok {
		n, err := strconv.Atoi(v)
		if err != nil {
			why.add(ReasonUnreadable)
			return element{}, false
		}
		id = n
	}
	if id < 0 || id >= len(list) {
		if len(list) == 0 && id == 0 {
			return element{}, false // no list at all: nothing set
		}
		why.add(ReasonUnreadable)
		return element{}, false
	}
	e, err := parse(list[id])
	if err != nil {
		why.add(ReasonUnreadable)
		return element{}, false
	}
	return e, true
}

// numberFormat sets f's number format from xf's numFmtId.
func numberFormat(l Lists, xf element, f *Format, why *reasons) {
	v, ok := xf.attr("numFmtId")
	if !ok {
		return
	}
	id, err := strconv.Atoi(v)
	if err != nil || id < 0 {
		why.add(ReasonNoFormatCode)
		return
	}
	code, ok := l.NumFmts[id]
	if !ok {
		code, ok = numfmt.BuiltIn(id)
	}
	switch {
	case !ok || code == "":
		if id != 0 {
			why.add(ReasonNoFormatCode)
		}
	case code != "General":
		f.NumberFormat = &code
	}
}

// fontFields sets bold, italic, underline and color from a <font>; a
// colour, name or size the same as the workbook's default font (base,
// font 0) is the default.
func fontFields(font, base element, f *Format, why *reasons) {
	kids, err := font.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return
	}
	baseKids, _ := base.children() // an unreadable default font has no children to match
	same := func(c element) bool {
		for _, b := range baseKids {
			if b.local == c.local {
				return sameAttrs(b, c)
			}
		}
		return false
	}
	face := map[string]bool{}
	for _, c := range kids {
		if c.local == "name" || c.local == "sz" {
			face[c.local] = true
			if !same(c) {
				why.add(ReasonFontFace)
			}
		}
	}
	for _, b := range baseKids {
		if (b.local == "name" || b.local == "sz") && !face[b.local] {
			why.add(ReasonFontFace)
		}
	}
	for _, c := range kids {
		switch c.local {
		case "b":
			if on(c) {
				f.Bold = ptr(true)
			}
		case "i":
			if on(c) {
				f.Italic = ptr(true)
			}
		case "u":
			switch v, _ := c.attr("val"); v {
			case "", "single":
				f.Underline = ptr(true)
			case "none":
			default:
				why.add(ReasonUnderline)
			}
		case "color":
			if same(c) {
				continue
			}
			if rgb, ok := opaqueRGB(c, why); ok {
				f.Color = &rgb
			}
		}
	}
}

// fillField sets fill from a <fill> whose patternFill is solid.
func fillField(fill element, f *Format, why *reasons) {
	kids, err := fill.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return
	}
	for _, c := range kids {
		switch c.local {
		case "patternFill":
			switch t, _ := c.attr("patternType"); t {
			case "", "none", "gray125":
				// No fill: "" and none are empty, gray125 is the
				// reserved second entry Excel writes.
			case "solid":
				fg, err := c.children()
				if err != nil {
					why.add(ReasonUnreadable)
					return
				}
				for _, g := range fg {
					if g.local == "fgColor" {
						if rgb, ok := opaqueRGB(g, why); ok {
							f.Fill = &rgb
						}
					}
				}
			default:
				why.add(ReasonPattern)
			}
		case "gradientFill":
			why.add(ReasonPattern)
		}
	}
}

// borderFields sets border and border_color from a <border> whose four
// edges share a style.
func borderFields(border element, f *Format, why *reasons) {
	kids, err := border.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return
	}
	edges := map[string]edge{}
	for _, c := range kids {
		side := c.local
		switch side {
		case "start":
			side = "left"
		case "end":
			side = "right"
		case "left", "right", "top", "bottom":
		default:
			continue
		}
		e := edge{auto: true}
		if s, ok := c.attr("style"); ok {
			e.style = s
		}
		cs, err := c.children()
		if err != nil {
			why.add(ReasonUnreadable)
			return
		}
		for _, col := range cs {
			if col.local != "color" {
				continue
			}
			if v, ok := col.attr("indexed"); ok && v == "64" {
				continue // the automatic colour, as range.format writes it
			}
			if v, ok := col.attr("auto"); ok && (v == "1" || v == "true") {
				continue
			}
			e.auto = false
			if rgb, ok := opaqueRGB(col, nil); ok {
				e.color, e.known = rgb, true
			}
		}
		edges[side] = e
	}
	first := edges["left"]
	for _, side := range []string{"right", "top", "bottom"} {
		e := edges[side]
		if e.style != first.style {
			if styleOf(e) != "none" || styleOf(first) != "none" {
				why.add(ReasonBorderEdges)
			}
			return
		}
	}
	if styleOf(first) == "none" {
		return
	}
	for _, side := range []string{"right", "top", "bottom"} {
		e := edges[side]
		if e.auto != first.auto || e.color != first.color || e.known != first.known {
			why.add(ReasonBorderEdges)
			return
		}
	}
	if !first.auto && !first.known {
		// range.format's border without border_color writes the
		// automatic colour, so the style alone would not read back.
		why.add(ReasonThemeColor)
		return
	}
	if schema.CheckAttr("x:CT_BorderPr", "style", first.style) != nil {
		why.add(ReasonBadValue)
		return
	}
	style := first.style
	f.Border = &style
	if !first.auto {
		c := first.color
		f.BorderColor = &c
	}
}

// edge is one border edge: its style, and its colour (auto: the
// automatic colour; known: an opaque RRGGBB in color).
type edge struct {
	style, color string
	auto, known  bool
}

// styleOf returns an edge's style, "none" when it has none.
func styleOf(e edge) string {
	if e.style == "" {
		return "none"
	}
	return e.style
}

// alignment sets align, valign and wrap from xf's <alignment>.
func alignment(xf element, f *Format, why *reasons) {
	kids, err := xf.children()
	if err != nil {
		why.add(ReasonUnreadable)
		return
	}
	for _, c := range kids {
		if c.local != "alignment" {
			continue
		}
		if v, ok := c.attr("horizontal"); ok && v != "general" {
			if schema.CheckAttr("x:CT_CellAlignment", "horizontal", v) != nil {
				why.add(ReasonBadValue)
			} else {
				f.Align = &v
			}
		}
		if v, ok := c.attr("vertical"); ok && v != "bottom" {
			if schema.CheckAttr("x:CT_CellAlignment", "vertical", v) != nil {
				why.add(ReasonBadValue)
			} else {
				f.Valign = &v
			}
		}
		if v, ok := c.attr("wrapText"); ok && (v == "1" || v == "true") {
			f.Wrap = ptr(true)
		}
	}
}

// sameAttrs reports whether a and b have the same attributes with the
// same decoded values, in any order.
func sameAttrs(a, b element) bool {
	n := 0
	for at := range xmlscan.Attrs(a.src, a.tok) {
		n++
		v, ok := b.attr(at.Name(a.src))
		if !ok || v != at.Value(a.src) {
			return false
		}
	}
	for range xmlscan.Attrs(b.src, b.tok) {
		n--
	}
	return n == 0
}

// on reports whether a boolean font property (<b>, <i>) is on: val
// absent, "1" or "true".
func on(e element) bool {
	v, ok := e.attr("val")
	return !ok || v == "1" || v == "true"
}

// opaqueRGB returns a colour element's rgb as RRGGBB, upper case, when
// it is rgb="FFRRGGBB"; otherwise false, and when why is set a reason
// (a theme, indexed or translucent colour). An auto colour is false
// without a reason.
func opaqueRGB(c element, why *reasons) (string, bool) {
	if v, ok := c.attr("rgb"); ok && len(v) == 8 && strings.EqualFold(v[:2], "FF") && isHex(v[2:]) {
		return strings.ToUpper(v[2:]), true
	}
	if v, ok := c.attr("auto"); ok && (v == "1" || v == "true") {
		return "", false
	}
	if why != nil {
		why.add(ReasonThemeColor)
	}
	return "", false
}

// isHex reports whether s is all hexadecimal digits.
func isHex(s string) bool {
	for i := 0; i < len(s); i++ {
		c := s[i]
		if !('0' <= c && c <= '9' || 'a' <= c && c <= 'f' || 'A' <= c && c <= 'F') {
			return false
		}
	}
	return s != ""
}

// ptr returns a pointer to v.
func ptr[T any](v T) *T { return &v }

// Key is a text equal for two Formats exactly when every field is: the
// grouping key of read's style regions.
func (f Format) Key() string {
	var b strings.Builder
	for _, s := range []*string{f.NumberFormat, f.Color, f.Fill, f.Align, f.Valign, f.Border, f.BorderColor} {
		if s == nil {
			b.WriteString("\x00-")
		} else {
			b.WriteString("\x00=" + *s)
		}
	}
	for _, v := range []*bool{f.Bold, f.Italic, f.Underline, f.Wrap} {
		switch {
		case v == nil:
			b.WriteString("\x00-")
		case *v:
			b.WriteString("\x00t")
		default:
			b.WriteString("\x00f")
		}
	}
	return b.String()
}

// Empty reports whether f sets no field.
func (f Format) Empty() bool {
	return f.NumberFormat == nil && f.Bold == nil && f.Italic == nil && f.Underline == nil &&
		f.Color == nil && f.Fill == nil && f.Align == nil && f.Valign == nil && f.Wrap == nil &&
		f.Border == nil && f.BorderColor == nil
}
