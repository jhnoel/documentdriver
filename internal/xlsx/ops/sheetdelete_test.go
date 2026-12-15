package ops_test

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// deleteBook is Jan, Gone (active, with a table, a chart of its own data,
// a formula and two scoped names around it) and Sum, whose formulas,
// conditional format and names read Gone in each way sheet.delete
// rewrites.
func deleteBook() xlsxtest.Book {
	return xlsxtest.Book{
		ActiveTab: 1,
		DefinedNames: `<definedName name="Rate">Gone!$A$1</definedName>` +
			`<definedName name="L" localSheetId="1">Gone!$A$1</definedName>` +
			`<definedName name="M" localSheetId="2">Sum!$A$1</definedName>` +
			`<definedName name="Kept">Jan!$A$1</definedName>`,
		CalcChain: `<c r="A2" i="2"/>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "Jan", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			{Name: "Gone",
				Rows:   `<row r="1"><c r="A1"><v>2</v></c></row><row r="2"><c r="A2"><f>A1*2</f><v>4</v></c></row>`,
				Tables: []string{`<table id="1" name="Sales" displayName="Sales" ref="B1:B3"><autoFilter ref="B1:B3"/><tableColumns count="1"><tableColumn id="1" name="Qty"/></tableColumns></table>`},
				Charts: []string{"Gone!$A$1:$A$2"}},
			{Name: "Sum",
				Rows: `<row r="1"><c r="A1"><f>Gone!A1+1</f><v>3</v></c></row>` +
					`<row r="2"><c r="A2"><f>SUM(Jan:Gone!A1)</f><v>3</v></c></row>` +
					`<row r="3"><c r="A3"><f>SUM(Sales[Qty])</f><v>0</v></c></row>` +
					`<row r="4"><c r="A4"><f>Jan!A1</f><v>1</v></c></row>`,
				Tail: `<conditionalFormatting sqref="A1"><cfRule type="expression" priority="1"><formula>Gone!$A$1&gt;0</formula></cfRule></conditionalFormatting>`},
		},
	}
}

// TestSheetDelete deletes Gone from deleteBook and checks every rule of
// sheet.delete's Run doc.
func TestSheetDelete(t *testing.T) {
	xlsxtest.Skip(t, func() {
		r := runOps(t, deleteBook(), &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}).ok()
		if got := strings.Join(r.ws.Order(), ","); got != "Jan,Sum" {
			t.Errorf("order %s", got)
		}
		sum := r.sheet(3)
		for _, want := range []string{
			`<f>#REF!+1</f>`, `<f>SUM(Jan!A1)</f>`, `<f>SUM(#REF!)</f>`, `<f>Jan!A1</f>`,
			`<formula>#REF!&gt;0</formula>`,
		} {
			if !strings.Contains(sum, want) {
				t.Errorf("Sum lacks %s: %s", want, sum)
			}
		}
		wb, _ := r.ws.WorkbookTree()
		s := string(wb.Bytes())
		for _, want := range []string{
			`<definedName name="Rate">#REF!</definedName>`,
			`<definedName name="M" localSheetId="1">Sum!$A$1</definedName>`,
			`<definedName name="Kept">Jan!$A$1</definedName>`,
			`activeTab="1"`, // Gone was active: Sum takes its place
		} {
			if !strings.Contains(s, want) {
				t.Errorf("workbook lacks %s: %s", want, s)
			}
		}
		if strings.Contains(s, `name="L"`) || strings.Contains(s, `name="Gone"`) {
			t.Errorf("workbook keeps Gone or its name: %s", s)
		}
		for _, gone := range []string{
			"/xl/worksheets/sheet2.xml", "/xl/worksheets/_rels/sheet2.xml.rels",
			"/xl/tables/table1.xml", "/xl/drawings/drawing1.xml", "/xl/drawings/_rels/drawing1.xml.rels",
			"/xl/charts/chart1.xml",
		} {
			if r.pkg.Has(gone) {
				t.Errorf("%s is still in the package", gone)
			}
		}
		if rels := r.part("/xl/_rels/workbook.xml.rels"); strings.Contains(rels, "sheet2.xml") {
			t.Errorf("the workbook still relates to sheet2: %s", rels)
		}
		if ct := r.part("/[Content_Types].xml"); strings.Contains(ct, "sheet2.xml") || strings.Contains(ct, "chart1.xml") {
			t.Errorf("content types keep deleted parts: %s", ct)
		}
		if !strings.Contains(r.sheet(3), `tabSelected="1"`) {
			t.Errorf("Sum, now active, is not selected: %s", r.sheet(3))
		}
		env := r.env[0]
		if want := []string{"sheet:Gone", "name:Gone!L"}; !slices.Equal(env.Deleted, want) {
			t.Errorf("deleted %v, want %v", env.Deleted, want)
		}
		for _, want := range []string{"Sum!A1", "Sum!A3", "name:Rate"} {
			if !slices.Contains(env.RefErrors, want) {
				t.Errorf("ref errors %v lack %s", env.RefErrors, want)
			}
		}
		// The conditional format on Sum!A1 is named by its first area
		// (hunt 6 #9; it was sheet:Sum), beside the cell A1 itself.
		if n := strings.Count(strings.Join(env.RefErrors, " ")+" ", "Sum!A1 "); n != 2 {
			t.Errorf("ref errors %v: Sum!A1 %d times, want the cell and the conditional format", env.RefErrors, n)
		}
		if !slices.Equal(env.Removed, []string{"Gone"}) {
			t.Errorf("removed %v", env.Removed)
		}
		if !r.ws.RecalcRequested() {
			t.Error("deleting a sheet other formulas read did not ask for recalculation")
		}
	})
}

