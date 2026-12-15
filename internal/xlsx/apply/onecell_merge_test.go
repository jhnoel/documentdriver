package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// oneCellMergeBook is a sheet Main with values in A1:D9 and three
// merges: A6 and C3 of one cell each (A6 with an end tag, as excelize's
// Book1.xlsx stores it) and D8:D9, so read shows Main!A6, Main!C3 and
// Main!D8:D9.
func oneCellMergeBook() xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{{
		Name: "Main", Dimension: "A1:D9", Rows: xlsxtest.Grid(9, 4),
		Tail: `<mergeCells count="3"><mergeCell ref="A6"></mergeCell><mergeCell ref="C3"/><mergeCell ref="D8:D9"/></mergeCells>`,
	}}}
}

// mergesOf returns the merges read shows for sheet Main of data.
func mergesOf(t *testing.T, data []byte) []string {
	t.Helper()
	c, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Main"}, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	return c.Merges
}

// TestOneCellMergeShifts: a structural shift keeps a merge of one cell
// (ruling R4: read shows it, so it survives) and moves it as it moves
// any merge; a delete of its row or column removes it, and the result
// lists the deleted rows or columns as it does for any merge in them.
func TestOneCellMergeShifts(t *testing.T) {
	rowIns := func(at string, pos ops.Position) ops.Spec {
		return &ops.RowInsert{At: ops.AtRows(at), Position: pos}
	}
	colIns := func(at string, pos ops.Position) ops.Spec {
		return &ops.ColumnInsert{At: ops.AtCols(at), Position: pos}
	}
	for _, tc := range []struct {
		name    string
		spec    ops.Spec
		merges  []string
		deleted []string
	}{
		{"row inserted above", rowIns("Main!2:2", ops.Before), []string{"Main!A7", "Main!C4", "Main!D9:D10"}, nil},
		{"row inserted between", rowIns("Main!4:4", ops.Before), []string{"Main!A7", "Main!C3", "Main!D9:D10"}, nil},
		{"row inserted below", rowIns("Main!7:7", ops.After), []string{"Main!A6", "Main!C3", "Main!D9:D10"}, nil},
		{"row deleted above", &ops.RowDelete{At: ops.AtRows("Main!2:2")}, []string{"Main!A5", "Main!C2", "Main!D7:D8"}, []string{"Main!2:2"}},
		{"its row deleted", &ops.RowDelete{At: ops.AtRows("Main!6:6")}, []string{"Main!C3", "Main!D7:D8"}, []string{"Main!6:6"}},
		{"row deleted below", &ops.RowDelete{At: ops.AtRows("Main!7:7")}, []string{"Main!A6", "Main!C3", "Main!D7:D8"}, []string{"Main!7:7"}},
		{"column inserted before", colIns("Main!A:A", ops.Before), []string{"Main!B6", "Main!D3", "Main!E8:E9"}, nil},
		{"column inserted after", colIns("Main!B:B", ops.After), []string{"Main!A6", "Main!D3", "Main!E8:E9"}, nil},
		{"column deleted before", &ops.ColumnDelete{At: ops.AtCols("Main!B:B")}, []string{"Main!A6", "Main!B3", "Main!C8:C9"}, []string{"Main!B:B"}},
		{"its column deleted", &ops.ColumnDelete{At: ops.AtCols("Main!A:A")}, []string{"Main!B3", "Main!C8:C9"}, []string{"Main!A:A"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, oneCellMergeBook(), tc.spec)
				if err != nil {
					t.Fatal(err)
				}
				if out == nil {
					t.Fatalf("nothing written; parts %q", res.Parts)
				}
				if got := mergesOf(t, out); !slices.Equal(got, tc.merges) {
					t.Errorf("merges %q, want %q", got, tc.merges)
				}
				if !slices.Equal(res.Deleted, tc.deleted) {
					t.Errorf("deleted %q, want %q", res.Deleted, tc.deleted)
				}
				if bad := resultMismatches(t, in, out, res); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}

// TestOneCellMergeMovedBack: rows or columns inserted before a merge of
// one cell and deleted again leave it where it was, so the plan writes
// nothing (ruling R2).
func TestOneCellMergeMovedBack(t *testing.T) {
	for _, tc := range []struct {
		name  string
		specs []ops.Spec
	}{
		{"row 1", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Main!1:1"), Position: ops.Before}, &ops.RowDelete{At: ops.AtRows("Main!1:1")}}},
		{"three rows", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Main!2:2"), Position: ops.Before, Count: ops.Ptr(3)}, &ops.RowDelete{At: ops.AtRows("Main!2:4")}}},
		{"column A", []ops.Spec{&ops.ColumnInsert{At: ops.AtCols("Main!A:A"), Position: ops.Before}, &ops.ColumnDelete{At: ops.AtCols("Main!A:A")}}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, _, out, err := tbRun(t, oneCellMergeBook(), tc.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if len(res.Parts) != 0 || out != nil {
					t.Errorf("parts %q (saved %q), want none", res.Parts, res.Saved)
				}
				if staleOf(res) || len(res.ChangedIDs) != 0 || len(res.Deleted) != 0 {
					t.Errorf("stale-values %v, changed %q, deleted %q, want none", staleOf(res), res.ChangedIDs, res.Deleted)
				}
			})
		})
	}
}

// TestReadAllShowsSheets: readAll, the sweeps' view of read at its
// fullest, holds each sheet's cells and merges, not an error in their
// place (it once asked for a sheet by its name, which read refuses, so
// the sweeps compared the workbook summary alone and missed a dropped
// merge).
func TestReadAllShowsSheets(t *testing.T) {
	xlsxtest.Skip(t, func() {
		_, data := hlWrite(t, oneCellMergeBook())
		got := readAll(t, data)
		for _, want := range []string{`"merges":["Main!A6","Main!C3","Main!D8:D9"]`, `"A1":`} {
			if !strings.Contains(got, want) {
				t.Errorf("readAll lacks %s:\n%s", want, got)
			}
		}
	})
}
