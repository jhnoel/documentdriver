package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/xlsx/numfmt"
)

// range.format's rules (designer-owned).
var rangeFormatRules = []Rule{
	rule("give at least one format field", "",
		func(o *RangeFormat) bool {
			return o.NumberFormat == nil && o.Bold == nil && o.Italic == nil && o.Underline == nil &&
				o.Color == nil && o.Fill == nil && o.Align == nil && o.Valign == nil && o.Wrap == nil && o.Border == nil
		},
		`{"op":"range.format","at":"Budget!A1"}`),
	rule("number_format must be 1 to 255 characters", "number_format",
		func(o *RangeFormat) bool {
			return o.NumberFormat != nil && (*o.NumberFormat == "" || len(*o.NumberFormat) > 255)
		},
		`{"op":"range.format","at":"Budget!A1","number_format":""}`),
	rule("number_format must be an Excel format code: quotes and [ ] groups closed, a character after each \\, _ and *, at most four sections separated by ;", "number_format",
		func(o *RangeFormat) bool {
			return o.NumberFormat != nil && *o.NumberFormat != "" && numfmt.Check(*o.NumberFormat) != nil
		},
		`{"op":"range.format","at":"Budget!A1","number_format":"[Red"}`),
	rule("color must be six hex digits, RRGGBB", "color",
		func(o *RangeFormat) bool { return o.Color != nil && !isRGB(*o.Color) },
		`{"op":"range.format","at":"Budget!A1","color":"red"}`),
	rule("fill must be six hex digits, RRGGBB", "fill",
		func(o *RangeFormat) bool { return o.Fill != nil && !isRGB(*o.Fill) },
		`{"op":"range.format","at":"Budget!A1","fill":"red"}`),
	rule("align must be general, left, center, right, fill, justify, centerContinuous or distributed", "align",
		func(o *RangeFormat) bool { return o.Align != nil && !oneOf(*o.Align, alignValues) },
		`{"op":"range.format","at":"Budget!A1","align":"middle"}`),
	rule("valign must be top, center, bottom, justify or distributed", "valign",
		func(o *RangeFormat) bool { return o.Valign != nil && !oneOf(*o.Valign, valignValues) },
		`{"op":"range.format","at":"Budget!A1","valign":"middle"}`),
	rule("border must be an Excel line style: "+strings.Join(schema.Enum("x:ST_BorderStyle"), ", "), "border",
		func(o *RangeFormat) bool {
			return o.Border != nil && !oneOf(*o.Border, schema.Enum("x:ST_BorderStyle"))
		},
		`{"op":"range.format","at":"Budget!A1","border":"solid"}`),
	rule("border_color must be six hex digits, RRGGBB, and comes with a border other than none", "border_color",
		func(o *RangeFormat) bool {
			return o.BorderColor != nil && (!isRGB(*o.BorderColor) || o.Border == nil || *o.Border == "none")
		},
		`{"op":"range.format","at":"Budget!A1","bold":true,"border_color":"FF0000"}`),
}

// The alignment values: ST_HorizontalAlignment and ST_VerticalAlignment
// (checked against schema.Enum by TestAlignValues).
var (
	alignValues  = []string{"general", "left", "center", "right", "fill", "justify", "centerContinuous", "distributed"}
	valignValues = []string{"top", "center", "bottom", "justify", "distributed"}
)

// oneOf reports whether s equals any value in vs.
func oneOf(s string, vs []string) bool {
	for _, v := range vs {
		if s == v {
			return true
		}
	}
	return false
}

// rgb is the RRGGBB of a colour that may start with #, nil for nil.
func rgb(color *string) *string {
	if color == nil {
		return nil
	}
	hex := strings.TrimPrefix(*color, "#")
	return &hex
}

// isRGB reports whether s is six hex digits, an RRGGBB color, or those
// after a #, which rgb leaves out.
func isRGB(s string) bool {
	s = strings.TrimPrefix(s, "#")
	if len(s) != 6 {
		return false
	}
	for i := 0; i < 6; i++ {
		c := s[i]
		if (c < '0' || c > '9') && (c < 'A' || c > 'F') && (c < 'a' || c > 'f') {
			return false
		}
	}
	return true
}
