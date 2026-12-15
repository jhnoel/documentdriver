package apply

import (
	"errors"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Ruling B52 (task T50): within a plan the grid's edge cuts nothing.
// Formatting an insert pushes past the last row or column is held and
// comes back when a later op of the plan pulls the edge back; only what
// is still past the grid when the plan ends is cut, and it is listed in
// deleted only where the output differs. A value or a formula pushed
// past the edge still refuses, at that op.

// heldBook is sheet S with A1 holding 1, cols head and rows rows after
// row 1 (XFs 0 and 1).
func heldBook(head, rows string) xlsxtest.Book {
	return xlsxtest.Book{XFs: []int{0, 0}, Sheets: []xlsxtest.Sheet{{Name: "S", Head: head, Rows: `<row r="1"><c r="A1"><v>1</v></c></row>` + rows}}}
}

// sheetXML returns the worksheet part of S in the package data.
func sheetXML(t *testing.T, data []byte) string {
	t.Helper()
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	return string(parts["xl/worksheets/sheet1.xml"])
}

// TestEdgeHeld holds the T50 rows: what each plan writes, what the
// sheet holds after it, and what deleted lists.
func TestEdgeHeld(t *testing.T) {
	const (
		runToEdge = `<cols><col min="5" max="16384" width="9" customWidth="1"/></cols>`
		edgeOnly  = `<cols><col min="16384" max="16384" width="30" customWidth="1"/></cols>`
		styledRow = `<row r="1048576" s="1" customFormat="1"/>`
		emptyRow  = `<row r="1048576"/>`
		styleCell = `<row r="1048576"><c r="A1048576" s="1"/></row>`
	)
	colIns := func(at string, n int) ops.Spec {
		return &ops.ColumnInsert{At: ops.AtCols(at), Position: ops.Before, Count: ops.Ptr(n)}
	}
	colDel := func(at string) ops.Spec { return &ops.ColumnDelete{At: ops.AtCols(at)} }
	rowIns := func(at string) ops.Spec { return &ops.RowInsert{At: ops.AtRows(at), Position: ops.Before} }
	rowDel := func(at string) ops.Spec { return &ops.RowDelete{At: ops.AtRows(at)} }
	for _, tc := range []struct {
		name       string
		head, rows string
		specs      []ops.Spec
		// nothing: the plan writes no part; else has and lacks are
		// texts the written sheet holds and does not hold.
		nothing    bool
		has, lacks []string
		deleted    []string
	}{
		{"run to the edge, insert", runToEdge, "", []ops.Spec{colIns("S!C:C", 1)}, false,
			[]string{`<col min="6" max="16384" width="9" customWidth="1"/>`}, nil, nil},
		{"run to the edge, insert and delete", runToEdge, "", []ops.Spec{colIns("S!C:C", 1), colDel("S!C:C")}, true, nil, nil, nil},
		{"run to the edge, two inserts and one delete", runToEdge, "", []ops.Spec{colIns("S!C:C", 1), colIns("S!C:C", 1), colDel("S!C:C")}, false,
			[]string{`<col min="6" max="16384" width="9" customWidth="1"/>`}, nil, nil},
		{"col at the edge only, insert", edgeOnly, "", []ops.Spec{colIns("S!C:C", 1)}, false,
			nil, []string{`<col `, `<cols`}, []string{"S!XFD:XFD"}},
		{"col at the edge only, insert and delete", edgeOnly, "", []ops.Spec{colIns("S!C:C", 1), colDel("S!C:C")}, true, nil, nil, nil},
		{"col at the edge only, back, then formatted", edgeOnly, "", []ops.Spec{colIns("S!C:C", 1), colDel("S!C:C"), &ops.ColumnFormat{At: ops.AtCols("S!XFD:XFD"), Width: ops.Ptr(12.0)}}, false,
			[]string{`max="16384"`}, []string{`width="30"`}, nil},
		{"col at the edge only, insert at C, delete at D", edgeOnly, `<row r="2"><c r="C2"><v>3</v></c></row>`, []ops.Spec{colIns("S!C:C", 1), colDel("S!D:D")}, false,
			[]string{`<cols><col min="16384" max="16384" width="30" customWidth="1"/></cols>`}, []string{`<v>3</v>`}, []string{"S!C:C"}},
		{"col at the edge only, two inserts and one delete", edgeOnly, "", []ops.Spec{colIns("S!C:C", 1), colIns("S!C:C", 1), colDel("S!C:C")}, false,
			nil, []string{`<col `}, []string{"S!XFD:XFD"}},
		{"styled last row, insert", "", styledRow, []ops.Spec{rowIns("S!1:1")}, false,
			nil, []string{`1048576`}, []string{"S!1048576:1048576"}},
		{"styled last row, insert and delete", "", styledRow, []ops.Spec{rowIns("S!1:1"), rowDel("S!1:1")}, true, nil, nil, nil},
		{"empty last row, insert", "", emptyRow, []ops.Spec{rowIns("S!1:1")}, false,
			nil, []string{`1048576`}, nil},
		{"empty last row, insert and delete", "", emptyRow, []ops.Spec{rowIns("S!1:1"), rowDel("S!1:1")}, true, nil, nil, nil},
		{"style-only cell in the last row, insert", "", styleCell, []ops.Spec{rowIns("S!1:1")}, false,
			nil, []string{`1048576`}, []string{"S!1048576:1048576"}},
		{"style-only cell in the last row, insert and delete", "", styleCell, []ops.Spec{rowIns("S!1:1"), rowDel("S!1:1")}, true, nil, nil, nil},
		{"style-only cell at XFD, insert and delete", "", `<row r="3"><c r="B3"><v>2</v></c><c r="XFD3" s="1"/></row>`,
			[]ops.Spec{colIns("S!A:A", 1), colDel("S!A:A")}, true, nil, nil, nil},
		{"held row follows a column edit", "", `<row r="1048576" s="1" customFormat="1"><c r="C1048576" s="1"/></row>`,
			[]ops.Spec{rowIns("S!1:1"), colIns("S!A:A", 1), rowDel("S!1:1"), colDel("S!A:A")}, true, nil, nil, nil},
		{"held row comes back moved", "", `<row r="1048576" s="1" customFormat="1"><c r="C1048576" s="1"/></row>`,
			[]ops.Spec{rowIns("S!1:1"), colIns("S!A:A", 1), rowDel("S!1:1")}, false,
			[]string{`<row r="1048576" s="1" customFormat="1"><c r="D1048576" s="1"/></row>`}, nil, nil},
		{"held cell follows a row edit", "", `<row r="3"><c r="B3"><v>2</v></c><c r="XFD3" s="1"/></row>`,
			[]ops.Spec{colIns("S!A:A", 1), rowIns("S!1:1"), rowDel("S!1:1"), colDel("S!A:A")}, true, nil, nil, nil},
		{"held cell comes back in its moved row", "", `<row r="3"><c r="B3"><v>2</v></c><c r="XFD3" s="1"/></row>`,
			[]ops.Spec{colIns("S!A:A", 1), rowIns("S!1:1"), colDel("S!A:A")}, false,
			[]string{`<row r="4"><c r="B4"><v>2</v></c><c r="XFD4" s="1"/></row>`}, nil, nil},
		{"style-only cell at XFD, insert", "", `<row r="3"><c r="B3"><v>2</v></c><c r="XFD3" s="1"/></row>`,
			[]ops.Spec{colIns("S!A:A", 1)}, false, []string{`<c r="C3"><v>2</v></c></row>`}, []string{`XFD3`}, []string{"S!XFD:XFD"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, heldBook(tc.head, tc.rows), tc.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if tc.nothing {
					if len(res.Parts) != 0 || out != nil || staleOf(res) || len(res.ChangedIDs) != 0 || len(res.Deleted) != 0 {
						t.Errorf("parts %q, stale-values %v, changed %q, deleted %q; want nothing written", res.Parts, staleOf(res), res.ChangedIDs, res.Deleted)
					}
					return
				}
				if out == nil || !slices.Contains(res.Parts, "/xl/worksheets/sheet1.xml") {
					t.Fatalf("parts %q, want the sheet written", res.Parts)
				}
				x := sheetXML(t, out)
				for _, want := range tc.has {
					if !strings.Contains(x, want) {
						t.Errorf("sheet lacks %s:\n%s", want, x)
					}
				}
				for _, bad := range tc.lacks {
					if strings.Contains(x, bad) {
						t.Errorf("sheet holds %s:\n%s", bad, x)
					}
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

// TestEdgeValueRefuses: a value in the last row pushed past it refuses
// at the insert, even when a later op of the plan would bring it back.
func TestEdgeValueRefuses(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := heldBook("", `<row r="1048576"><c r="A1048576"><v>5</v></c></row>`)
		_, _, _, err := tbRun(t, b, &ops.RowInsert{At: ops.AtRows("S!1:1"), Position: ops.Before}, &ops.RowDelete{At: ops.AtRows("S!1:1")})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0].at" {
			t.Errorf("err %v, want operation_failed at ops[0].at", err)
		}
	})
}
