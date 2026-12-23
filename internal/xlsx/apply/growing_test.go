package apply

import (
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/shift"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestOnlyGrows: the operations from the answer on are followed by
// inserts alone.
func TestOnlyGrows(t *testing.T) {
	insert, column, drop := ops.Op{Spec: &ops.RowInsert{}}, ops.Op{Spec: &ops.ColumnInsert{}}, ops.Op{Spec: &ops.RowDelete{}}
	for i, tc := range []struct {
		list []ops.Op
		want int
	}{
		{nil, 0},
		{[]ops.Op{drop}, 0},
		{[]ops.Op{insert, column}, 0},
		{[]ops.Op{drop, insert}, 0},
		{[]ops.Op{insert, drop}, 1},
		{[]ops.Op{insert, drop, insert, column}, 1},
	} {
		if got := onlyGrows(tc.list); got != tc.want {
			t.Errorf("case %d: %d, want %d", i, got, tc.want)
		}
	}
}

// TestTooLargeRefusal: a sheet an operation would make too large is
// refused in the words of the save.
func TestTooLargeRefusal(t *testing.T) {
	got, ok := opRefusal(3, &shift.TooLarge{Part: "/xl/worksheets/sheet2.xml", Room: 90}).(*cli.Error) //nolint:errorlint // the value itself
	want, _ := commitError(opc.PartTooLarge("/xl/worksheets/sheet2.xml", 90)).(*cli.Error)             //nolint:errorlint // the value itself
	if !ok || got.Code != cli.CodeInvalidDocument || got.Path != "" || got.Message != want.Message ||
		got.Message != "xl/worksheets/sheet2.xml cannot be read: the package exceeds a safety limit: part decompresses to more than 90 bytes" {
		t.Errorf("%+v", got)
	}
}

// TestSharedFormulasOverThePartLimit: a plan whose shared formulas would
// take more than a part may hold is refused before they are written, in
// the words of the save.
func TestSharedFormulasOverThePartLimit(t *testing.T) {
	var rows strings.Builder
	fmt.Fprintf(&rows, `<row r="1"><c r="B1"><f t="shared" ref="B1:B40000" si="0">"%s"&amp;A3</f></c></row>`, strings.Repeat("x", 8000))
	for r := 2; r <= 40000; r++ {
		fmt.Fprintf(&rows, `<row r="%[1]d"><c r="B%[1]d"><f t="shared" si="0"/></c></row>`, r)
	}
	in, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Data", Rows: rows.String()}}}.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	for _, spec := range []ops.Spec{
		&ops.RowInsert{At: ops.AtRows("Data!20000:20000"), Position: ops.Before},
		&ops.CellSet{At: ops.AtCell("Data!B1"), Value: ops.Fx("=1")},
	} {
		_, err = Run(in, ops.NewPlan(spec), Options{DryRun: true})
		var ce *cli.Error
		if !errors.As(err, &ce) || ce.Code != cli.CodeInvalidDocument ||
			ce.Message != "xl/worksheets/sheet1.xml cannot be read: the package exceeds a safety limit: part decompresses to more than 268435456 bytes" {
			t.Errorf("%T: %v", spec, err)
		}
	}
}
