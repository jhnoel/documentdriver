package shift

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestElementOneCellMerge: a merge of one cell (stored as Excel's
// readers and excelize write it, <mergeCell ref="A6"/> or with an end
// tag) is a stored value read shows (ruling R4), so a shift keeps it and
// moves it like any other merge; it goes only when the shift deletes its
// cell. A merge a delete cuts down to one cell still goes, as before.
func TestElementOneCellMerge(t *testing.T) {
	rows := func(k formula.EditKind, at, n int) formula.Edit {
		return formula.Edit{Sheet: "Budget", Kind: k, At: at, Count: n}
	}
	const endTag = `<mergeCells><mergeCell ref="A6"></mergeCell></mergeCells>`
	for _, tc := range []struct {
		name, in, want string
		e              formula.Edit
	}{
		{"insert above moves it down", endTag, `<mergeCells><mergeCell ref="A7"></mergeCell></mergeCells>`, rows(formula.InsertRows, 2, 1)},
		{"insert below keeps it", endTag, endTag, rows(formula.InsertRows, 8, 1)},
		{"delete above moves it up", endTag, `<mergeCells><mergeCell ref="A5"></mergeCell></mergeCells>`, rows(formula.DeleteRows, 2, 1)},
		{"delete of three above", `<mergeCells count="1"><mergeCell ref="C6"/></mergeCells>`, `<mergeCells count="1"><mergeCell ref="C3"/></mergeCells>`, rows(formula.DeleteRows, 2, 3)},
		{"delete below keeps it", endTag, endTag, rows(formula.DeleteRows, 7, 1)},
		{"delete of its row removes it", endTag, ``, rows(formula.DeleteRows, 6, 1)},
		{"delete of its row keeps the others", `<mergeCells count="2"><mergeCell ref="A6"/><mergeCell ref="B9"/></mergeCells>`,
			`<mergeCells count="1"><mergeCell ref="B8"/></mergeCells>`, rows(formula.DeleteRows, 6, 1)},
		{"stored as a range of one cell", `<mergeCells count="1"><mergeCell ref="A6:A6"/></mergeCells>`, `<mergeCells count="1"><mergeCell ref="A4:A4"/></mergeCells>`, rows(formula.DeleteRows, 1, 2)},
		{"column insert before moves it right", endTag, `<mergeCells><mergeCell ref="B6"></mergeCell></mergeCells>`, rows(formula.InsertCols, 1, 1)},
		{"column insert after keeps it", endTag, endTag, rows(formula.InsertCols, 2, 1)},
		{"column delete before moves it left", `<mergeCells count="1"><mergeCell ref="D6"/></mergeCells>`, `<mergeCells count="1"><mergeCell ref="B6"/></mergeCells>`, rows(formula.DeleteCols, 1, 2)},
		{"column delete of its column removes it", endTag, ``, rows(formula.DeleteCols, 1, 1)},
		{"column delete after keeps it", endTag, endTag, rows(formula.DeleteCols, 2, 1)},
		{"a merge cut to one cell still goes", `<mergeCells count="1"><mergeCell ref="A5:A6"/></mergeCells>`, ``, rows(formula.DeleteRows, 6, 1)},
	} {
		t.Run(tc.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				got, _, err := Element("mergeCells", tc.in, own, tc.e)
				if err != nil || got != tc.want {
					t.Errorf("Element:\n got  %s %v\n want %s", got, err, tc.want)
				}
			})
		})
	}
}
