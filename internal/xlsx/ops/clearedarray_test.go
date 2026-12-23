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

// TestClearedArrayFreesItsCellsForATable: a table may take the cells of an
// array formula the plan has cleared; before that they refuse it.
func TestClearedArrayFreesItsCellsForATable(t *testing.T) {
	b := book(`<row r="1"><c r="A1"><f t="array" ref="A1:B3">D1:E3</f><v>1</v></c><c r="B1"><v>1</v></c></row>` +
		`<row r="2"><c r="A2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row>`)
	at := ops.AtRange("Budget!A1:B3")
	add := &ops.TableAdd{At: at, Name: "Costs"}
	runOps(t, b, add).refused(0, cli.CodeOperationFailed, "at")
	r := runOps(t, b,
		&ops.RangeClear{At: at},
		&ops.RangeSet{At: at, Values: ops.Grid{{ops.Str("Item"), ops.Str("Cost")}, {ops.Num(1), ops.Num(2)}, {ops.Num(3), ops.Num(4)}}},
		add).ok()
	if x := r.sheet(1); strings.Contains(x, `t="array"`) || !strings.Contains(x, `<tableParts count="1">`) {
		t.Error(x)
	}
}
