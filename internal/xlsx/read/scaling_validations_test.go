package read

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingValidations: a sheet read lists the data validations of a
// sheet with a list validation on every row in time and memory
// proportional to them.
func TestScalingValidations(t *testing.T) {
	laws.Scales(t, "xlsx read --sheet, validations", func(n int) (func() error, error) {
		var dv strings.Builder
		dv.WriteString(`<dataValidations count="` + strconv.Itoa(n) + `">`)
		for r := 1; r <= n; r++ {
			s := strconv.Itoa(r)
			dv.WriteString(`<dataValidation type="list" allowBlank="1" showErrorMessage="1" sqref="A` + s + ` C` + s + `"><formula1>"a,b,` + s + `"</formula1></dataValidation>`)
		}
		dv.WriteString(`</dataValidations>`)
		input, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{{Name: "Big", Rows: xlsxtest.Grid(n, 4), Tail: dv.String()}}}.Bytes()
		if err != nil {
			return nil, err
		}
		return func() error {
			c, err := Cells(input, CellsRequest{Sheet: "sheet:Big", Limit: 0}, Options{})
			if err == nil && len(c.Validations) != n {
				t.Fatalf("%d validations, want %d", len(c.Validations), n)
			}
			return err
		}, nil
	})
}
