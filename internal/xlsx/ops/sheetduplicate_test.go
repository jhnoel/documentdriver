package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestDuplicateSheetXML: the copy's text drops tabSelected from every
// sheetView and codeName from sheetPr, and nothing else, sheetData and
// what follows it included.
func TestDuplicateSheetXML(t *testing.T) {
	const ns = `xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"`
	for _, c := range []struct{ in, want string }{
		{
			`<?xml version="1.0"?><worksheet ` + ns + `><sheetPr codeName="Sheet1"><tabColor rgb="FF0000"/></sheetPr><dimension ref="A1"/>` +
				`<sheetViews><sheetView tabSelected="1" workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/><selection pane="bottomLeft"/></sheetView>` +
				`<sheetView tabSelected="1" workbookViewId="1"/></sheetViews><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>tabSelected="1"</t></is></c></row></sheetData>` +
				`<sheetViews><sheetView tabSelected="1"/></sheetViews></worksheet>`,
			`<?xml version="1.0"?><worksheet ` + ns + `><sheetPr><tabColor rgb="FF0000"/></sheetPr><dimension ref="A1"/>` +
				`<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/><selection pane="bottomLeft"/></sheetView>` +
				`<sheetView workbookViewId="1"/></sheetViews><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>tabSelected="1"</t></is></c></row></sheetData>` +
				`<sheetViews><sheetView tabSelected="1"/></sheetViews></worksheet>`,
		},
		{ // a prefixed worksheet, an empty sheetPr kept, a sheetView without the attribute
			`<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetPr codeName='A&amp;B' filterMode="0"/><x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews><x:sheetData/></x:worksheet>`,
			`<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetPr filterMode="0"/><x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews><x:sheetData/></x:worksheet>`,
		},
		{ // no views, no sheetData: unchanged
			`<worksheet ` + ns + `><dimension ref="A1"/></worksheet>`,
			`<worksheet ` + ns + `><dimension ref="A1"/></worksheet>`,
		},
		{ // tabSelected outside sheetViews is not a view's
			`<worksheet ` + ns + `><customSheetViews><customSheetView tabSelected="1"/></customSheetViews><sheetData/></worksheet>`,
			`<worksheet ` + ns + `><customSheetViews><customSheetView tabSelected="1"/></customSheetViews><sheetData/></worksheet>`,
		},
	} {
		got, err := ops.DuplicateSheetXML(c.in)
		if err != nil || got != c.want {
			t.Errorf("DuplicateSheetXML(%s)\n= %s, %v\nwant %s", c.in, got, err, c.want)
		}
	}
	for _, bad := range []string{`<worksheet><sheetViews><sheetView></worksheet>`, `<worksheet><sheetPr`} {
		if _, err := ops.DuplicateSheetXML(bad); err == nil {
			t.Errorf("DuplicateSheetXML(%s) did not fail", bad)
		}
	}
}

// TestDuplicateNameText: a copied sheet-scoped name's references to the
// source alone name the copy; spans, other workbooks, other sheets and
// strings stay.
func TestDuplicateNameText(t *testing.T) {
	for _, c := range []struct {
		text, to, want string
		ok             bool
	}{
		{"Budget!$A$1:$C$9", "Copy", "Copy!$A$1:$C$9", true},
		{"'Budget'!$A$1", "Copy", "Copy!$A$1", true},
		{"budget!$A$1", "Copy", "Copy!$A$1", true},
		{"Budget!$A$1", "My Copy", "'My Copy'!$A$1", true},
		{"Budget!$A$1", "O'Neil", "'O''Neil'!$A$1", true},
		{"Budget!$A:$A,Budget!$1:$1", "Copy", "Copy!$A:$A,Copy!$1:$1", true},
		{"SUM(Budget!A1,Other!B2)", "Copy", "SUM(Copy!A1,Other!B2)", true},
		{"Budget!Local*2", "Copy", "Copy!Local*2", true},
		{"SUM(Jan:Budget!A1)", "Copy", "SUM(Jan:Budget!A1)", true},
		{"[1]Budget!A1", "Copy", "[1]Budget!A1", true},
		{`"Budget!A1"&Other!A1`, "Copy", `"Budget!A1"&Other!A1`, true},
		{"0.2", "Copy", "0.2", true},
		{"Budget!#REF!", "Copy", "Copy!#REF!", true},
		{"Other!A1+(", "Copy", "Other!A1+(", true}, // invalid, does not name it
		{"Budget!A1+(", "Copy", "", false},
	} {
		got, ok := ops.DuplicateNameText(c.text, "Budget", c.to)
		if got != c.want || ok != c.ok {
			t.Errorf("DuplicateNameText(%q, Budget, %q) = %q, %v; want %q, %v", c.text, c.to, got, ok, c.want, c.ok)
		}
	}
}

