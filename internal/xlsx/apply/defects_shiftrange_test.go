package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestShiftedNumbersStayInRange: an insert that would number a page
// break past what the format holds is refused; the part of a shared
// formula group that no index is left for is written as plain formulas.
func TestShiftedNumbersStayInRange(t *testing.T) {
	const last = "9223372036854775807"
	insert := &ops.RowInsert{At: ops.AtRows("S!3:3"), Position: ops.Before}
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, End: `<rowBreaks count="1" manualBreakCount="1"><brk id="` + last + `" man="1"/></rowBreaks>`},
	}}
	if e := refusalOf(t, b, insert); e.Code != cli.CodeOperationFailed || e.Path != "ops[0].at" {
		t.Errorf("%s at %s: %s", e.Code, e.Path, e.Detail)
	}
	for _, si := range []string{"4294967295", last} {
		child := func(row string) string {
			return `<row r="` + row + `"><c r="A` + row + `"><f t="shared" si="` + si + `"/></c></row>`
		}
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "S", Rows: `<row r="1"><c r="A1"><f t="shared" ref="A1:A4" si="` + si + `">O!A1</f></c></row>` + child("2") + child("3") + child("4")},
			{Name: "O"},
		}}
		out, err := entriesRun(t, b, nil, insert)
		if err != nil {
			t.Errorf("si %s: %v", si, err)
			continue
		}
		text := string(out["xl/worksheets/sheet1.xml"])
		for _, want := range []string{`ref="A1:A2" si="` + si + `">O!A1</f>`, `<c r="A4"><f>O!A3</f>`, `<c r="A5"><f>O!A4</f>`} {
			if !strings.Contains(text, want) {
				t.Errorf("si %s: no %s in %s", si, want, text)
			}
		}
	}
}
