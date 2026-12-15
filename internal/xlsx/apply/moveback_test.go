package apply

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Moved and moved back (rulings R2): a row or column inserted and the
// same rows or columns deleted again in one plan leave what read shows
// as it was, so the plan writes nothing: no part, no fullCalcOnLoad, no
// stale-values hazard, nothing changed or deleted. Every structure the
// shift adjusts is in the book: cells, row attributes, cols, merges,
// conditional formats, validations, hyperlinks, an autofilter, a table,
// defined names and formulas on the sheet and on another sheet,
// including ranges that span the moved rows and columns.

// movebackBook is the workbook of the moved-and-moved-back rows:
//
//   - Main: values in A1:E8 (row 4 with a custom height), cols B:C
//     widened, G1 =SUM(A2:A6) and G2 =A3*2+$B$4, a shared formula
//     H2:H4 (=A2+1), I3 =IF(A4>0,"a b","") stored with &gt; and a
//     CRLF in its string (a shift writes > and the processor reads an
//     LF, so moved back it reads the same in other bytes), merges A7:B7, a conditional format on A2:B5 and a
//     validation on C2:C5, a hyperlink on D3 to Main!A1, an autofilter
//     on A1:E6 and the table TM on D1:E5 (header c, d), in a dimension
//     that is stale (A1:E8 though G1:H4 hold cells).
//   - Ref: formulas that read Main!A4, Main!A2:A6, Main!B:B and
//     Main!3:3, and E1 =IF(Main!A4>0,1,0) stored with &gt;, in a stale dimension (A1:B1 though A1:E1 hold cells,
//     so a shift that rewrites C1 and D1 widens it).
//   - Two: values in A1:C4, the second sheet a plan moves.
//
// The defined names: Span (Main!$A$2:$A$6), Cell (scope Main,
// Main!$B$4) and Whole (Main!$C:$C). calcPr has no fullCalcOnLoad.
func movebackBook() xlsxtest.Book {
	is := func(ref, s string) string { return `<c r="` + ref + `" t="inlineStr"><is><t>` + s + `</t></is></c>` }
	v := func(ref, n string) string { return `<c r="` + ref + `"><v>` + n + `</v></c>` }
	rows := `<row r="1">` + is("A1", "a") + is("B1", "b") + v("C1", "0") + is("D1", "c") + is("E1", "d") +
		`<c r="G1"><f>SUM(A2:A6)</f><v>20</v></c></row>`
	for _, n := range []string{"2", "3", "4", "5", "6", "7", "8"} {
		attrs := ""
		if n == "4" {
			attrs = ` ht="30" customHeight="1"`
		}
		rows += `<row r="` + n + `"` + attrs + `>` + v("A"+n, n) + v("B"+n, n) + v("C"+n, n) + v("D"+n, n) + v("E"+n, n)
		switch n {
		case "2":
			rows += `<c r="G2"><f>A3*2+$B$4</f><v>10</v></c><c r="H2"><f t="shared" ref="H2:H4" si="0">A2+1</f><v>3</v></c>`
		case "3", "4":
			rows += `<c r="H` + n + `"><f t="shared" si="0"/><v>` + n + `</v></c>`
			if n == "3" {
				rows += "<c r=\"I3\" t=\"str\"><f>IF(A4&gt;0,\"a\r\nb\",\"\")</f><v>a\nb</v></c>"
			}
		}
		rows += `</row>`
	}
	return xlsxtest.Book{
		DefinedNames: `<definedName name="Cell" localSheetId="0">Main!$B$4</definedName>` +
			`<definedName name="Span">Main!$A$2:$A$6</definedName>` +
			`<definedName name="Whole">Main!$C:$C</definedName>`,
		CalcPr: `<calcPr calcId="191029"/>`,
		Dxfs:   []string{`<dxf><font><b/></font></dxf>`},
		Sheets: []xlsxtest.Sheet{
			{Name: "Main", Dimension: "A1:E8",
				Head: `<cols><col min="2" max="3" width="14" customWidth="1"/></cols>`,
				Rows: rows,
				Tail: `<autoFilter ref="A1:E6"/><mergeCells count="1"><mergeCell ref="A7:B7"/></mergeCells>` +
					`<conditionalFormatting sqref="A2:B5"><cfRule type="expression" dxfId="0" priority="1"><formula>A2&gt;$B$4</formula></cfRule></conditionalFormatting>` +
					`<dataValidations count="1"><dataValidation type="whole" allowBlank="1" sqref="C2:C5"><formula1>0</formula1><formula2>B4</formula2></dataValidation></dataValidations>` +
					`<hyperlinks><hyperlink ref="D3" location="Main!A1" display="top"/></hyperlinks>`,
				Tables: []string{`<table id="1" name="TM" displayName="TM" ref="D1:E5" totalsRowShown="0"><autoFilter ref="D1:E5"/><tableColumns count="2"><tableColumn id="1" name="c"/><tableColumn id="2" name="d"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}},
			{Name: "Ref", Dimension: "A1:B1",
				Rows: `<row r="1"><c r="A1"><f>Main!A4</f><v>4</v></c><c r="B1"><f>SUM(Main!A2:A6)</f><v>20</v></c>` +
					`<c r="C1"><f>SUM(Main!B:B)</f><v>35</v></c><c r="D1"><f>SUM(Main!3:3)</f><v>15</v></c>` +
					`<c r="E1"><f>IF(Main!A4&gt;0,1,0)</f><v>1</v></c></row>`},
			{Name: "Two", Dimension: "A1:C4", Rows: xlsxtest.Grid(4, 3)},
		},
	}
}

// TestMovedBackWritesNothing: each plan moves rows or columns and moves
// them back, so it writes no part, reports no stale-values and lists
// nothing changed or deleted.
func TestMovedBackWritesNothing(t *testing.T) {
	rowIns := func(at string, pos ops.Position, n int) ops.Spec {
		return &ops.RowInsert{At: ops.AtRows(at), Position: pos, Count: ops.Ptr(n)}
	}
	colIns := func(at string, pos ops.Position, n int) ops.Spec {
		return &ops.ColumnInsert{At: ops.AtCols(at), Position: pos, Count: ops.Ptr(n)}
	}
	rowDel := func(at string) ops.Spec { return &ops.RowDelete{At: ops.AtRows(at)} }
	colDel := func(at string) ops.Spec { return &ops.ColumnDelete{At: ops.AtCols(at)} }
	for _, tc := range []struct {
		name  string
		specs []ops.Spec
	}{
		{"row inside every range", []ops.Spec{rowIns("Main!3:3", ops.Before, 1), rowDel("Main!3:3")}},
		{"row inserted after", []ops.Spec{rowIns("Main!3:3", ops.After, 1), rowDel("Main!4:4")}},
		{"row 1", []ops.Spec{rowIns("Main!1:1", ops.Before, 1), rowDel("Main!1:1")}},
		{"three rows", []ops.Spec{rowIns("Main!2:2", ops.Before, 3), rowDel("Main!2:4")}},
		{"three rows deleted one at a time", []ops.Spec{rowIns("Main!4:4", ops.Before, 3), rowDel("Main!4:4"), rowDel("Main!5:5"), rowDel("Main!4:4")}},
		{"column inside every range", []ops.Spec{colIns("Main!B:B", ops.Before, 1), colDel("Main!B:B")}},
		{"column A", []ops.Spec{colIns("Main!A:A", ops.Before, 1), colDel("Main!A:A")}},
		{"three columns", []ops.Spec{colIns("Main!C:C", ops.After, 3), colDel("Main!D:F")}},
		{"row and column nested", []ops.Spec{rowIns("Main!3:3", ops.Before, 1), colIns("Main!B:B", ops.Before, 1),
			colDel("Main!B:B"), rowDel("Main!3:3")}},
		{"two sheets", []ops.Spec{rowIns("Main!3:3", ops.Before, 1), rowIns("Two!2:2", ops.Before, 2),
			rowDel("Main!3:3"), rowDel("Two!2:3")}},
		{"the sheet the formulas are on", []ops.Spec{rowIns("Ref!1:1", ops.Before, 1), rowDel("Ref!1:1")}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, _, out, err := tbRun(t, movebackBook(), tc.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if len(res.Parts) != 0 || out != nil {
					t.Errorf("parts %q (saved %q), want none", res.Parts, res.Saved)
				}
				if staleOf(res) {
					t.Error("stale-values reported")
				}
				if len(res.ChangedIDs) != 0 || len(res.Deleted) != 0 {
					t.Errorf("changed %q deleted %q, want none", res.ChangedIDs, res.Deleted)
				}
			})
		})
	}
}

// TestMovedElsewhereWrites: an insert and a delete of different rows or
// columns move content, so the plan still writes the sheet and asks for
// recalculation.
func TestMovedElsewhereWrites(t *testing.T) {
	for _, tc := range []struct {
		name  string
		specs []ops.Spec
	}{
		{"row", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Main!3:3"), Position: ops.Before}, &ops.RowDelete{At: ops.AtRows("Main!8:8")}}},
		{"column", []ops.Spec{&ops.ColumnInsert{At: ops.AtCols("Main!B:B"), Position: ops.Before}, &ops.ColumnDelete{At: ops.AtCols("Main!A:A")}}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, in, out, err := tbRun(t, movebackBook(), tc.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if out == nil || !slices.Contains(res.Parts, "/xl/worksheets/sheet1.xml") {
					t.Fatalf("parts %q, want Main's sheet written", res.Parts)
				}
				if !staleOf(res) {
					t.Error("no stale-values")
				}
				if bad := resultMismatches(t, in, out, res); len(bad) > 0 {
					t.Errorf("result disagrees with read: %q", bad)
				}
			})
		})
	}
}
