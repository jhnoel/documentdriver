package apply

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// charRefBook is a table Sales on Budget and a sheet Other whose A1 has
// formula f, as written ("" for none).
func charRefBook(f string) xlsxtest.Book {
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Dimension: "A1:A2",
			Rows:   `<row r="1"><c r="A1" t="inlineStr"><is><t>Qty</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>`,
			Tables: []string{`<table id="1" name="Sales" displayName="Sales" ref="A1:A2"><tableColumns count="1"><tableColumn id="1" name="Qty"/></tableColumns></table>`}},
		{Name: "Other", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
	}}
	if f != "" {
		b.Sheets[1].Rows = `<row r="1"><c r="A1"><f>` + f + `</f><v>2</v></c></row>`
	}
	return b
}

// TestTableDeleteCharacterReferences: a reference to the table is found
// when characters of its name are written as character references, in a
// cell formula and in an extension list; other character references do
// not keep the table.
func TestTableDeleteCharacterReferences(t *testing.T) {
	xlsxtest.Skip(t, func() {
		ext := charRefBook("")
		ext.Sheets[1].End = `<extLst><ext uri="{0}" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><xm:f>S&#97;les[Qty]</xm:f></ext></extLst>`
		for _, c := range []struct {
			name   string
			book   xlsxtest.Book
			detail string
		}{
			{"decimal", charRefBook("SUM(S&#97;les[Qty])"), "formula Other!A1"},
			{"hexadecimal", charRefBook("SUM(&#x53;ales[Qty])"), "formula Other!A1"},
			{"extension list", ext, "extension list of sheet:Other"},
			{"another text", charRefBook("&#34;a&#34;"), ""},
		} {
			_, _, _, err := tbRun(t, c.book, &ops.TableDelete{At: ops.AtTable("table:Sales")})
			var e *cli.Error
			if c.detail == "" && err != nil || c.detail != "" && (!errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Detail != c.detail) {
				t.Errorf("%s: got %v, want detail %q", c.name, err, c.detail)
			}
		}
	})
}

// TestSheetDeleteCharacterReferences: a reference to a deleted sheet is
// rewritten when its "!" is written as a character reference.
func TestSheetDeleteCharacterReferences(t *testing.T) {
	xlsxtest.Skip(t, func() {
		_, _, after, err := tbRun(t, charRefBook("1+Budget&#33;A2"), &ops.SheetDelete{At: ops.AtSheet("sheet:Budget")})
		if err != nil {
			t.Fatal(err)
		}
		if x := partOf(t, after, "xl/worksheets/sheet2.xml"); !strings.Contains(x, "<f>1+#REF!</f>") {
			t.Errorf("sheet\n%s", x)
		}
	})
}
