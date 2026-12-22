package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestForeignWorkbookEntries: an element of another namespace among a
// workbook's sheets or names is neither: sheet.rename renames the sheet
// it is given, sheet.delete leaves the other element as it is.
func TestForeignWorkbookEntries(t *testing.T) {
	const sheet, name = `<q:sheet xmlns:q="urn:q" name="F"/>`, `<q:definedName xmlns:q="urn:q" name="Z" localSheetId="0">x</q:definedName>`
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "One"}, {Name: "Two"}, {Name: "Three"}}, DefinedNames: name + `<definedName name="N">Two!A1</definedName>`}
	in := rezip(t, b, "xl/workbook.xml", func(xml string) string { return strings.Replace(xml, "<sheets>", "<sheets>"+sheet, 1) })
	for _, c := range []struct {
		spec ops.Spec
		want []string
	}{
		{&ops.SheetRename{At: ops.AtSheet("sheet:Two"), Name: "New"}, []string{sheet, name, `name="One"`, `name="New" sheetId="2"`, `name="Three"`, `>New!A1<`}},
		{&ops.SheetDelete{At: ops.AtSheet("sheet:One")}, []string{sheet, name, `name="Two"`, `name="Three"`, `>Two!A1<`}},
	} {
		res, err := Run(in, ops.NewPlan(c.spec), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		parts, err := xlsxtest.Parts(res.Output)
		if err != nil {
			t.Fatal(err)
		}
		for _, w := range c.want {
			if got := string(parts["xl/workbook.xml"]); !strings.Contains(got, w) {
				t.Errorf("%T: no %s in %s", c.spec, w, got)
			}
		}
	}
}
