package apply

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// refusalOf runs plan on b and returns its refusal.
func refusalOf(t *testing.T, b xlsxtest.Book, plan ...ops.Spec) *cli.Error {
	t.Helper()
	_, err := Run(writeBook(t, b), ops.NewPlan(plan...), Options{DryRun: true})
	var e *cli.Error
	if !errors.As(err, &e) {
		t.Fatalf("got %v, want a refusal", err)
	}
	return e
}

// TestColumnRunsUnreadable: formatting columns of a sheet whose col runs
// overlap or do not parse is unreadable_target, as inserting one is.
func TestColumnRunsUnreadable(t *testing.T) {
	for _, cols := range []string{
		`<cols><col min="1" max="3" width="9"/><col min="2" max="5" width="12"/></cols>`,
		`<cols><col width="3"/></cols>`,
	} {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Head: cols, Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}}}
		want := refusalOf(t, b, &ops.ColumnInsert{At: ops.AtCols("S!B:B"), Position: ops.Before})
		for _, spec := range []ops.Spec{
			&ops.ColumnFormat{At: ops.AtCols("S!B:B"), Width: ops.Ptr(20.0)},
			&ops.RangeFormat{At: ops.AtRange("S!A:C"), Bold: ops.Ptr(true)},
		} {
			if e := refusalOf(t, b, spec); e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].at" || e.Detail != want.Detail || e.Message != want.Message {
				t.Errorf("%s: %T: %s at %s: %s (%s), want %s (%s)", cols, spec, e.Code, e.Path, e.Message, e.Detail, want.Message, want.Detail)
			}
		}
	}
}
