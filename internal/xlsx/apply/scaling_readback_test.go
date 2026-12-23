package apply

import (
	"fmt"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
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

// TestScalingRefErrors: dropping the hazards of the cells that operations
// write over costs what the operations and the hazards do, not their
// product, and so does finding which areas still hold a #REF!.
func TestScalingRefErrors(t *testing.T) {
	laws.TimeScales(t, "xlsx apply: hazards the writes of a plan drop", func(n int) (func() error, error) {
		var ids []string
		var envs []*ops.Env
		var held [][2]int
		for r := 1; r <= n; r++ {
			id := "Data!B" + strconv.Itoa(r)
			ids = append(ids, id)
			if r%2 == 1 {
				envs = append(envs, &ops.Env{Changed: []ops.Unit{{Kind: ops.UnitRange, ID: id, Sheet: "Data", R1: r, C1: 2, R2: r, C2: 2}}})
			} else {
				held = append(held, [2]int{r, 2})
			}
		}
		return func() error {
			refs := refErrors{othersHold: map[string]bool{casefold.Simple("Data"): false}}
			refs.extend(ids)
			for _, env := range envs {
				refs.dropOverwritten(&ops.CellSet{}, env)
			}
			if left := refs.left(); len(left) != len(held) {
				return fmt.Errorf("%d hazards left, want %d", len(left), len(held))
			}
			for r := 1; r <= n; r++ {
				if got := holdsCell(held, sheet.Box{R1: r, C1: 1, R2: r, C2: 3}); got != (r%2 == 0) {
					return fmt.Errorf("row %d holds a #REF!: %v", r, got)
				}
			}
			return nil
		}, nil
	})
}
