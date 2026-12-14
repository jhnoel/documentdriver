package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// G8: range.format (needs K6, K11) (designer rows; frozen).

func TestRangeFormat(t *testing.T) {
	xlsxtest.Skip(t, func() {
		r := runOps(t, book(`<row r="1"><c r="A1"><v>1</v></c></row>`),
			&ops.RangeFormat{At: ops.AtRange("Budget!A1:B1"), Bold: ops.Ptr(true), NumberFormat: ops.Ptr("0.00")},
			&ops.RangeFormat{At: ops.AtRange("Budget!B1"), Bold: ops.Ptr(true), NumberFormat: ops.Ptr("0.00")}).ok()
		x := r.sheet(1)
		if !strings.Contains(x, `<c r="A1" s="5"><v>1</v></c>`) || !strings.Contains(x, `<c r="B1" s="5"/>`) {
			t.Errorf("sheet: %s", x)
		}
		st := r.part("/xl/styles.xml")
		if !strings.Contains(st, `<cellXfs count="6">`) || !strings.Contains(st, `<b/>`) {
			t.Errorf("styles: %s", st)
		}
		if r.ws.RecalcRequested() {
			t.Error("a format change asked for recalculation")
		}
	})
}

// TestRangeFormatBorderKeepsFormulas: a border over formula cells
// restyles them and keeps the formula and its cached value (a format
// changes no value).
func TestRangeFormatBorderKeepsFormulas(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: `<row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1*2</f><v>4</v></c></row>`}}}
		r := runOps(t, b, &ops.RangeFormat{At: ops.AtRange("S!A1:B1"), Border: ops.Ptr("double")}).ok()
		if s := r.sheet(1); !strings.Contains(s, `<c r="B1" s="1"><f>A1*2</f><v>4</v></c>`) {
			t.Errorf("sheet: %s", s)
		}
		if st := r.part("xl/styles.xml"); !strings.Contains(st, `<left style="double"><color indexed="64"/></left>`) || !strings.Contains(st, `applyBorder="1"`) {
			t.Errorf("styles: %s", st)
		}
		if r.ws.RecalcRequested() {
			t.Error("a border asked for recalculation")
		}
	})
}
