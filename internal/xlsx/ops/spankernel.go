package ops

import (
	"errors"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The 3-D span kernel (sheet.reorder): pure.

// SpanMoved reports whether formula text has a 3-D reference
// ("Jan:Mar!B2") whose span covers other sheets in order after than in
// before (each the workbook's sheet names in tab order): a sheet moved
// into, out of or across the span changes what it refers to, so its
// cached value is stale. A span naming a sheet not in the workbook, and
// one into another workbook, refers to nothing either way.
func SpanMoved(text string, before, after []string) bool {
	if !strings.Contains(text, ":") || !strings.Contains(text, "!") {
		return false
	}
	for _, t := range formula.Lex(text) {
		if t.Kind != formula.Ref {
			continue
		}
		p, _, ok := formula.SplitQualified(t.Text)
		if !ok || p.HasBook || !p.ThreeD() {
			continue
		}
		if !sameSpan(spanOf(p, before), spanOf(p, after)) {
			return true
		}
	}
	return false
}

// spanOf is the set of sheet names (case-folded) a span from p.First to
// p.Last covers in order, nil when an end is not in it.
func spanOf(p formula.Prefix, order []string) map[string]bool {
	a, b := -1, -1
	for i, n := range order {
		if casefold.Simple(n) == casefold.Simple(p.First) {
			a = i
		}
		if casefold.Simple(n) == casefold.Simple(p.Last) {
			b = i
		}
	}
	if a < 0 || b < 0 {
		return nil
	}
	if a > b {
		a, b = b, a
	}
	out := map[string]bool{}
	for _, n := range order[a : b+1] {
		out[casefold.Simple(n)] = true
	}
	return out
}

// sameSpan reports whether two spans cover the same sheets.
func sameSpan(x, y map[string]bool) bool {
	if len(x) != len(y) {
		return false
	}
	for k := range x {
		if !y[k] {
			return false
		}
	}
	return true
}

// SpanMovedInSheet reports whether any cell formula of worksheet src
// (its whole text) is SpanMoved. A byte prefilter for "!" skips a sheet
// with no qualified reference.
func SpanMovedInSheet(src string, before, after []string) (bool, error) {
	if !strings.Contains(src, "!") {
		return false, nil
	}
	moved := false
	_, err := sheet.Scan(src, sheet.ScanOptions{
		From: 1, To: formula.MaxRows,
		Row: func(row *sheet.Row) error {
			for _, cell := range row.Cells {
				if cell.F.Present && SpanMoved(cell.F.Text, before, after) {
					moved = true
					return sheet.ErrStopRows
				}
			}
			return nil
		},
	})
	if err != nil && !errors.Is(err, sheet.ErrStopRows) {
		return false, err
	}
	return moved, nil
}
