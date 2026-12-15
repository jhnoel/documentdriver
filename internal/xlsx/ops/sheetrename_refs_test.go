package ops_test

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// renameRefsBook is a workbook whose second sheet, Other, reads sheet
// "Old Name" from places outside the cell formulas: tail is Other's
// markup after sheetData, end its markup after pageMargins, tables its
// table parts.
func renameRefsBook(tail, end string, tables ...string) xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Old Name", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
		{Name: "Other", Tail: tail, End: end, Tables: tables},
	}}
}

// renameToNew is the op the tests run: "Old Name" becomes "New".
func renameToNew() *ops.SheetRename {
	return &ops.SheetRename{At: ops.AtSheet("sheet:Old Name"), Name: "New"}
}

// TestSheetRenameTableFormulas checks that a table's calculated-column
// and totals-row formulas that name the renamed sheet are rewritten in
// the table part, and counted on the table's sheet.
func TestSheetRenameTableFormulas(t *testing.T) {
	table := `<table id="1" name="T1" displayName="T1" ref="A1:B3" totalsRowCount="1"><tableColumns count="2">` +
		`<tableColumn id="1" name="A"><calculatedColumnFormula>'Old Name'!A1*2</calculatedColumnFormula></tableColumn>` +
		`<tableColumn id="2" name="B" totalsRowFunction="custom"><totalsRowFormula>SUM('old name'!B1:B3)+T1[[#Totals],[A]]</totalsRowFormula></tableColumn>` +
		`</tableColumns></table>`
	r := runOps(t, renameRefsBook("", "", table), renameToNew()).ok()
	got := r.part("/xl/tables/table1.xml")
	for _, want := range []string{
		`<calculatedColumnFormula>New!A1*2</calculatedColumnFormula>`,
		`<totalsRowFormula>SUM(New!B1:B3)+T1[[#Totals],[A]]</totalsRowFormula>`,
	} {
		if !strings.Contains(got, want) {
			t.Errorf("table part lacks %s:\n%s", want, got)
		}
	}
	if strings.Contains(strings.ToLower(got), "old name") {
		t.Errorf("table part still names the old sheet:\n%s", got)
	}
	changed := r.env[0].Changed
	if len(changed) != 2 || changed[1].ID != "sheet:Other" || changed[1].FormulasAdjusted != 2 {
		t.Errorf("changed: %+v", changed)
	}
}

// TestSheetRenameTableUntouched checks that a table naming no other
// sheet is left byte for byte.
func TestSheetRenameTableUntouched(t *testing.T) {
	table := `<table id="1" name="T1" displayName="T1" ref="A1:A3"><tableColumns count="1">` +
		`<tableColumn id="1" name="A"><calculatedColumnFormula>Other!B1*2</calculatedColumnFormula></tableColumn></tableColumns></table>`
	b := renameRefsBook("", "", table)
	before := runOps(t, b).ok().part("/xl/tables/table1.xml")
	r := runOps(t, b, renameToNew()).ok()
	if got := r.part("/xl/tables/table1.xml"); got != before {
		t.Errorf("table part changed:\n%s\nwant\n%s", got, before)
	}
	if len(r.env[0].Changed) != 1 {
		t.Errorf("changed: %+v", r.env[0].Changed)
	}
}

