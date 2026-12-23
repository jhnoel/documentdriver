package apply

import (
	"fmt"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingManyAnchors: writing a column of cells after an array
// formula was overwritten, and overwriting a column of array formulas,
// are linear in the allocations on a sheet of many array formulas (the
// live list of anchors is kept, never copied or rebuilt per cell).
func TestScalingManyAnchors(t *testing.T) {
	xlsxtest.Skip(t, func() {
		setup := func(over string) func(n int) (func() error, error) {
			return func(n int) (func() error, error) {
				var rows strings.Builder
				values := make(ops.Grid, n)
				for i := range n {
					fmt.Fprintf(&rows, `<row r="%d"><c r="A%[1]d"><f t="array" ref="A%[1]d">1+1</f><v>2</v></c></row>`, i+1)
					values[i] = []ops.CellValue{ops.Num(float64(i))}
				}
				in, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: rows.String()}}}.Write(t.TempDir(), "anchors.xlsx")
				if err != nil {
					return nil, err
				}
				out := filepath.Join(t.TempDir(), "out.xlsx")
				p := ops.NewPlan(
					&ops.CellSet{At: ops.AtCell("S!A1"), Value: ops.Num(7)},
					&ops.RangeSet{At: ops.AtRange(over), Values: values})
				return func() error { _, err := Run(in, p, Options{Out: out}); return err }, nil
			}
		}
		laws.Scales(t, "xlsx apply range.set beside many array formulas", setup("S!B1"))
		laws.TimeScales(t, "xlsx apply range.set beside many array formulas", setup("S!B1"))
		laws.Scales(t, "xlsx apply range.set over many array formulas", setup("S!A1"))
	})
}
