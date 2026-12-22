package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestShiftedNumbersStayInRange: an insert that would number a page
// break or a shared formula group past what the format holds is refused.
func TestShiftedNumbersStayInRange(t *testing.T) {
	const last = "9223372036854775807"
	insert := &ops.RowInsert{At: ops.AtRows("S!3:3"), Position: ops.Before}
	for _, s := range []xlsxtest.Sheet{
		{Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, End: `<rowBreaks count="1" manualBreakCount="1"><brk id="` + last + `" man="1"/></rowBreaks>`},
		// A group the insert splits in two: its second part needs an index.
		{Name: "S", Rows: `<row r="1"><c r="A1"><f t="shared" ref="A1:A4" si="` + last + `">O!A1</f></c></row><row r="2"><c r="A2"><f t="shared" si="` + last + `"/></c></row>` +
			`<row r="3"><c r="A3"><f t="shared" si="` + last + `"/></c></row><row r="4"><c r="A4"><f t="shared" si="` + last + `"/></c></row>`},
	} {
		if e := refusalOf(t, xlsxtest.Book{Sheets: []xlsxtest.Sheet{s, {Name: "O"}}}, insert); e.Code != cli.CodeOperationFailed || e.Path != "ops[0].at" {
			t.Errorf("%s at %s: %s", e.Code, e.Path, e.Detail)
		}
	}
}
