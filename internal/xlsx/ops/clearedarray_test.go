package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestClearedArrayFreesItsCells: once a plan has cleared an array
// formula, its cells take values and merges; before that they refuse.
func TestClearedArrayFreesItsCells(t *testing.T) {
	b := book(`<row r="1"><c r="A1"><f t="array" ref="A1:A3">B1:B3</f><v>1</v></c></row>` +
		`<row r="2"><c r="A2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row>`)
	set := &ops.CellSet{At: ops.AtCell("Budget!A2"), Value: ops.Num(7)}
	runOps(t, b, set).refused(0, cli.CodeOperationFailed, "at")
	r := runOps(t, b,
		&ops.RangeClear{At: ops.AtRange("Budget!A1:A3")},
		set,
		&ops.RangeSet{At: ops.AtRange("Budget!A3"), Values: ops.Grid{{ops.Num(8)}}},
		&ops.RangeClear{At: ops.AtRange("Budget!A3")},
		&ops.CellMerge{At: ops.AtRange("Budget!A1:B1")}).ok()
	if x := r.sheet(1); !strings.Contains(x, `<c r="A2"><v>7</v></c>`) || !strings.Contains(x, `<mergeCell ref="A1:B1"/>`) {
		t.Error(x)
	}
}
