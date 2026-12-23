package build

import (
	"slices"
	"strings"
)

// refusedProperty refuses CSS property name in the style of a table, row
// or cell that does not store it, naming the element, property or
// operation that does what it asks.
func refusedProperty(name string, sc scope) error {
	return styleErr("%s is not stored on a table%s: %s", name, [...]string{"", " row", " cell"}[sc], propertyInstead(name, sc))
}

// propertyInstead says what to write for property name, which the style
// of an element of scope sc does not take.
func propertyInstead(name string, sc scope) string {
	switch {
	case name == "background" && sc != scopeRow:
		return "write background-color:#RRGGBB"
	case name == "background" || name == "background-color":
		return "write background-color on each <td> or <th> (cell.format fill)"
	case name == "border" || borderPart(name):
		switch sc {
		case scopeRow:
			return "write border on each <td> or <th> (cell.format borders)"
		case scopeCell:
			return "write border or border-top, -right, -bottom, -left as 0.5pt solid #000000 (cell.format borders)"
		}
		return "write border or border-top, -right, -bottom, -left as 0.5pt solid #000000 (table.format borders)"
	case name == "border-collapse" || name == "border-spacing":
		return "write it on the <table> (table.format cell_spacing)"
	case strings.HasPrefix(name, "padding"):
		if sc == scopeRow {
			return "write padding on each <td> or <th> (cell.format padding)"
		}
		return "write padding or padding-top, -right, -bottom, -left"
	case name == "min-width" || name == "max-width" || name == "width":
		if sc == scopeRow {
			return "write width on the <table> (table.format width) or on each <td> or <th> (cell.format width)"
		}
		return "write width"
	case name == "min-height" || name == "max-height" || name == "height":
		return "write height on the <tr> (row.format height)"
	case name == "break-inside" || name == "page-break-inside":
		return "write break-inside:avoid on the <tr> (row.format allow_split)"
	case name == "table-layout":
		return "write it on the <table> (table.format layout)"
	case name == "vertical-align":
		return "write it on each <td> or <th> (cell.format vertical_alignment)"
	case name == "text-align":
		return "write it on each <td> or <th> (paragraph.format alignment)"
	case name == "margin-top" || name == "margin-bottom":
		return "write it on a paragraph (paragraph.format)"
	case strings.HasPrefix(name, "margin") && sc == scopeCell:
		return "write padding (cell.format padding)"
	case strings.HasPrefix(name, "margin"):
		return "write margin-left and margin-right on the <table>: auto auto (center), auto 0 (right) or 0 auto (left) (table.format alignment)"
	case name == "line-height" || name == "text-indent":
		return "write it on the cell's <p> (paragraph.format)"
	case name == "color" || strings.HasPrefix(name, "font") || strings.HasPrefix(name, "text-decoration"):
		return "write it on the cell's <p> or on a <span> around the text (text.format)"
	}
	return "no table, row or cell operation does it; leave it out"
}

// borderPart reports whether CSS property name is a side of the border or
// a part of one or all of its sides (border-width, border-top-color).
func borderPart(name string) bool {
	rest, ok := strings.CutPrefix(name, "border-")
	if !ok {
		return false
	}
	side, part, two := strings.Cut(rest, "-")
	parts := []string{"width", "style", "color"}
	if !two {
		return slices.Contains(sides[:], side) || slices.Contains(parts, side)
	}
	return slices.Contains(sides[:], side) && slices.Contains(parts, part)
}
