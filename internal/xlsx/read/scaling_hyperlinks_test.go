package read

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingHyperlinks: a sheet read lists the hyperlinks of a sheet
// with a URL link and a relationship on every row in time and memory
// proportional to them.
func TestScalingHyperlinks(t *testing.T) {
	laws.Scales(t, "xlsx read --sheet, hyperlinks", func(n int) (func() error, error) {
		var links strings.Builder
		rels := make([]string, 0, n)
		for r := 1; r <= n; r++ {
			s := strconv.Itoa(r)
			links.WriteString(`<hyperlink ref="A` + s + `" r:id="rIdH` + s + `" tooltip="t"/>`)
			rels = append(rels, `<Relationship Id="rIdH`+s+`" Type="`+ctypes.RelHyperlink+`" Target="https://example.com/`+s+`" TargetMode="External"/>`)
		}
		input, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{{Name: "Big", Rows: xlsxtest.Grid(n, 4),
			Tail: "<hyperlinks>" + links.String() + "</hyperlinks>", Rels: rels}}}.Bytes()
		if err != nil {
			return nil, err
		}
		return func() error {
			c, err := Cells(input, CellsRequest{Sheet: "sheet:Big", Limit: 0}, Options{})
			if err == nil && len(c.Hyperlinks) != n {
				t.Fatalf("%d hyperlinks, want %d", len(c.Hyperlinks), n)
			}
			return err
		}, nil
	})
}
