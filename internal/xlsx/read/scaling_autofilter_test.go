package read

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingAutoFilter: a sheet read shows a filter with a values list
// on each of n columns, each of four values, in time and memory
// proportional to them and the sheet.
func TestScalingAutoFilter(t *testing.T) {
	laws.Scales(t, "xlsx read --sheet, auto_filter", func(n int) (func() error, error) {
		var af strings.Builder
		af.WriteString(`<autoFilter ref="A1:` + formula.ColumnName(n) + strconv.Itoa(n) + `">`)
		for c := range n {
			af.WriteString(`<filterColumn colId="` + strconv.Itoa(c) + `"><filters>`)
			for v := range 4 {
				af.WriteString(`<filter val="v` + strconv.Itoa(v) + `"/>`)
			}
			af.WriteString(`</filters></filterColumn>`)
		}
		af.WriteString(`</autoFilter>`)
		input, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{{Name: "Big", Rows: xlsxtest.Grid(n, 4), Tail: af.String()}}}.Bytes()
		if err != nil {
			return nil, err
		}
		return func() error {
			c, err := Cells(input, CellsRequest{Sheet: "sheet:Big", Limit: 0}, Options{})
			if err == nil && (c.AutoFilter == nil || len(c.AutoFilter.Columns) != n) {
				t.Fatalf("auto_filter %+v, want %d columns", c.AutoFilter, n)
			}
			return err
		}, nil
	})
}
