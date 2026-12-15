package apply

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestUnreadableOtherSheetNeverBlocks (hunt4 finding 12, contract §10):
// the ops that adjust references on every other sheet (sheet.delete,
// sheet.rename, row and column inserts and deletes) leave alone a sheet
// that cannot be edited but holds nothing that names their target; one
// that does still refuses, since its references could not be adjusted.
func TestUnreadableOtherSheetNeverBlocks(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := func(bad string) xlsxtest.Book {
			return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
				{Name: "Good", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
				{Name: "Bad", Rows: bad},
				{Name: "Ref", Rows: `<row r="1"><c r="A1"><f>Good!A1*2</f></c></row>`},
			}}
		}
		// Bad's cell address does not parse (invalid_cell_reference.xlsx).
		const noRefs = `<row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c><c r="B" t="inlineStr"><is><t>b</t></is></c></row>`
		const otherRefs = `<row r="1"><c r="A1"><f>Ref!A1+1</f></c><c r="B"><v>2</v></c></row>`
		const goodRefs = `<row r="1"><c r="A1"><f>Ref!A1+Good!A1</f></c><c r="B"><v>2</v></c></row>`
		plans := []struct {
			name string
			plan *ops.Plan
		}{
			{"sheet.add then sheet.delete", ops.NewPlan(&ops.SheetAdd{Name: "N"}, &ops.SheetDelete{At: ops.AtSheet("sheet:N")})},
			{"sheet.delete", ops.NewPlan(&ops.SheetDelete{At: ops.AtSheet("sheet:Good")})},
			{"sheet.rename", ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Good"), Name: "Fine"})},
			{"row.insert", ops.NewPlan(&ops.RowInsert{At: ops.AtRows("Good!1:1"), Position: ops.Before})},
			{"column.delete", ops.NewPlan(&ops.ColumnDelete{At: ops.AtCols("Good!A:A")})},
		}
		for _, bad := range []struct {
			name, rows string
			blocks     bool
		}{{"no references", noRefs, false}, {"references elsewhere", otherRefs, false}, {"references the target", goodRefs, true}} {
			in, err := book(bad.rows).Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			for _, p := range plans {
				_, err := Run(in, p.plan, Options{DryRun: true})
				blocks := bad.blocks && p.name != "sheet.add then sheet.delete"
				var e *cli.Error
				switch {
				case !blocks && err != nil:
					t.Errorf("%s, %s: blocked: %v", bad.name, p.name, err)
				case blocks && (!errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget):
					t.Errorf("%s, %s: want unreadable_target, got %v", bad.name, p.name, err)
				}
			}
		}
	})
}

// TestUnreadableOtherSheetTableDelete: table.delete looks for formulas
// that read the table on every sheet; a sheet that cannot be edited
// and never names the table is left alone, one that names it refuses.
func TestUnreadableOtherSheetTableDelete(t *testing.T) {
	xlsxtest.Skip(t, func() {
		const table = `<table id="1" name="T1" displayName="T1" ref="A1:A2"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="H"/></tableColumns>` +
			`<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`
		for _, tc := range []struct {
			bad    string
			blocks bool
		}{
			{`<row r="1"><c r="A1"><v>1</v></c><c r="B"><v>2</v></c></row>`, false},
			{`<row r="1"><c r="A1"><f>SUM(T1[H])</f></c><c r="B"><v>2</v></c></row>`, true},
		} {
			b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
				{Name: "Good", Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>H</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>`, Tables: []string{table}},
				{Name: "Bad", Rows: tc.bad},
			}}
			in, err := b.Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			_, err = Run(in, ops.NewPlan(&ops.TableDelete{At: ops.AtTable("table:T1")}), Options{DryRun: true})
			var e *cli.Error
			switch {
			case !tc.blocks && err != nil:
				t.Errorf("%s: blocked: %v", tc.bad, err)
			case tc.blocks && (!errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget):
				t.Errorf("%s: want unreadable_target, got %v", tc.bad, err)
			}
		}
	})
}

// TestUnreadableRenameTargetNamed: sheet.rename of a sheet that cannot
// be edited refuses with unreadable_target naming the sheet as the plan
// gave it, not the new name the rename had already recorded.
func TestUnreadableRenameTargetNamed(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Good", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			{Name: "Bad", Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B"><v>2</v></c></row>`},
		}}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		_, err = Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Bad"), Name: "New"}), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].at" || e.Message != "sheet:Bad cannot be edited safely" {
			t.Fatalf("got %#v, want unreadable_target at ops[0].at naming sheet:Bad", err)
		}
	})
}
