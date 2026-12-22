package apply

import (
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// textBook is a sheet with "foo" in column A of every other row of rows
// and a hyperlink to a place in it on column B of the same rows.
func textBook(t testing.TB, rows int) string {
	t.Helper()
	b := make([]byte, 0, rows*80)
	l := make([]byte, 0, rows*50)
	for r := 1; r <= rows; r++ {
		n := strconv.Itoa(r)
		text := "bar"
		if r%2 == 1 {
			text = "foo " + n
			l = append(l, `<hyperlink ref="B`+n+`" location="Data!A`+n+`"/>`...)
		}
		b = append(b, `<row r="`+n+`"><c r="A`+n+`" t="inlineStr"><is><t>`+text+`</t></is></c></row>`...)
	}
	links := "<hyperlinks>" + string(l) + "</hyperlinks>"
	p, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Data", Rows: string(b), Tail: links}}}.Write(t.TempDir(), "text.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingReadBack: an edit's result shows the changed ranges as the
// output reads, at the cost of one pass over the sheet however many they
// are: scattered cells of a text.replace, the hyperlinks a sheet.rename
// rewrites (compared with the input's as well), and one range an op.
func TestScalingReadBack(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply text.replace, scattered cells", func(n int) (func() error, error) {
			in := textBook(t, n*2)
			p := ops.NewPlan(&ops.TextReplace{At: ops.AtText("sheet:Data"), Select: "foo", With: "baz", All: true})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply sheet.rename, many hyperlinks", func(n int) (func() error, error) {
			in := textBook(t, n*2)
			p := ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Data"), Name: "New"})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply cell.set, many operations", func(n int) (func() error, error) {
			in := textBook(t, 2)
			var specs []ops.Spec
			for i := range n {
				specs = append(specs, &ops.CellSet{At: ops.AtCell("Data!D" + strconv.Itoa(2*i+1)), Value: ops.Num(1)})
			}
			p := ops.NewPlan(specs...)
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
