package ops

import "strings"

// isColor reports whether c is a colour: #RRGGBB, or the same six hex
// digits in either case with or without the #, which can only mean it.
func isColor(c string) bool { return hexDigits(strings.TrimPrefix(c, "#"), 6) }

// standardColor rewrites an optional colour in the form results show,
// #RRGGBB in upper case.
func standardColor(c *string) {
	if c != nil && isColor(*c) {
		*c = "#" + strings.ToUpper(strings.TrimPrefix(*c, "#"))
	}
}

// standardBorders rewrites the colours of borders in the standard form.
func standardBorders(b *TableBorders) {
	if b == nil {
		return
	}
	for _, s := range borderSides {
		if one := s.border(b); one != nil {
			standardColor(one.Color)
		}
	}
}

// normalizeFormatText rewrites text.format's colour in the standard form.
func normalizeFormatText(s Spec) {
	if f, ok := s.(*FormatText); ok {
		standardColor(f.Color)
	}
}

// normalizeFormatTable rewrites table.format's colours in the standard
// form.
func normalizeFormatTable(s Spec) {
	if f, ok := s.(*FormatTable); ok {
		standardBorders(f.Format.Borders)
	}
}

// normalizeFormatCell rewrites cell.format's colours in the standard form.
func normalizeFormatCell(s Spec) {
	if f, ok := s.(*FormatCell); ok {
		standardBorders(f.Format.Borders)
		standardColor(f.Format.Fill)
	}
}

// normalizeSetList takes the # off a level's marker_color, whose standard
// form has none.
func normalizeSetList(s Spec) {
	l, ok := s.(*SetList)
	if !ok || l.Levels == nil {
		return
	}
	for i := range *l.Levels {
		if c := (*l.Levels)[i].MarkerColor; c != nil {
			*c = strings.TrimPrefix(*c, "#")
		}
	}
}