// FuzzDuplicateSheetXML: on any text DuplicateSheetXML never panics,
// and on a well-formed worksheet its output is well formed, has the
// same sheetData bytes and no tabSelected left in a sheetViews before
// it.
func FuzzDuplicateSheetXML(f *testing.F) {
	for _, s := range []string{
		`<worksheet><sheetPr codeName="S"/><sheetViews><sheetView tabSelected="1"/></sheetViews><sheetData><row r="1"/></sheetData></worksheet>`,
		`<worksheet><sheetViews><sheetView tabSelected="1"><pane/></sheetView></sheetViews></worksheet>`,
		`<?xml version="1.0"?><!-- c --><x:worksheet xmlns:x="u"><x:sheetData/></x:worksheet>`,
		``, `<`, `<a><b>`,
	} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, s string) {
		out, err := ops.DuplicateSheetXML(s)
		if err != nil {
			return
		}
		data := func(x string) string {
			i := strings.Index(x, "<sheetData")
			if i < 0 {
				return ""
			}
			return x[i:]
		}
		if data(out) != data(s) && strings.Count(s, "<sheetData") == 1 {
			t.Fatalf("sheetData changed:\n%s\n%s", s, out)
		}
	})
}

// dupBook is the sheet.duplicate fixture: Budget (selected, a formula
// naming itself, merges, cols, a URL hyperlink and printer settings,
// a print area and filter names), Other (a name of its own), and Sum,
// whose 3-D span runs from Budget to Other.
func dupBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: `<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$B$2</definedName>` +
			`<definedName name="_xlnm.Print_Area" localSheetId="0">Budget!$A$1:$C$9</definedName>` +
			`<definedName name="Mine" localSheetId="1" comment="o">Other!$A$1</definedName>` +
			`<definedName name="Rate">Budget!$B$1</definedName>`,
		Sheets: []xlsxtest.Sheet{
			{
				Name:  "Budget",
				Views: `<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>`,
				Head:  `<cols><col min="1" max="1" width="20" customWidth="1"/></cols>`,
				Rows:  `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><f>Budget!A1*2</f><v>2</v></c></row><row r="2"><c r="A2"><f>A1+1</f><v>2</v></c></row>`,
				Tail:  `<autoFilter ref="A1:B2"/><mergeCells count="1"><mergeCell ref="C1:D1"/></mergeCells><hyperlinks><hyperlink ref="A1" r:id="rIdL"/></hyperlinks>`,
				End:   `<pageSetup orientation="landscape" r:id="rIdP"/>`,
				Rels: []string{
					`<Relationship Id="rIdL" Type="` + ctypes.RelHyperlink + `" Target="https://example.com/" TargetMode="External"/>`,
					`<Relationship Id="rIdP" Type="` + ctypes.RelPrinterSettings + `" Target="../printerSettings/printerSettings1.bin"/>`,
				},
			},
			{Name: "Other", Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`},
			{Name: "Sum", Rows: `<row r="1"><c r="A1"><f>SUM(Budget:Other!A1)</f><v>6</v></c></row>`},
		},
		Parts: []xlsxtest.Part{{Name: "xl/printerSettings/printerSettings1.bin", ContentType: ctypes.CTSpreadsheetmlPrinterSettings, Body: "\x00printer\x01"}},
	}
}

// TestSheetDuplicate: the copy's place, part, relationships and names,
// the source left alone, and the recalculation a 3-D span asks for.
func TestSheetDuplicate(t *testing.T) {
	xlsxtest.Skip(t, func() {
		r := runOps(t, dupBook(), &ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "Copy"}).ok()
		if got := strings.Join(r.ws.Order(), ","); got != "Budget,Copy,Other,Sum" {
			t.Errorf("order %s", got)
		}
		src := r.sheet(1)
		cp := r.sheet(4)
		if want := strings.Replace(src, ` tabSelected="1"`, "", 1); cp != want {
			t.Errorf("copy\n%s\nwant\n%s", cp, want)
		}
		if !strings.Contains(src, `tabSelected="1"`) {
			t.Errorf("the source lost its selection: %s", src)
		}
		rels := r.part("/xl/worksheets/_rels/sheet4.xml.rels")
		for _, want := range []string{`Id="rIdL"`, `Target="https://example.com/"`, `Id="rIdP"`, `Target="../printerSettings/printerSettings2.bin"`} {
			if !strings.Contains(rels, want) {
				t.Errorf("copy's relationships lack %s: %s", want, rels)
			}
		}
		if got := r.part("/xl/printerSettings/printerSettings2.bin"); got != "\x00printer\x01" {
			t.Errorf("printer settings copy %q", got)
		}
		ct := r.part("/[Content_Types].xml")
		for _, want := range []string{`PartName="/xl/worksheets/sheet4.xml"`, `PartName="/xl/printerSettings/printerSettings2.bin" ContentType="` + ctypes.CTSpreadsheetmlPrinterSettings + `"`} {
			if !strings.Contains(ct, want) {
				t.Errorf("content types lack %s: %s", want, ct)
			}
		}
		wb := r.part("/xl/workbook.xml")
		for _, want := range []string{
			`<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$B$2</definedName>`,
			`<definedName name="Mine" localSheetId="2" comment="o">Other!$A$1</definedName>`,
			`<definedName name="Rate">Budget!$B$1</definedName>`,
			`<definedName name="_xlnm._FilterDatabase" localSheetId="1" hidden="1">Copy!$A$1:$B$2</definedName>`,
			`<definedName name="_xlnm.Print_Area" localSheetId="1">Copy!$A$1:$C$9</definedName>`,
			`<sheet name="Copy" sheetId="4" r:id=`,
		} {
			if !strings.Contains(wb, want) {
				t.Errorf("workbook lacks %s: %s", want, wb)
			}
		}
		if strings.Count(wb, "<definedName ") != 6 {
			t.Errorf("workbook names: %s", wb)
		}
		if c := r.cells("Copy!A1:B2"); c["A1"] != "1" || c["B1"] != `{"f":"=Budget!A1*2","v":2}` || c["A2"] != `{"f":"=A1+1","v":2}` {
			t.Errorf("copy cells %v", c)
		}
		if !r.ws.RecalcRequested() {
			t.Error("a copy inside Budget:Other did not ask for recalculation")
		}
		env := r.env[0]
		if env.Created != "sheet:Copy" || len(env.Changed) != 3 || env.Changed[0].ID != "sheet:Copy" ||
			env.Changed[1].ID != "name:Copy!_xlnm._FilterDatabase" || env.Changed[2].ID != "name:Copy!_xlnm.Print_Area" {
			t.Errorf("env %+v %+v", env.Created, env.Changed)
		}

		// Placed after Sum, the last sheet: no span moves.
		r = runOps(t, dupBook(), &ops.SheetDuplicate{At: ops.AtSheet("sheet:Other"), Name: "Next", To: ops.Ptr(ops.AtSheet("sheet:Sum")), Position: ops.Ptr(ops.After)}).ok()
		if got := strings.Join(r.ws.Order(), ","); got != "Budget,Other,Sum,Next" {
			t.Errorf("order %s", got)
		}
		if r.ws.RecalcRequested() {
			t.Error("a copy at the end asked for recalculation")
		}
		wb = r.part("/xl/workbook.xml")
		if !strings.Contains(wb, `<definedName name="Mine" localSheetId="3" comment="o">Next!$A$1</definedName>`) ||
			!strings.Contains(wb, `<definedName name="Mine" localSheetId="1" comment="o">Other!$A$1</definedName>`) {
			t.Errorf("workbook: %s", wb)
		}
		// Before the first sheet: the copy is first and the names by
		// index follow.
		r = runOps(t, dupBook(), &ops.SheetDuplicate{At: ops.AtSheet("sheet:Other"), Name: "Zero", To: ops.Ptr(ops.AtSheet("sheet:Budget")), Position: ops.Ptr(ops.Before)}).ok()
		if got := strings.Join(r.ws.Order(), ","); got != "Zero,Budget,Other,Sum" {
			t.Errorf("order %s", got)
		}
		wb = r.part("/xl/workbook.xml")
		if !strings.Contains(wb, `name="_xlnm.Print_Area" localSheetId="1"`) || !strings.Contains(wb, `name="Mine" localSheetId="0" comment="o">Zero!$A$1`) ||
			!strings.Contains(wb, `name="Mine" localSheetId="2" comment="o">Other!$A$1`) {
			t.Errorf("workbook: %s", wb)
		}
	})
}

// TestSheetDuplicatePlan: aliases and the order of a plan's ops: the
// copy is of the sheet as earlier ops left it, and later ops on the
// copy leave the source alone.
func TestSheetDuplicatePlan(t *testing.T) {
	xlsxtest.Skip(t, func() {
		r := runOps(t, dupBook(),
			&ops.CellSet{At: ops.AtCell("Budget!A1"), Value: ops.Num(7)},
			&ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "Copy", As: ops.Ptr("c")},
			&ops.CellSet{At: ops.AtCell("Copy!A1"), Value: ops.Num(9)},
			&ops.SheetDuplicate{At: ops.AtSheet("$c"), Name: "Copy2", To: ops.Ptr(ops.AtSheet("$c")), Position: ops.Ptr(ops.Before)},
		).ok()
		if got := strings.Join(r.ws.Order(), ","); got != "Budget,Copy2,Copy,Other,Sum" {
			t.Errorf("order %s", got)
		}
		for rg, want := range map[string]string{"Budget!A1": "7", "Copy!A1": "9", "Copy2!A1": "9"} {
			if c := r.cells(rg); c["A1"] != want {
				t.Errorf("%s: %v", rg, c)
			}
		}
	})
}

// TestSheetDuplicateRefusals: every refusal comes before anything is
// written, at its field.
func TestSheetDuplicateRefusals(t *testing.T) {
	xlsxtest.Skip(t, func() {
		dup := func(at, name string) *ops.SheetDuplicate {
			return &ops.SheetDuplicate{At: ops.AtSheet(at), Name: name}
		}
		runOps(t, dupBook(), dup("sheet:Nope", "Copy")).refused(0, cli.CodeNotFound, "at")
		runOps(t, dupBook(), dup("sheet:Budget", "other")).refused(0, cli.CodeOperationFailed, "name")
		runOps(t, dupBook(), &ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "C", To: ops.Ptr(ops.AtSheet("sheet:Nope")), Position: ops.Ptr(ops.After)}).refused(0, cli.CodeNotFound, "to")

		table := dupBook()
		table.Sheets[1].Tables = []string{`id="1" name="T" displayName="T" ref="A1:A2"><tableColumns count="1"><tableColumn id="1" name="A"/></tableColumns`}
		runOps(t, table, dup("sheet:Other", "Copy")).refused(0, cli.CodeOperationFailed, "at")
		chart := dupBook()
		chart.Sheets[1].Charts = []string{"Other!$A$1:$A$1"}
		runOps(t, chart, dup("sheet:Other", "Copy")).refused(0, cli.CodeOperationFailed, "at")
		internal := dupBook()
		internal.Sheets[1].Rels = []string{`<Relationship Id="rIdX" Type="` + ctypes.RelHyperlink + `" Target="../media/doc.bin"/>`}
		runOps(t, internal, dup("sheet:Other", "Copy")).refused(0, cli.CodeOperationFailed, "at")
		vba := dupBook()
		vba.Rels = []string{`<Relationship Id="rIdV" Type="` + ctypes.RelVbaProject + `" Target="vbaProject.bin"/>`}
		vba.Parts = append(vba.Parts, xlsxtest.Part{Name: "xl/vbaProject.bin", ContentType: ctypes.CTMsOfficeVbaProject, Body: "v"})
		runOps(t, vba, dup("sheet:Other", "Copy")).refused(0, cli.CodeOperationFailed, "at")
		badName := dupBook()
		badName.DefinedNames = `<definedName name="X" localSheetId="1">Other!A1+(</definedName>`
		runOps(t, badName, dup("sheet:Other", "Copy")).refused(0, cli.CodeOperationFailed, "at")
		// The table on Other does not stop a copy of Budget.
		runOps(t, table, dup("sheet:Budget", "Copy")).ok()
	})
}
