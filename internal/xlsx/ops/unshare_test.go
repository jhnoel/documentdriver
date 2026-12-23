package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// sharedColumn is a shared formula at A1:A3 over column B.
const sharedColumn = `<row r="1"><c r="A1"><f t="shared" ref="A1:A3" si="0">B1+1</f><v>1</v></c></row>` +
	`<row r="2"><c r="A2"><f t="shared" si="0"/><v>1</v></c></row>` +
	`<row r="3"><c r="A3"><f t="shared" si="0"/><v>1</v></c></row>`

// TestUnshareTakesCurrentMaster: the members of a shared formula are
// written out from the text its master has when it is overwritten, after
// the operations before it.
func TestUnshareTakesCurrentMaster(t *testing.T) {
	b := book(strings.ReplaceAll(sharedColumn, "B1+1", "Old!B1+1"))
	b.Sheets = append(b.Sheets, b.Sheets[0])
	b.Sheets[1].Name, b.Sheets[1].Rows = "Old", ""
	r := runOps(t, b,
		&ops.SheetRename{At: ops.AtSheet("sheet:Old"), Name: "New"},
		&ops.RangeClear{At: ops.AtRange("Budget!A1")}).ok()
	x := r.sheet(1)
	for _, want := range []string{"<f>New!B2+1</f>", "<f>New!B3+1</f>"} {
		if !strings.Contains(x, want) {
			t.Errorf("no %s in %s", want, x)
		}
	}
}

// TestUnshareFormerMaster: clearing a cell that an earlier operation gave
// a value leaves the formulas inside its former shared range alone.
func TestUnshareFormerMaster(t *testing.T) {
	const inner = `<c r="B2"><f t="shared" si="0"/><v>2</v></c>`
	rows := `<row r="1"><c r="A1"><f t="shared" ref="A1:B2" si="1">X1+1</f><v>1</v></c><c r="B1"><f t="shared" ref="B1:B2" si="0">Y1*2</f><v>2</v></c></row>` +
		`<row r="2"><c r="A2"><f t="shared" si="1"/><v>1</v></c>` + inner + `</row>`
	r := runOps(t, book(rows),
		&ops.CellSet{At: ops.AtCell("Budget!A1"), Value: ops.Num(5)},
		&ops.RangeClear{At: ops.AtRange("Budget!A1")}).ok()
	x := r.sheet(1)
	if !strings.Contains(x, inner) || !strings.Contains(x, "<f>X2+1</f>") {
		t.Error(x)
	}
}