// x14Ext is an extLst with an x14 conditional format, an x14 data
// validation and a sparkline group, each naming "Old Name", in Excel's
// markup (namespaces declared on ext and the collections).
const x14Ext = `<extLst>` +
	`<ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
	`<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">` +
	`<x14:cfRule type="expression" priority="1" id="{00000000-0000-0000-0000-000000000001}"><xm:f>'Old Name'!$A$1&gt;0</xm:f><x14:dxf/></x14:cfRule>` +
	`<xm:sqref>A1:A3</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext>` +
	`<ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
	`<x14:dataValidations count="1" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">` +
	`<x14:dataValidation type="list" allowBlank="1"><x14:formula1><xm:f>'Old Name'!$A$1:$A$5</xm:f></x14:formula1>` +
	`<x14:formula2><xm:f><![CDATA['OLD NAME'!$B$1]]></xm:f></x14:formula2><xm:sqref>B1</xm:sqref></x14:dataValidation></x14:dataValidations></ext>` +
	`<ext uri="{05C60535-1F16-4fd2-B633-F4F36F0B64E0}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
	`<x14:sparklineGroups xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:sparklineGroup><x14:sparklines>` +
	`<x14:sparkline><xm:f>'Old Name'!A1:E1</xm:f><xm:sqref>G1</xm:sqref></x14:sparkline>` +
	`</x14:sparklines></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>`

// TestSheetRenameExtLst checks that the x14 conditional format, data
// validation and sparkline formulas of a worksheet's extLst that name
// the renamed sheet are rewritten in place, and the rest of the sheet's
// bytes are unchanged.
func TestSheetRenameExtLst(t *testing.T) {
	b := renameRefsBook("", x14Ext)
	before := runOps(t, b).ok().sheet(2)
	r := runOps(t, b, renameToNew()).ok()
	got := r.sheet(2)
	want := strings.NewReplacer("'Old Name'!", "New!", "<![CDATA['OLD NAME'!$B$1]]>", "New!$B$1").Replace(before)
	if got != want {
		t.Errorf("sheet:\n%s\nwant\n%s", got, want)
	}
	changed := r.env[0].Changed
	if len(changed) != 2 || changed[1].ID != "sheet:Other" || changed[1].FormulasAdjusted != 4 {
		t.Errorf("changed: %+v", changed)
	}
}

// TestSheetRenameExtLstOwnSheet checks the renamed sheet's own extLst:
// a sparkline qualified by the sheet's own name follows the rename.
func TestSheetRenameExtLstOwnSheet(t *testing.T) {
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Old Name", End: x14Ext}, {Name: "Other"}}}
	r := runOps(t, b, renameToNew()).ok()
	if got := r.sheet(1); strings.Contains(strings.ToLower(got), "old name") || strings.Count(got, "New!") != 4 {
		t.Errorf("sheet:\n%s", got)
	}
}

// TestSheetRenameRefusesUnrewritten checks the constructs outside the
// cell, name, table and extension formulas that name the sheet and that
// the rename cannot rewrite: each refuses with operation_failed at at,
// its detail naming the construct, and a construct naming another sheet
// does not refuse.
func TestSheetRenameRefusesUnrewritten(t *testing.T) {
	const (
		nsXdr = `xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"`
		pkgNS = `xmlns="http://schemas.openxmlformats.org/package/2006/relationships"`
	)
	drawing := func(sp string) string {
		return `<xdr:wsDr ` + nsXdr + `><xdr:oneCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:ext cx="1" cy="1"/>` +
			sp + `<xdr:clientData/></xdr:oneCellAnchor></xdr:wsDr>`
	}
	shape := func(attr, hlink string) string {
		return `<xdr:sp macro="" textlink="` + attr + `"><xdr:nvSpPr><xdr:cNvPr id="2" name="S">` + hlink + `</xdr:cNvPr><xdr:cNvSpPr/></xdr:nvSpPr><xdr:spPr/></xdr:sp>`
	}
	drawingRel := `<Relationship Id="rIdD1" Type="` + ctypes.RelDrawing + `" Target="../drawings/drawing1.xml"/>`
	withDrawing := func(sp, rels string) xlsxtest.Book {
		b := renameRefsBook("", `<drawing r:id="rIdD1"/>`)
		b.Sheets[1].Rels = []string{drawingRel}
		b.Parts = []xlsxtest.Part{{Name: "xl/drawings/drawing1.xml", ContentType: ctypes.CTDrawing, Body: drawing(sp)}}
		if rels != "" {
			b.Parts = append(b.Parts, xlsxtest.Part{Name: "xl/drawings/_rels/drawing1.xml.rels", ContentType: ctypes.CTPackageRelationships,
				Body: `<Relationships ` + pkgNS + `>` + rels + `</Relationships>`})
		}
		return b
	}
	hlink := `<a:hlinkClick xmlns:r="` + xlsxtest.NSRel + `" r:id="rIdH1"/>`
	linkRel := func(target string) string {
		return `<Relationship Id="rIdH1" Type="` + ctypes.RelHyperlink + `" Target="` + target + `"/>`
	}
	ctrlProp := func(attrs string) xlsxtest.Book {
		b := renameRefsBook("", "")
		b.Sheets[1].Rels = []string{`<Relationship Id="rIdP1" Type="` + ctypes.RelCtrlProp + `" Target="../ctrlProps/ctrlProp1.xml"/>`}
		b.Parts = []xlsxtest.Part{{Name: "xl/ctrlProps/ctrlProp1.xml", ContentType: "application/vnd.ms-excel.controlproperties+xml",
			Body: `<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="Drop" ` + attrs + `/>`}}
		return b
	}
	vml := func(fmla string) xlsxtest.Book {
		b := renameRefsBook("", `<legacyDrawing r:id="rIdV1"/>`)
		b.Sheets[1].Rels = []string{`<Relationship Id="rIdV1" Type="` + ctypes.RelVmlDrawing + `" Target="../drawings/vmlDrawing1.vml"/>`}
		// Excel's VML is not well-formed XML (an unclosed <br>).
		b.Parts = []xlsxtest.Part{{Name: "xl/drawings/vmlDrawing1.vml", ContentType: ctypes.CTVmlDrawing,
			Body: `<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:x="urn:schemas-microsoft-com:office:excel"><v:shape id="s1"><v:textbox><div>a<br>b</div></v:textbox>` +
				`<x:ClientData ObjectType="Drop"><x:FmlaRange>` + fmla + `</x:FmlaRange></x:ClientData></v:shape></xml>`}}
		return b
	}
	chartEx := func(f string) xlsxtest.Book {
		b := renameRefsBook("", "")
		b.Parts = []xlsxtest.Part{{Name: "xl/charts/chartEx1.xml", ContentType: ctypes.CTMsOfficeChartex,
			Body: `<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData><cx:data id="0"><cx:numDim type="val"><cx:f>` + f + `</cx:f></cx:numDim></cx:data></cx:chartData></cx:chartSpace>`}}
		b.Rels = []string{`<Relationship Id="rIdX1" Type="` + ctypes.RelChartEx + `" Target="charts/chartEx1.xml"/>`}
		return b
	}
	for _, tc := range []struct {
		name   string
		b      xlsxtest.Book
		refuse string // the detail's construct; "" for no refusal
	}{
		{"chartEx", chartEx("'Old Name'!$A$1:$A$3"), "chartEx"},
		{"chartEx other sheet", chartEx("Other!$A$1:$A$3"), ""},
		{"shape text link", withDrawing(shape("'Old Name'!A1", ""), ""), "text link"},
		{"shape text link other sheet", withDrawing(shape("Other!A1", ""), ""), ""},
		{"shape hyperlink that does not lex", withDrawing(shape("", hlink), linkRel("#'Old Name'!A1)")), "hyperlink"},
		{"shape hyperlink other sheet", withDrawing(shape("", hlink), linkRel("#Other!A1")), ""},
		{"form control", ctrlProp(`fmlaRange="'Old Name'!$A$1:$A$3"`), "form control"},
		{"form control link", ctrlProp(`fmlaLink="'old name'!$B$1"`), "form control"},
		{"form control other sheet", ctrlProp(`fmlaRange="$A$1:$A$3"`), ""},
		{"legacy form control", vml("'Old Name'!$A$1:$A$3"), "form control"},
		{"legacy form control other sheet", vml("$A$1:$A$3"), ""},
		{"drawing that does not scan", func() xlsxtest.Book {
			b := withDrawing(shape("Other!A1", ""), "")
			b.Parts[0].Body = `<xdr:wsDr ` + nsXdr + `><xdr:sp></xdr:wsDr>`
			return b
		}(), "cannot be read"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			r := runOps(t, tc.b, renameToNew())
			if tc.refuse == "" {
				r.ok()
				return
			}
			r.refused(0, cli.CodeOperationFailed, "at")
			var rej *ops.Rejection
			if errors.As(r.err, &rej); !strings.Contains(rej.Detail, tc.refuse) {
				t.Errorf("detail %q does not name %q", rej.Detail, tc.refuse)
			}
		})
	}
}

