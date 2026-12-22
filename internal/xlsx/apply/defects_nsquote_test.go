package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSingleQuotedNamespace: a sheet whose root declares, in single
// quotes, a namespace with a double quote in its name is edited as any.
func TestSingleQuotedNamespace(t *testing.T) {
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>foo</t></is></c></row>`,
		Tail: `<hyperlinks><hyperlink ref="B1" location="S!A1"/></hyperlinks>`}}}
	in := rezip(t, b, "xl/worksheets/sheet1.xml", func(xml string) string {
		return strings.Replace(xml, "<worksheet ", `<worksheet xmlns:q='urn:a"b' `, 1)
	})
	for _, spec := range []ops.Spec{
		&ops.ColumnFormat{At: ops.AtCols("S!B:B"), Width: ops.Ptr(20.0)},
		&ops.TextReplace{At: ops.AtText("sheet:S"), Select: "foo", With: "bar", All: true},
		&ops.SheetRename{At: ops.AtSheet("sheet:S"), Name: "New"},
		&ops.RangeSetHyperlink{At: ops.AtRange("S!A1"), URL: ops.Ptr("https://example.com/")},
	} {
		if _, err := Run(in, ops.NewPlan(spec), Options{DryRun: true}); err != nil {
			t.Errorf("%T: %v", spec, err)
		}
	}
}
