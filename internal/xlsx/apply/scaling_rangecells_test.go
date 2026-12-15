package apply

import (
	"fmt"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The range ops write every cell of their range, so the edit layer's
// overlay holds one entry a cell (docs/design.md, xlsx: Write (P2),
// "Memory of range writes"). Before 2026-12-15 an entry kept the parsed
// cell (about 450 bytes of RawCell and the minimal worksheet its strings
// pointed into) and each written cell was parsed three times: range.set
// of 1.6 million cells (xlsx create) peaked at 1.86 GB and range.format
// over A:H of the result at 2.07 GB, about 25 times the sheet's XML.

// rangeCellsRows is the row count of the memory budget's inputs: rows
// of 8 cells (160,000 cells).
const rangeCellsRows = 20000

// rangeGrid is range.set's values for rows rows of 8 cells: strings in
// even columns and numbers in odd ones, as hunt2's gen.py writes them.
func rangeGrid(rows int) ops.Grid {
	g := make(ops.Grid, rows)
	for r := range g {
		g[r] = make([]ops.CellValue, 8)
		for c := range g[r] {
			if c%2 == 0 {
				g[r][c] = ops.Str("s" + strconv.Itoa(r*8+c))
			} else {
				g[r][c] = ops.Num(float64(r*8+c) + 0.125)
			}
		}
	}
	return g
}

// blankBook writes a workbook whose one sheet, Budget, has no cells.
func blankBook(t testing.TB) string {
	t.Helper()
	p, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Budget"}}}.Write(t.TempDir(), "blank.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// gridBook8 writes a workbook whose sheet Budget is rows rows of 8
// number cells (xlsxtest.Grid), and returns it with the sheet XML's size.
func gridBook8(t testing.TB, rows int) (string, int) {
	t.Helper()
	g := xlsxtest.Grid(rows, 8)
	p, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: g}}}.Write(t.TempDir(), "grid8.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p, len(g)
}

// TestScalingRangeCells: range.set into an empty sheet and range.format
// of whole columns are linear in the cells they write (units of one row
// of 8 cells).
func TestScalingRangeCells(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply range.set, every cell of n rows", func(n int) (func() error, error) {
			in := blankBook(t)
			p := ops.NewPlan(&ops.RangeSet{At: ops.AtRange(fmt.Sprintf("Budget!A1:H%d", n)), Values: rangeGrid(n)})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply range.format, whole columns of n rows", func(n int) (func() error, error) {
			in, _ := gridBook8(t, n)
			bold := true
			p := ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Budget!A:H"), Bold: &bold})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}

// TestMemoryBudgetRangeCells holds range.set and range.format to the
// order of the sheet's XML (N): the overlay keeps each written cell's
// bytes only, a written cell is parsed once, and Finish frees the
// overlay as the patch takes it. Measured (2026-12-15) at 20,000 rows
// of 8 cells; a budget is the measured number with about 20% of
// margin, and the numbers before the change are in each comment.
func TestMemoryBudgetRangeCells(t *testing.T) {
	xlsxtest.Skip(t, func() {
		t.Run("range.set", func(t *testing.T) {
			in := blankBook(t)
			cells := float64(rangeCellsRows * 8)
			// Measured: peak live 11.7 MB (73 B a cell, at "operations
			// done"), allocated 867 MB (5.4 KB a cell). Before: 80.4 MB
			// (503 B a cell) and 962 MB, so only the live budget tells
			// the two apart.
			budget := laws.Budget{PeakLive: uint64(88 * cells), Alloc: uint64(6500 * cells)}
			p := ops.NewPlan(&ops.RangeSet{At: ops.AtRange(fmt.Sprintf("Budget!A1:H%d", rangeCellsRows)), Values: rangeGrid(rangeCellsRows)})
			laws.WithinMemory(t, "xlsx apply range.set", budget, func(mark func(string)) error {
				_, err := Run(in, p, Options{DryRun: true, Checkpoint: mark})
				return err
			})
		})
		t.Run("range.format", func(t *testing.T) {
			in, n := gridBook8(t, rangeCellsRows)
			// N is 5.3 MB. Measured: peak live 4.4 N (at "operations
			// done": the input file, the sheet's original string and
			// index, the overlay), allocated 172 N. Before: 17.1 N and
			// 461 N.
			budget := laws.Budget{PeakLive: uint64(5.3 * float64(n)), Alloc: uint64(207 * float64(n))}
			bold := true
			p := ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Budget!A:H"), Bold: &bold})
			laws.WithinMemory(t, "xlsx apply range.format", budget, func(mark func(string)) error {
				_, err := Run(in, p, Options{DryRun: true, Checkpoint: mark})
				return err
			})
		})
	})
}
