package apply

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// movesBook is r1Book with a workbook-scoped name, Pick, that reads
// Side!$B$2, beside Side's own Loc (Side!$A$1) and its table TS
// (Side!A1:B3), and Data's dimension covering the F6 r1Book adds (a
// stale dimension is rewritten when the sheet is saved, so a plan that
// moves and moves back would read differently there).
func movesBook() xlsxtest.Book {
	b := r1Book()
	b.Sheets[0].Dimension = "A1:F6"
	b.DefinedNames += `<definedName name="Pick">Side!$B$2</definedName>`
	return b
}

// TestChangedMoves holds R1 for the structural ops and sheet.rename:
// changed lists every table and defined name whose read form the op
// changed (a table's ref or sheet, a name's refers_to or scope), after
// the sheets, tables then names in read's order, and nothing an op
// leaves as read shows it: a plan that moves and moves back lists no
// sheet, table or name. Each result must also agree with read of its
// input and output (resultMismatches).
func TestChangedMoves(t *testing.T) {
	cases := []struct {
		name    string
		specs   []ops.Spec
		changed []string
	}{
		{name: "row.insert above the table and the names",
			specs:   []ops.Spec{&ops.RowInsert{At: ops.AtRows("Side!1:1"), Position: ops.Before}},
			changed: []string{"sheet:Side", "sheet:Data", "table:TS", "name:Side!Loc", "name:Pick"}},
		{name: "row.insert on another sheet",
			specs:   []ops.Spec{&ops.RowInsert{At: ops.AtRows("Data!5:5"), Position: ops.Before}},
			changed: []string{"sheet:Data"}},
		{name: "row.insert between the names' rows moves only Pick and grows the table",
			specs:   []ops.Spec{&ops.RowInsert{At: ops.AtRows("Side!2:2"), Position: ops.Before}},
			changed: []string{"sheet:Side", "sheet:Data", "table:TS", "name:Pick"}},
		{name: "column.insert left of the table",
			specs:   []ops.Spec{&ops.ColumnInsert{At: ops.AtCols("Side!A:A"), Position: ops.Before}},
			changed: []string{"sheet:Side", "sheet:Data", "table:TS", "name:Side!Loc", "name:Pick"}},
		{name: "column.delete on another sheet",
			specs:   []ops.Spec{&ops.ColumnDelete{At: ops.AtCols("Data!E:E")}},
			changed: []string{"sheet:Data"}},
		{name: "row.delete on another sheet",
			specs:   []ops.Spec{&ops.RowDelete{At: ops.AtRows("Data!2:2")}},
			changed: []string{"sheet:Data"}},
		{name: "sheet.rename",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}},
			changed: []string{"sheet:Data", "sheet:Final", "table:TS", "name:Final!Loc", "name:Pick"}},
		{name: "sheet.rename of a sheet nothing names",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Bad"), Name: "Worse"}},
			changed: []string{"sheet:Worse"}},
		{name: "row.insert then sheet.rename",
			specs: []ops.Spec{&ops.RowInsert{At: ops.AtRows("Side!1:1"), Position: ops.Before},
				&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}},
			changed: []string{"sheet:Final", "sheet:Data", "table:TS", "name:Final!Loc", "name:Pick"}},
		{name: "row.insert then row.delete of the inserted row",
			specs: []ops.Spec{&ops.RowInsert{At: ops.AtRows("Side!1:1"), Position: ops.Before},
				&ops.RowDelete{At: ops.AtRows("Side!1:1")}},
			changed: []string{}},
		{name: "sheet.rename there and back",
			specs: []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"},
				&ops.SheetRename{At: ops.AtSheet("sheet:Final"), Name: "Side"}},
			changed: []string{}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, movesBook(), c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if out == nil {
					out = in // nothing written
				}
				got := res.ChangedIDs
				if !slices.Equal(got, c.changed) {
					t.Errorf("changed %q, want %q", got, c.changed)
				}
				if bad := resultMismatches(t, in, out, res); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}

// TestChangedMovesThenDeleted: a table a structural op or a rename
// listed in changed is still an input table, so deleting its sheet
// later in the plan lists it in deleted (R1, A2), under the sheet's
// input name.
func TestChangedMovesThenDeleted(t *testing.T) {
	cases := []struct {
		name  string
		specs []ops.Spec
	}{
		{"row.insert, sheet.delete", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Side!1:1"), Position: ops.Before},
			&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}}},
		{"column.insert, sheet.delete", []ops.Spec{&ops.ColumnInsert{At: ops.AtCols("Side!A:A"), Position: ops.Before},
			&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}}},
		{"sheet.rename, sheet.delete", []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"},
			&ops.SheetDelete{At: ops.AtSheet("sheet:Final")}}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, movesBook(), c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if want := []string{"sheet:Side", "table:TS", "name:Side!Loc"}; !slices.Equal(res.Deleted, want) {
					t.Errorf("deleted %q, want %q", res.Deleted, want)
				}
				if bad := resultMismatches(t, in, out, res); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}