// TestSheetDeleteViewsAndRecalc checks where the active tab goes when
// the sheet after the deleted one is hidden, that a 3-D span losing a
// middle sheet asks for recalculation with its text kept, and that
// deleting a sheet nothing reads asks for none.
func TestSheetDeleteViewsAndRecalc(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			ActiveTab: 1,
			Sheets: []xlsxtest.Sheet{
				{Name: "Jan", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
				{Name: "Gone", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
				{Name: "Hid", State: "hidden"},
				{Name: "Mar", Rows: `<row r="1"><c r="A1"><v>3</v></c></row>`},
				{Name: "Sum", Rows: `<row r="1"><c r="A1"><f>SUM(Jan:Mar!A1)</f><v>6</v></c></row>`},
			},
		}
		r := runOps(t, b, &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}).ok()
		wb, _ := r.ws.WorkbookTree()
		// Jan Hid Mar Sum: Hid took Gone's place but is hidden, so Mar.
		if s := string(wb.Bytes()); !strings.Contains(s, `activeTab="2"`) {
			t.Errorf("workbook: %s", s)
		}
		if !strings.Contains(r.sheet(4), `tabSelected="1"`) {
			t.Errorf("Mar is not selected: %s", r.sheet(4))
		}
		if !strings.Contains(r.sheet(5), `<f>SUM(Jan:Mar!A1)</f>`) || !r.ws.RecalcRequested() {
			t.Errorf("a span that lost Gone: recalc %v, %s", r.ws.RecalcRequested(), r.sheet(5))
		}
		if len(r.env[0].RefErrors) != 0 {
			t.Errorf("ref errors %v", r.env[0].RefErrors)
		}
		r = runOps(t, b, &ops.SheetDelete{At: ops.AtSheet("sheet:Sum")}).ok()
		if r.ws.RecalcRequested() {
			t.Error("deleting a sheet nothing reads asked for recalculation")
		}
		wb, _ = r.ws.WorkbookTree()
		if s := string(wb.Bytes()); !strings.Contains(s, `activeTab="1"`) {
			t.Errorf("an active tab before the deleted sheet moved: %s", s)
		}
	})
}

// TestSheetDeleteRefusals checks the refusals that the fixtures can
// build: not_found, the only and the last visible sheet, a chart on
// another sheet that reads the sheet, and a function qualified by it.
func TestSheetDeleteRefusals(t *testing.T) {
	xlsxtest.Skip(t, func() {
		del := &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}
		runOps(t, deleteBook(), &ops.SheetDelete{At: ops.AtSheet("sheet:Nope")}).refused(0, cli.CodeNotFound, "at")
		one := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Gone"}}}
		runOps(t, one, del).refused(0, cli.CodeOperationFailed, "at")
		lastVisible := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Gone"}, {Name: "H", State: "hidden"}}}
		runOps(t, lastVisible, del).refused(0, cli.CodeOperationFailed, "at")
		chartElsewhere := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Gone", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			{Name: "Report", Charts: []string{"Gone!$A$1"}},
		}}
		runOps(t, chartElsewhere, del).refused(0, cli.CodeOperationFailed, "at")
		chartElsewhere.Sheets[1].Charts = []string{"Report!$A$1"}
		runOps(t, chartElsewhere, del).ok()
		macro := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Gone"},
			{Name: "Use", Rows: `<row r="1"><c r="A1"><f>Gone!MyFn(1)</f><v>1</v></c></row>`},
		}}
		runOps(t, macro, del).refused(0, cli.CodeOperationFailed, "at")
	})
}
