package build

import (
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The style of a table, row or cell, as read writes it (view's tableCSS),
// stored as the properties it describes: the inverse of that rendering,
// property by property. Other forms of CSS that mean the same are taken
// too: the shorthands border and padding, px lengths, a border's parts in
// any order, border-collapse:collapse (what Word does) and text-align on
// a cell (its paragraphs': collect). Anything else in the style, or a
// property the element cannot carry, is refused (an AttributeError for
// style) with what does it (refusedProperty).

// scope is the element a style belongs to.
type scope uint8

const (
	scopeTable scope = iota
	scopeRow
	scopeCell
)

// tableCSS writes css into bag, the element's w:tblPr, w:trPr or w:tcPr.
func tableCSS(h *core.Handle, bag *tree.Node, sc scope, css string) error {
	if css == "" {
		return nil
	}
	if errs := (cssWriter{h: h, bag: bag, sc: sc}).style(css, true); len(errs) > 0 {
		return errs[0]
	}
	return nil
}

// CheckTableCSS is every refusal of css as the style of a table, row or
// cell element tag (table, tr, td or th): one for each property.
func CheckTableCSS(tag, css string) []error {
	sc, ok := map[string]scope{"table": scopeTable, "tr": scopeRow}[tag]
	if !ok {
		sc = scopeCell
	}
	return cssWriter{sc: sc}.style(css, false)
}

// cssWriter writes one element's style; without a handle it only checks
// it.
type cssWriter struct {
	h   *core.Handle
	bag *tree.Node
	sc  scope
}

// style applies css and returns its refusals, or with first the first.
func (w cssWriter) style(css string, first bool) []error {
	decls, err := html.Declarations(css)
	if err != nil {
		return []error{styleErr("%s", err.Error())}
	}
	all := cssDecls{value: map[string]string{}, place: map[string]int{}}
	for _, d := range decls {
		all.value[d.Name] = d.Value
	}
	i := 0
	for part := range strings.SplitSeq(css, ";") {
		name, _, _ := strings.Cut(part, ":")
		all.place[ascii.Lower(strings.TrimSpace(name))] = i
		i++
	}
	// Declarations sorts by name, so the properties are written, and
	// errors found, in the same order for the same style.
	var errs []error
	for _, d := range decls {
		if err := w.decl(d.Name, d.Value, all); err != nil {
			errs = append(errs, err)
			if first {
				break
			}
		}
	}
	return errs
}

// cssDecls are a style's declarations by property: the value and the
// place in the style.
type cssDecls struct {
	value map[string]string
	place map[string]int
}

// overrides reports whether the style gives property a after property b,
// so that a holds where both speak.
func (c cssDecls) overrides(a, b string) bool {
	_, has := c.value[a]
	return has && c.place[a] > c.place[b]
}

// in refuses name unless the element is one of scopes.
func (w cssWriter) in(name string, scopes ...scope) error {
	if !slices.Contains(scopes, w.sc) {
		return refusedProperty(name, w.sc)
	}
	return nil
}

// sides are the sides border and padding name, in the order the CSS
// shorthand gives four values.
var sides = [...]string{"top", "right", "bottom", "left"}

// decl applies one CSS declaration to the current table, row or cell
// scope; a length or percentage is written in the form of the part's
// conformance class (model.NewTwips, model.FormatPercent).
func (w cssWriter) decl(name, v string, all cssDecls) error {
	switch name {
	case "width":
		if err := w.in(name, scopeTable, scopeCell); err != nil {
			return err
		}
		tag := "tblW"
		if w.sc == scopeCell {
			tag = "tcW"
		}
		return w.width(tag, v)
	case "table-layout":
		if err := w.in(name, scopeTable); err != nil {
			return err
		}
		t, ok := map[string]string{"fixed": "fixed", "auto": "autofit"}[v]
		if !ok {
			return styleErr("table-layout must be fixed or auto")
		}
		return w.attrs("tblLayout", "type", t)
	case "margin-left", "margin-right":
		if err := w.in(name, scopeTable, scopeRow); err != nil {
			return err
		}
		if name == "margin-right" {
			return nil // written with margin-left
		}
		jc, ok := map[[2]string]string{{"auto", "auto"}: "center", {"auto", "0"}: "right", {"0", "auto"}: "left"}[[2]string{zero(v), zero(all.value["margin-right"])}]
		if !ok {
			return styleErr("a table's margin-left and margin-right are its alignment: auto auto (center), auto 0 (right) or 0 auto (left)")
		}
		return w.attrs("jc", "val", jc)
	case "background-color":
		if err := w.in(name, scopeTable, scopeCell); err != nil {
			return err
		}
		fill, ok := hexColor(v)
		if !ok {
			return styleErr("background-color must be #RRGGBB, not %s", v)
		}
		return w.attrs("shd", "val", "clear", "color", "auto", "fill", fill)
	case "vertical-align":
		if err := w.in(name, scopeCell); err != nil {
			return err
		}
		a, ok := map[string]string{"top": "top", "middle": "center", "bottom": "bottom"}[v]
		if !ok {
			return styleErr("vertical-align must be top, middle or bottom")
		}
		return w.attrs("vAlign", "val", a)
	case "height":
		if err := w.in(name, scopeRow); err != nil {
			return err
		}
		tw, err := points(name, v)
		if err != nil {
			return err
		}
		return w.attrs("trHeight", "val", model.NewTwips(w.bag, tw))
	case "break-inside":
		if err := w.in(name, scopeRow); err != nil {
			return err
		}
		if v != "avoid" {
			return styleErr("break-inside must be avoid")
		}
		_, err := w.ensure("cantSplit")
		return err
	case "border-collapse":
		if err := w.in(name, scopeTable, scopeRow); err != nil {
			return err
		}
		if v != "collapse" && (v != "separate" || all.value["border-spacing"] == "") {
			return styleErr("border-collapse must be collapse, or separate with border-spacing")
		}
		return nil // collapse is what Word does; separate is written with border-spacing
	case "border-spacing":
		if err := w.in(name, scopeTable, scopeRow); err != nil {
			return err
		}
		if all.value["border-collapse"] != "separate" {
			return styleErr("border-spacing needs border-collapse:separate")
		}
		tw, err := points(name, v)
		if err != nil {
			return err
		}
		return w.attrs("tblCellSpacing", "w", model.NewTwips(w.bag, tw), "type", "dxa")
	case "padding", "padding-top", "padding-left", "padding-bottom", "padding-right":
		if err := w.in(name, scopeTable, scopeCell); err != nil {
			return err
		}
		return w.padding(name, v, all)
	case "border", "border-top", "border-left", "border-bottom", "border-right":
		if err := w.in(name, scopeTable, scopeCell); err != nil {
			return err
		}
		kv, err := border(name, v)
		if err != nil {
			return err
		}
		return eachSide("border", name, all, func(_ int, side string) error {
			return w.side("tblBorders", "tcBorders", side, kv...)
		})
	case "text-align":
		if err := w.in(name, scopeCell); err != nil {
			return err
		}
		if !textAligns[v] {
			return styleErr("text-align must be left, center, right or justify")
		}
		return nil // the cell's paragraphs carry it (collect)
	}
	return refusedProperty(name, w.sc)
}

// textAligns are the values text-align takes, as on a paragraph.
var textAligns = map[string]bool{"left": true, "center": true, "right": true, "justify": true}

// eachSide calls set for each side property name gives (family is border
// or padding; name is it, for the four sides, or one side of it), with
// the side's place in sides, but not for a side another property of the
// style gives later.
func eachSide(family, name string, all cssDecls, set func(i int, side string) error) error {
	for i, side := range sides {
		one := family + "-" + side
		if name != family && name != one ||
			name == family && all.overrides(one, family) || name == one && all.overrides(family, one) {
			continue
		}
		if err := set(i, side); err != nil {
			return err
		}
	}
	return nil
}

// padding writes the lengths of padding (one to four, as CSS assigns
// them to the sides) or of one side.
func (w cssWriter) padding(name, v string, all cssDecls) error {
	parts := []string{v}
	if name == "padding" {
		if parts = strings.Fields(v); len(parts) > 4 {
			return styleErr("padding takes one to four lengths (for example 4pt 8pt)")
		}
	}
	var tw [4]int64
	for i, p := range parts {
		n, err := points(name, p)
		if err != nil {
			return err
		}
		tw[i] = n
	}
	from := [...][4]int{{0, 0, 0, 0}, {0, 1, 0, 1}, {0, 1, 2, 1}, {0, 1, 2, 3}}[len(parts)-1]
	return eachSide("padding", name, all, func(i int, side string) error {
		return w.side("tblCellMar", "tcMar", side, "w", model.NewTwips(w.bag, tw[from[i]]), "type", "dxa")
	})
}

// width writes a preferred width: auto, a percentage or points, a
// percentage or a length (auto's zero too) in the form of the part's
// conformance class (model.FormatPercent, model.NewTwips: Strict a
// percentage, a universal measure in points; Transitional fiftieths,
// twips).
func (w cssWriter) width(tag, v string) error {
	switch {
	case v == "auto":
		return w.attrs(tag, "w", model.NewTwips(w.bag, 0), "type", "auto")
	case strings.HasSuffix(v, "%"):
		f, ok := number(strings.TrimSuffix(v, "%"))
		if !ok || f <= 0 || f > 100 {
			return styleErr("a percentage width must be more than 0 and at most 100")
		}
		return w.attrs(tag, "w", model.FormatPercent("", false, model.IsStrict(w.bag), f), "type", "pct")
	}
	tw, err := points("width", v)
	if err != nil {
		return err
	}
	return w.attrs(tag, "w", model.NewTwips(w.bag, tw), "type", "dxa")
}

// side writes one side's attributes in the table's or the cell's
// container of sides, left and right named as the part's conformance
// class spells them (model.Side: start and end in a Strict part).
func (w cssWriter) side(tableTag, cellTag, side string, kv ...string) error {
	if w.h == nil {
		return nil
	}
	tag := tableTag
	if w.sc == scopeCell {
		tag = cellTag
	}
	c, err := w.ensure(tag)
	if err != nil {
		return err
	}
	e, err := w.h.EnsureIn(c, docxedit.W(model.Side(w.bag, side)))
	if err != nil {
		return err
	}
	return setAttrs(w.h, e, kv)
}

// attrs ensures the property tag and sets its attributes.
func (w cssWriter) attrs(tag string, kv ...string) error {
	if w.h == nil {
		return nil
	}
	e, err := w.ensure(tag)
	if err != nil {
		return err
	}
	return setAttrs(w.h, e, kv)
}

// ensure returns the property tag, created where it belongs (nil
// without a handle).
func (w cssWriter) ensure(tag string) (*tree.Node, error) {
	if w.h == nil {
		return nil, nil
	}
	if w.sc == scopeRow {
		return ensureRow(w.h, w.bag, tag)
	}
	return w.h.EnsureIn(w.bag, docxedit.W(tag))
}

// setAttrs sets attribute pairs kv on element e, returning the first error.
func setAttrs(h *core.Handle, e *tree.Node, kv []string) error {
	for i := 0; i+1 < len(kv); i += 2 {
		if err := h.SetNodeAttr(e, wq(e, kv[i]), kv[i+1]); err != nil {
			return err
		}
	}
	return nil
}

// RowPropertyOrder is the order Word writes row properties in: CT_TrPrBase
// is a repeated choice, which fixes no order (the table operations write
// them in the same order).
var RowPropertyOrder = []string{
	"cnfStyle", "divId", "gridBefore", "gridAfter", "wBefore", "wAfter", "cantSplit", "trHeight",
	"tblHeader", "tblCellSpacing", "jc", "hidden", "ins", "del", "trPrChange",
}

// ensureRow returns w:trPr's child w:tag, placing a new one before the
// first child RowPropertyOrder puts after it.
func ensureRow(h *core.Handle, trPr *tree.Node, tag string) (*tree.Node, error) {
	rank := slices.Index(RowPropertyOrder, tag)
	var before *tree.Node
	for _, c := range trPr.Elements() {
		if c.Local() == tag {
			return c, nil
		}
		if before == nil && slices.Index(RowPropertyOrder, c.Local()) > rank {
			before = c
		}
	}
	e, err := parseOne(h, trPr, `<w:`+tag+`/>`)
	if err != nil {
		return nil, err
	}
	return e, h.PlaceAt(trPr, e, before)
}

// zero spells a zero margin one way ("0" or "0pt").
func zero(v string) string {
	if v == "0pt" {
		return "0"
	}
	return v
}

// number parses a finite, non-negative decimal.
func number(s string) (float64, bool) {
	f, err := strconv.ParseFloat(s, 64)
	if err != nil || math.IsNaN(f) || math.IsInf(f, 0) || f < 0 {
		return 0, false
	}
	return f, true
}

// cssPoints reads a CSS length in pt or px (0.75 points), or a bare 0,
// as points.
func cssPoints(v string) (float64, bool) {
	if v == "0" {
		return 0, true
	}
	if s, ok := strings.CutSuffix(v, "px"); ok {
		f, ok := number(s)
		return f * 0.75, ok
	}
	s, ok := strings.CutSuffix(v, "pt")
	if !ok {
		return 0, false
	}
	return number(s)
}

// points converts a length to whole twips.
func points(name, v string) (int64, error) {
	f, ok := cssPoints(v)
	if !ok || f*20 > math.MaxInt32 {
		return 0, styleErr("%s must be a length in pt or px (for example 12pt), not %s", name, v)
	}
	return int64(math.Round(f * 20)), nil
}

// hexColor reads #RRGGBB, #RGB or RRGGBB as RRGGBB.
func hexColor(v string) (string, bool) {
	hex, ok := strings.CutPrefix(v, "#")
	if !ok && len(hex) != 6 || strings.Trim(hex, "0123456789abcdefABCDEF") != "" {
		return "", false
	}
	if len(hex) == 3 {
		hex = string([]byte{hex[0], hex[0], hex[1], hex[1], hex[2], hex[2]})
	}
	return strings.ToUpper(hex), len(hex) == 6
}

// borderStyles maps the border styles read writes to w:val.
var borderStyles = map[string]string{"none": "nil", "solid": "single", "double": "double", "dotted": "dotted", "dashed": "dashed"}

// border reads a border's width, style and color, in any order, as the
// attributes table.format and cell.format write: w:val, w:color and w:sz
// (eighths of a point). Without a color it is the automatic one
// (currentColor); none or 0 alone is no border.
func border(name, v string) ([]string, error) {
	form := func(why string) ([]string, error) {
		return nil, styleErr("%s must be <width>pt <style> <color> (for example 0.5pt solid #000000), the style none, solid, double, dotted or dashed and the color #RRGGBB or currentColor: %s", name, why)
	}
	width, val, color := -1.0, "", ""
	parts := strings.Fields(v)
	for _, p := range parts {
		hex, isColor := hexColor(p)
		if ascii.EqualFold(p, "currentColor") {
			hex, isColor = "auto", true
		}
		style, isStyle := borderStyles[ascii.Lower(p)]
		pt, isWidth := cssPoints(p)
		switch {
		case isColor && color == "":
			color = hex
		case isStyle && val == "":
			val = style
		case isWidth && width < 0 && pt <= 1000:
			width = pt
		default:
			return form(p + " does not fit")
		}
	}
	if val == "" && width == 0 && len(parts) == 1 {
		val, width = "nil", -1
	}
	switch {
	case val == "":
		return form("it has no style")
	case width < 0 && val != "nil":
		return form("it has no width")
	}
	kv := []string{"val", val}
	if color == "" && val != "nil" {
		color = "auto"
	}
	if color != "" {
		kv = append(kv, "color", color)
	}
	if width >= 0 {
		// w:sz is in eighths of a point, which read shows as they are.
		sz := math.Round(width * 8)
		if math.Abs(width*8-sz) > 1e-9 {
			return nil, styleErr("%s width must be 0.25 to 12 points in quarter points, not %s", name, strings.Join(parts, " "))
		}
		kv = append(kv, "sz", strconv.Itoa(int(sz)))
	}
	return kv, nil
}
