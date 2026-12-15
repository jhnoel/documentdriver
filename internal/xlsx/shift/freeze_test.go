package shift

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestElementFrozenPane: a frozen pane's topLeftCell is where its lower
// pane is scrolled, not a reference (docs/design.md, sheet.set: freeze
// is derived from sheetView@topLeftCell plus the splits), so a shift
// before, inside or after the frozen rows or columns leaves it, as it
// leaves sheetView@topLeftCell: the lower pane never starts inside the
// frozen area (hunt 6 #4: row.delete 1:1 under freeze B2 gave B1, an
// insert before row 1 gave B5). A pane that is only split stays too
// (TestElementSplitPane).
func TestElementFrozenPane(t *testing.T) {
	const b2 = `<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/>` +
		`<selection pane="bottomRight" activeCell="C3" sqref="C3"/></sheetView></sheetViews>`
	const scrolled = `<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A173" activePane="bottomLeft" state="frozenSplit"/></sheetView></sheetViews>`
	edit := func(kind formula.EditKind, at, count int) formula.Edit {
		return formula.Edit{Sheet: "Budget", Kind: kind, At: at, Count: count}
	}
	sel := func(cell string) string {
		return `<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/>` +
			`<selection pane="bottomRight" activeCell="` + cell + `" sqref="` + cell + `"/></sheetView></sheetViews>`
	}
	for _, tc := range []struct {
		name, in, want string
		e              formula.Edit
	}{
		{"row delete inside the split", b2, sel("C2"), edit(formula.DeleteRows, 1, 1)},
		{"row insert before the split", b2, sel("C6"), edit(formula.InsertRows, 1, 3)},
		{"row insert at the split", b2, sel("C4"), edit(formula.InsertRows, 2, 1)},
		{"row delete after the split", b2, sel("C2"), edit(formula.DeleteRows, 2, 1)},
		{"row insert after the selection", b2, b2, edit(formula.InsertRows, 9, 1)},
		{"column delete inside the split", b2, sel("B3"), edit(formula.DeleteCols, 1, 1)},
		{"column insert before the split", b2, sel("E3"), edit(formula.InsertCols, 1, 2)},
		{"column delete after the split", b2, sel("B3"), edit(formula.DeleteCols, 2, 1)},
		{"a scrolled frozenSplit pane, rows deleted above it", scrolled, scrolled, edit(formula.DeleteRows, 1, 10)},
		// Ruling C11: a split pane's topLeftCell is a scroll position too
		// and stays (this row asserted it moved, to A4).
		{"a split pane stays", `<sheetViews><sheetView workbookViewId="0"><pane ySplit="2000" topLeftCell="A3"/></sheetView></sheetViews>`,
			`<sheetViews><sheetView workbookViewId="0"><pane ySplit="2000" topLeftCell="A3"/></sheetView></sheetViews>`, edit(formula.InsertRows, 1, 1)},
	} {
		t.Run(tc.name, func(t *testing.T) {
			got, _, err := Element("sheetViews", tc.in, own, tc.e)
			if err != nil || got != tc.want {
				t.Errorf("Element:\n got  %s %v\n want %s", got, err, tc.want)
			}
		})
	}
}

// TestElementSplitPane (ruling C11): a view's topLeftCell never shifts,
// a pane's in any state included (ECMA-376 Part 1 §18.3.1.66: the top
// left visible cell of the bottom right pane, a scroll position): a
// split pane, with state="split" or no state, keeps topLeftCell C10
// and its bytes under a row insert, a row delete and a column insert.
func TestElementSplitPane(t *testing.T) {
	for _, pane := range []string{
		`<pane xSplit="2000" ySplit="1500" topLeftCell="C10" activePane="bottomRight" state="split"/>`,
		`<pane xSplit="2000" ySplit="1500" topLeftCell="C10" activePane="bottomRight"/>`,
	} {
		in := `<sheetViews><sheetView workbookViewId="0">` + pane + `</sheetView></sheetViews>`
		for _, e := range []formula.Edit{
			{Sheet: "Budget", Kind: formula.InsertRows, At: 1, Count: 3},
			{Sheet: "Budget", Kind: formula.DeleteRows, At: 1, Count: 1},
			{Sheet: "Budget", Kind: formula.InsertCols, At: 1, Count: 1},
		} {
			got, _, err := Element("sheetViews", in, own, e)
			if err != nil || got != in {
				t.Errorf("%s under %+v:\n got  %s %v\n want %s", pane, e, got, err, in)
			}
		}
	}
}
