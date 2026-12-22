package shift

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestDeletedArrayAnchor: a delete that takes the first cell of an array
// formula or data table and leaves others is refused; one that takes the
// whole range removes it.
func TestDeletedArrayAnchor(t *testing.T) {
	own := formula.Sheets{Own: "Budget", Order: []string{"Budget"}}
	const rows = `<sheetData><row r="3"><c r="A3"><f t="array" ref="A3:B4">D1:E2*2</f><v>2</v></c><c r="B3"><v>4</v></c></row>` +
		`<row r="4"><c r="A4"><v>6</v></c><c r="B4"><v>8</v></c></row></sheetData>`
	const table = `<sheetData><row r="3"><c r="A3"><f t="dataTable" ref="A3:B4" dt2D="1" dtr="1" r1="D1" r2="D2"/><v>2</v></c></row></sheetData>`
	del := func(kind formula.EditKind, count int) formula.Edit {
		e := formula.Edit{Sheet: "Budget", Kind: kind, At: 3, Count: count}
		if kind == formula.DeleteCols {
			e.At = 1
		}
		return e
	}
	for _, c := range []struct {
		src       string
		e         formula.Edit
		construct string
	}{
		{rows, del(formula.DeleteRows, 1), "a multi-cell array formula at Budget!A3:B4"},
		{rows, del(formula.DeleteCols, 1), "a multi-cell array formula at Budget!A3:B4"},
		{table, del(formula.DeleteRows, 1), "a data table at Budget!A3:B4"},
		{table, del(formula.DeleteCols, 1), "a data table at Budget!A3:B4"},
		{rows, del(formula.DeleteRows, 2), ""},
		{rows, del(formula.DeleteCols, 2), ""},
	} {
		_, _, err := SheetData(c.src, own, c.e)
		var r *Refused
		if c.construct == "" && err != nil || c.construct != "" && (!errors.As(err, &r) || r.Construct != c.construct) {
			t.Errorf("%+v: %v, want %q", c.e, err, c.construct)
		}
	}
}
