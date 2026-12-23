package ops

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The cols kernel (chunk K11): pure over a <cols> element's bytes.

// SetColumns returns cols (the sheet's <cols> element as Sheet.Element
// gives it, "" for none, prefix the sheet's) with columns from..to
// given width (customWidth="1"), hidden (hidden="1"; false removes it)
// and/or style (col@style, a cellXfs index: range.format on whole
// columns; 0 removes it), each nil to leave alone: col runs covering the range are split at its ends so the
// range has runs of its own; attributes of the parts outside are kept;
// a column with no run gets one (min, max, and width when given, else
// the sheet default width 8.43 is not invented: a hidden-only run
// without width carries no width). Runs stay sorted and disjoint and
// adjacent identical runs are not merged (bytes elsewhere stay). A run
// that already has the values (colHolds) is kept whole, not split, and a
// column with no run gets none when the values are what a column
// without one has (no width, shown, style 0): when nothing changes, cols
// is returned as it was ("" stays "").
// Errors: from > to, a run that does not parse.
func SetColumns(cols, prefix string, from, to int, width *float64, hidden *bool, style *int) (string, error) {
	if from > to {
		return "", fmt.Errorf("invalid column range")
	}
	orig, changed := cols, false
	bare := width == nil && (hidden == nil || !*hidden) && (style == nil || *style == 0)
	if cols == "" {
		cols = "<" + prefix + "cols></" + prefix + "cols>"
	}
	root, runs, err := sheet.ColRuns(cols)
	if err != nil {
		return "", err
	}
	if root.Kind == xmlscan.EmptyTag {
		var out strings.Builder
		out.WriteString(cols[:root.End-2])
		if bare {
			return orig, nil
		}
		out.WriteString(">")
		tag, e := newCol(prefix, from, to, width, hidden, style)
		if e != nil {
			return "", e
		}
		out.WriteString(tag)
		out.WriteString("</" + prefix + "cols>")
		return out.String(), nil
	}
	contentEnd, _, err := xmlscan.ElementEnd(cols, root)
	if err != nil {
		return "", err
	}
	var out strings.Builder
	out.WriteString(cols[:root.End])
	next := from
	prevEnd := root.End
	for _, run := range runs {
		out.WriteString(cols[prevEnd:run.Start])
		if next <= to && next < run.Min {
			stop := run.Min - 1
			if stop > to {
				stop = to
			}
			if !bare {
				tag, e := newCol(prefix, next, stop, width, hidden, style)
				if e != nil {
					return "", e
				}
				out.WriteString(tag)
				changed = true
			}
			next = stop + 1
		}
		switch {
		case run.Max < from || run.Min > to:
			out.WriteString(cols[run.Start:run.End])
		case colHolds(cols, run.Tag, width, hidden, style):
			out.WriteString(cols[run.Start:run.End])
			if hi := min(run.Max, to); hi >= next {
				next = hi + 1
			}
		default:
			changed = true
			if run.Min < from {
				tag, e := xmlscan.EditTag(cols, run.Tag, xmlscan.AttrEdit{Name: "max", Value: strconv.Itoa(from - 1)})
				if e != nil {
					return "", e
				}
				out.WriteString(tag)
				out.WriteString(cols[run.Tag.End:run.End])
			}
			lo := run.Min
			if lo < from {
				lo = from
			}
			hi := run.Max
			if hi > to {
				hi = to
			}
			var edits []xmlscan.AttrEdit
			if lo != run.Min {
				edits = append(edits, xmlscan.AttrEdit{Name: "min", Value: strconv.Itoa(lo)})
			}
			if hi != run.Max {
				edits = append(edits, xmlscan.AttrEdit{Name: "max", Value: strconv.Itoa(hi)})
			}
			edits = append(edits, colAttrEdits(width, hidden, style)...)
			tag, e := xmlscan.EditTag(cols, run.Tag, edits...)
			if e != nil {
				return "", e
			}
			out.WriteString(tag)
			out.WriteString(cols[run.Tag.End:run.End])
			if hi >= next {
				next = hi + 1
			}
			if run.Max > to {
				tag, e := xmlscan.EditTag(cols, run.Tag, xmlscan.AttrEdit{Name: "min", Value: strconv.Itoa(to + 1)})
				if e != nil {
					return "", e
				}
				out.WriteString(tag)
				out.WriteString(cols[run.Tag.End:run.End])
			}
		}
		prevEnd = run.End
	}
	out.WriteString(cols[prevEnd:contentEnd])
	if next <= to && !bare {
		tag, e := newCol(prefix, next, to, width, hidden, style)
		if e != nil {
			return "", e
		}
		out.WriteString(tag)
		changed = true
	}
	if !changed {
		return orig, nil
	}
	out.WriteString(cols[contentEnd:])
	return out.String(), nil
}

