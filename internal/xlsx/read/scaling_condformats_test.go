package read

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingCondFormats: a sheet read lists the conditional formats
// of a sheet with a block on every row, each rule naming one of as
// many dxfs, in time and memory proportional to them.
func TestScalingCondFormats(t *testing.T) {
	laws.Scales(t, "xlsx read --sheet, conditional formats", func(n int) (func() error, error) {
		var cf strings.Builder
		dxfs := make([]string, n)
		for r := 1; r <= n; r++ {
			s := strconv.Itoa(r)
			cf.WriteString(`<conditionalFormatting sqref="A` + s + ` C` + s + `"><cfRule type="expression" dxfId="` + strconv.Itoa(r-1) + `" priority="` + s + `"><formula>$B` + s + `&gt;1</formula></cfRule></conditionalFormatting>`)
			dxfs[r-1] = `<dxf><font><b/></font><fill><patternFill><bgColor rgb="FF00FF00"/></patternFill></fill></dxf>`
		}
		input, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Dxfs: dxfs, Sheets: []xlsxtest.Sheet{{Name: "Big", Rows: xlsxtest.Grid(n, 4), Tail: cf.String()}}}.Bytes()
		if err != nil {
			return nil, err
		}
		return func() error {
			c, err := Cells(input, CellsRequest{Sheet: "sheet:Big", Limit: 0}, Options{})
			if err == nil && len(c.ConditionalFormats) != n {
				t.Fatalf("%d conditional formats, want %d", len(c.ConditionalFormats), n)
			}
			return err
		}, nil
	})
}