// TestSheetRenameOwnTable checks a table on the renamed sheet itself
// whose formula is qualified by the sheet's own name.
func TestSheetRenameOwnTable(t *testing.T) {
	table := `<table id="1" name="T1" displayName="T1" ref="A1:A3"><tableColumns count="1">` +
		`<tableColumn id="1" name="A"><calculatedColumnFormula>'Old Name'!B1*2</calculatedColumnFormula></tableColumn></tableColumns></table>`
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Old Name", Tables: []string{table}}, {Name: "Other"}}}
	r := runOps(t, b, renameToNew()).ok()
	if got := r.part("/xl/tables/table1.xml"); !strings.Contains(got, `<calculatedColumnFormula>New!B1*2</calculatedColumnFormula>`) {
		t.Errorf("table part:\n%s", got)
	}
	// The table reads under the sheet's new name (R1): changed lists it.
	if c := r.env[0].Changed; len(c) != 2 || c[0].ID != "sheet:New" || c[0].FormulasAdjusted != 1 || c[1].ID != "table:T1" {
		t.Errorf("changed: %+v", c)
	}
}

// TestSheetRenameRefusesInvalidFormula checks help's "a formula naming
// the sheet that does not lex cleanly": wherever the rename rewrites
// formulas (cells, defined names, conditional formatting, data
// validation, table columns, extLst), such a formula refuses with
// operation_failed at at, the detail naming where it is; an invalid
// formula that does not name the sheet does not refuse.
func TestSheetRenameRefusesInvalidFormula(t *testing.T) {
	const bad = `'Old Name'!A2+(`
	const ext = `<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
		`<x14:dataValidations count="1" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidation type="list">` +
		`<x14:formula1><xm:f>%s</xm:f></x14:formula1><xm:sqref>B1</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>`
	table := func(f string) string {
		return `<table id="1" name="T1" displayName="T1" ref="A1:A3"><tableColumns count="1"><tableColumn id="1" name="A"><calculatedColumnFormula>` +
			f + `</calculatedColumnFormula></tableColumn></tableColumns></table>`
	}
	cells := func(f string) xlsxtest.Book {
		b := renameRefsBook("", "")
		b.Sheets[1].Rows = `<row r="1"><c r="C1"><f>` + f + `</f></c></row>`
		return b
	}
	name := func(f string) xlsxtest.Book {
		b := renameRefsBook("", "")
		b.DefinedNames = `<definedName name="Broken">` + f + `</definedName>`
		return b
	}
	cf := func(f string) string {
		return `<conditionalFormatting sqref="A1"><cfRule type="expression" priority="1"><formula>` + f + `</formula></cfRule></conditionalFormatting>`
	}
	dv := func(f string) string {
		return `<dataValidations count="1"><dataValidation sqref="A1"><formula1>` + f + `</formula1></dataValidation></dataValidations>`
	}
	for _, tc := range []struct {
		name  string
		b     xlsxtest.Book
		where string // in the detail; "" for no refusal
	}{
		{"cell", cells(bad), "Other!C1"},
		{"cell not naming the sheet", cells(`Other!A2+(`), ""},
		{"cell naming the sheet in an invalid token", cells(`1+'Old Name'!`), "Other!C1"},
		{"cell on the renamed sheet", xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Old Name", Rows: `<row r="2"><c r="B2"><f>` + bad + `</f></c></row>`}, {Name: "Other"}}}, "'Old Name'!B2"},
		{"defined name", name(bad), "Broken"},
		{"defined name not naming the sheet", name(`Other!A2+(`), ""},
		{"conditional formatting", renameRefsBook(cf(bad), ""), "conditional formatting"},
		{"data validation", renameRefsBook(dv(bad), ""), "data validation"},
		{"table", renameRefsBook("", "", table(bad)), "T1"},
		{"table not naming the sheet", renameRefsBook("", "", table(`Other!A2+(`)), ""},
		{"extLst", renameRefsBook("", strings.Replace(ext, "%s", bad, 1)), "extension list"},
		{"extLst not naming the sheet", renameRefsBook("", strings.Replace(ext, "%s", `Other!A2+(`, 1)), ""},
	} {
		t.Run(tc.name, func(t *testing.T) {
			r := runOps(t, tc.b, renameToNew())
			if tc.where == "" {
				r.ok()
				return
			}
			r.refused(0, cli.CodeOperationFailed, "at")
			var rej *ops.Rejection
			if errors.As(r.err, &rej); !strings.Contains(rej.Detail, tc.where) || !strings.Contains(rej.Detail, "does not lex") {
				t.Errorf("detail %q does not name %q", rej.Detail, tc.where)
			}
		})
	}
}
