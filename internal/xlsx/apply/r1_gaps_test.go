package apply

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestChangedSheetReadsSame holds R1 for sheet units: a sheet a plan
// renames there and back reads as the input did, so neither it nor a
// sheet whose references to it were rewritten and back is in changed,
// whatever else the plan edits; a real rename is still listed.
func TestChangedSheetReadsSame(t *testing.T) {
	there := &ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}
	back := &ops.SheetRename{At: ops.AtSheet("sheet:Final"), Name: "Side"}
	cases := []struct {
		name    string
		specs   []ops.Spec
		changed []string
		deleted []string
		noOp    bool
	}{
		{name: "rename there and back alone",
			specs: []ops.Spec{there, back}, changed: []string{}, deleted: []string{}, noOp: true},
		{name: "rename there and back beside a cell.set",
			specs:   []ops.Spec{there, &ops.CellSet{At: ops.AtCell("Third!C1"), Value: ops.Str("x")}, back},
			changed: []string{"Third!C1"}, deleted: []string{}},
		{name: "cell.set then rename there and back",
			specs:   []ops.Spec{&ops.CellSet{At: ops.AtCell("Third!C1"), Value: ops.Str("x")}, there, back},
			changed: []string{"Third!C1"}, deleted: []string{}},
		{name: "real rename beside a cell.set",
			specs:   []ops.Spec{there, &ops.CellSet{At: ops.AtCell("Third!C1"), Value: ops.Str("x")}},
			changed: []string{"sheet:Data", "sheet:Final", "table:TS", "name:Final!Loc", "name:Pick", "Third!C1"}, deleted: []string{"sheet:Side", "name:Side!Loc"}},
		{name: "a cell on the renamed sheet edited between",
			specs:   []ops.Spec{there, &ops.CellSet{At: ops.AtCell("Final!C1"), Value: ops.Str("x")}, back},
			changed: []string{"sheet:Side", "Side!C1"}, deleted: []string{}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, movesBook(), c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if c.noOp != (len(res.Parts) == 0) {
					t.Errorf("parts %q, want none: %t", res.Parts, c.noOp)
				}
				if out == nil {
					out = in
				}
				if !slices.Equal(res.ChangedIDs, c.changed) {
					t.Errorf("changed %q, want %q", res.ChangedIDs, c.changed)
				}
				if !slices.Equal(res.Deleted, c.deleted) {
					t.Errorf("deleted %q, want %q", res.Deleted, c.deleted)
				}
				if bad := resultMismatches(t, in, out, res, specRenames(c.specs)...); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}

// TestDeletedLinesShown holds R1 for rows and columns: deleted lists the
// deleted lines the input held something in (a cell, a row's or a
// column run's attributes, as the edge rule C7 counts them), as runs in
// the input's numbering, and no line that held nothing.
func TestDeletedLinesShown(t *testing.T) {
	book := func() xlsxtest.Book {
		return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Target"},
			{Name: "Some", Dimension: "B2:E5",
				Rows: `<row r="2"><c r="B2"><v>1</v></c></row><row r="4" ht="30" customHeight="1"/><row r="5"><c r="E5"><v>2</v></c></row><row r="6"/>`,
				Head: `<cols><col min="4" max="4" width="20" customWidth="1"/></cols>`},
		}}
	}
	cases := []struct {
		name    string
		specs   []ops.Spec
		deleted []string
	}{
		{"row.delete on an empty sheet", []ops.Spec{&ops.RowDelete{At: ops.AtRows("Target!1:1")}}, []string{}},
		{"column.delete on an empty sheet", []ops.Spec{&ops.ColumnDelete{At: ops.AtCols("Target!A:A")}}, []string{}},
		{"row.delete of empty rows", []ops.Spec{&ops.RowDelete{At: ops.AtRows("Some!1:1")}}, []string{}},
		{"row.delete of an empty row element", []ops.Spec{&ops.RowDelete{At: ops.AtRows("Some!6:6")}}, []string{}},
		{"row.delete of 1:6", []ops.Spec{&ops.RowDelete{At: ops.AtRows("Some!1:6")}}, []string{"Some!2:2", "Some!4:5"}},
		{"column.delete of A:F", []ops.Spec{&ops.ColumnDelete{At: ops.AtCols("Some!A:F")}}, []string{"Some!B:B", "Some!D:E"}},
		{"column.delete of an empty column", []ops.Spec{&ops.ColumnDelete{At: ops.AtCols("Some!C:C")}}, []string{}},
		{"cell.set then row.delete of the row it filled",
			[]ops.Spec{&ops.CellSet{At: ops.AtCell("Target!A1"), Value: ops.Str("x")}, &ops.RowDelete{At: ops.AtRows("Target!1:1")}}, []string{}},
		{"row.insert then row.delete across an input row",
			[]ops.Spec{&ops.RowInsert{At: ops.AtRows("Some!2:2"), Position: ops.Before}, &ops.RowDelete{At: ops.AtRows("Some!2:3")}}, []string{"Some!2:2"}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, book(), c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if out == nil {
					out = in
				}
				if !slices.Equal(res.Deleted, c.deleted) {
					t.Errorf("deleted %q, want %q", res.Deleted, c.deleted)
				}
				if bad := resultMismatches(t, in, out, res, specRenames(c.specs)...); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}