// colHolds reports whether the col start tag t of cols already has the
// values SetColumns would give it (each nil one is not asked): width
// equal as a number with customWidth true, hidden as hidden says it
// (absent is shown), style equal (absent is 0). An attribute that does
// not parse does not hold.
func colHolds(cols string, t xmlscan.Token, w *float64, h *bool, s *int) bool {
	val := func(name string) (string, bool) {
		a, ok := xmlscan.FindAttr(cols, t, name)
		if !ok {
			return "", false
		}
		return a.Value(cols), true
	}
	if w != nil {
		v, ok := val("width")
		c, _ := val("customWidth")
		f, err := strconv.ParseFloat(v, 64)
		if !ok || err != nil || f != *w || !sml.IsTrue(c) {
			return false
		}
	}
	if h != nil {
		v, _ := val("hidden")
		if sml.IsTrue(v) != *h {
			return false
		}
	}
	if s != nil {
		n := 0
		if v, ok := val("style"); ok {
			var err error
			if n, err = strconv.Atoi(v); err != nil {
				return false
			}
		}
		if n != *s {
			return false
		}
	}
	return true
}

// colAttrEdits returns the edits for width (and customWidth), hidden
// and style in the fixed order min, max, width, customWidth, hidden,
// style, removing a nil-guarded hidden and style when their value
// removes them. It is the attribute half of SetColumns.
func colAttrEdits(w *float64, h *bool, s *int) []xmlscan.AttrEdit {
	var edits []xmlscan.AttrEdit
	if w != nil {
		edits = append(edits, xmlscan.AttrEdit{Name: "width", Value: strconv.FormatFloat(*w, 'f', -1, 64)})
		edits = append(edits, xmlscan.AttrEdit{Name: "customWidth", Value: "1"})
	}
	if h != nil {
		if *h {
			edits = append(edits, xmlscan.AttrEdit{Name: "hidden", Value: "1"})
		} else {
			edits = append(edits, xmlscan.AttrEdit{Name: "hidden", Remove: true})
		}
	}
	if s != nil {
		if *s != 0 {
			edits = append(edits, xmlscan.AttrEdit{Name: "style", Value: strconv.Itoa(*s)})
		} else {
			edits = append(edits, xmlscan.AttrEdit{Name: "style", Remove: true})
		}
	}
	return edits
}

// colsRefusal is the refusal for SetColumns's error err on sheet s: its
// col runs do not parse, are out of order or overlap, as the input has
// them.
func colsRefusal(s *edit.Sheet, err error) error {
	return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " cannot be edited safely", Detail: err.Error()}
}

// newCol returns a <col/> tag for columns a..b with the given format,
// as xmlscan.EditTag on a bare <col/> of the sheet's prefix; new
// attributes appear in the fixed order min, max, width, customWidth,
// hidden, style.
func newCol(prefix string, a, b int, w *float64, h *bool, s *int) (string, error) {
	src := "<" + prefix + "col/>"
	t, err := xmlscan.Next(src, 0)
	if err != nil {
		return "", err
	}
	edits := []xmlscan.AttrEdit{
		{Name: "min", Value: strconv.Itoa(a)},
		{Name: "max", Value: strconv.Itoa(b)},
	}
	edits = append(edits, colAttrEdits(w, h, s)...)
	return xmlscan.EditTag(src, t, edits...)
}
