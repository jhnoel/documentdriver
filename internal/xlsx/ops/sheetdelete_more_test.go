package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// goneAnd is a book of Gone (A1 1, a table Sales on B1:B3) and the
// given other sheets.
func goneAnd(others ...xlsxtest.Sheet) xlsxtest.Book {
	gone := xlsxtest.Sheet{Name: "Gone", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`,
		Tables: []string{`<table id="1" name="Sales" displayName="Sales" ref="B1:B3"><autoFilter ref="B1:B3"/><tableColumns count="1"><tableColumn id="1" name="Qty"/></tableColumns></table>`}}
	return xlsxtest.Book{Sheets: append([]xlsxtest.Sheet{gone}, others...)}
}

// pivotCache is a pivot cache definition part over source (a
// worksheetSource's attributes).
func pivotCache(source string) xlsxtest.Part {
	return xlsxtest.Part{Name: "xl/pivotCache/pivotCacheDefinition1.xml", ContentType: ctypes.CTSpreadsheetmlPivotCacheDefinition,
		Body: `<pivotCacheDefinition xmlns="` + xlsxtest.NSMain + `" xmlns:r="` + xlsxtest.NSRel + `" refreshOnLoad="1"><cacheSource type="worksheet"><worksheetSource ` + source + `/></cacheSource><cacheFields count="0"/></pivotCacheDefinition>`}
}

// TestSheetDeleteRefusalsMore checks the refusals of sheet.delete's Run
// doc that need parts the plain fixtures do not have.
func TestSheetDeleteRefusalsMore(t *testing.T) {
	xlsxtest.Skip(t, func() {
		del := &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}
		other := xlsxtest.Sheet{Name: "Other", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`}
		for _, c := range []struct {
			name string
			book func() xlsxtest.Book
			code string
		}{
			{"a VBA project", func() xlsxtest.Book {
				b := goneAnd(other)
				b.Parts = []xlsxtest.Part{{Name: "xl/vbaProject.bin", ContentType: ctypes.CTMsOfficeVbaProject, Body: "vba"}}
				b.Rels = []string{`<Relationship Id="rIdVba" Type="` + ctypes.RelVbaProject + `" Target="vbaProject.bin"/>`}
				return b
			}, cli.CodeOperationFailed},
			{"an owned part of another kind", func() xlsxtest.Book {
				b := goneAnd(other)
				b.Parts = []xlsxtest.Part{{Name: "xl/pivotTables/pivotTable1.xml", ContentType: ctypes.CTSpreadsheetmlPivotTable, Body: `<pivotTableDefinition xmlns="` + xlsxtest.NSMain + `"/>`}}
				b.Sheets[0].Rels = []string{`<Relationship Id="rIdP" Type="` + ctypes.RelPivotTable + `" Target="../pivotTables/pivotTable1.xml"/>`}
				return b
			}, cli.CodeOperationFailed},
			{"a pivot cache over the sheet", func() xlsxtest.Book {
				b := goneAnd(other)
				b.Parts = []xlsxtest.Part{pivotCache(`ref="A1:A3" sheet="Gone"`)}
				b.Rels = []string{`<Relationship Id="rIdPC" Type="` + ctypes.RelPivotCacheDefinition + `" Target="pivotCache/pivotCacheDefinition1.xml"/>`}
				return b
			}, cli.CodeOperationFailed},
			{"a pivot cache over its table", func() xlsxtest.Book {
				b := goneAnd(other)
				b.Parts = []xlsxtest.Part{pivotCache(`name="Sales"`)}
				b.Rels = []string{`<Relationship Id="rIdPC" Type="` + ctypes.RelPivotCacheDefinition + `" Target="pivotCache/pivotCacheDefinition1.xml"/>`}
				return b
			}, cli.CodeOperationFailed},
			{"a chartEx elsewhere", func() xlsxtest.Book {
				report := other
				report.Rels = []string{`<Relationship Id="rIdX" Type="` + ctypes.RelChartEx + `" Target="../charts/chartEx1.xml"/>`}
				b := goneAnd(report)
				b.Parts = []xlsxtest.Part{{Name: "xl/charts/chartEx1.xml", ContentType: ctypes.CTMsOfficeChartex,
					Body: `<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData><cx:data id="0"><cx:numDim type="val"><cx:f>Gone!$A$1:$A$5</cx:f></cx:numDim></cx:data></cx:chartData></cx:chartSpace>`}}
				return b
			}, cli.CodeOperationFailed},
			{"another sheet's extLst names it", func() xlsxtest.Book {
				o := other
				o.End = `<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:dataValidations count="1"><x14:dataValidation type="list"><x14:formula1><xm:f xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">Gone!$A$1:$A$3</xm:f></x14:formula1></x14:dataValidation></x14:dataValidations></ext></extLst>`
				return goneAnd(o)
			}, cli.CodeOperationFailed},
			{"another table's column formula reads it", func() xlsxtest.Book {
				o := other
				o.Tables = []string{`<table id="2" name="T2" displayName="T2" ref="D1:D3"><autoFilter ref="D1:D3"/><tableColumns count="1"><tableColumn id="1" name="X"><calculatedColumnFormula>Gone!A1*2</calculatedColumnFormula></tableColumn></tableColumns></table>`}
				return goneAnd(o)
			}, cli.CodeOperationFailed},
			{"another table's totals formula reads its table", func() xlsxtest.Book {
				o := other
				o.Tables = []string{`<table id="2" name="T2" displayName="T2" ref="D1:D4" totalsRowCount="1"><autoFilter ref="D1:D3"/><tableColumns count="1"><tableColumn id="1" name="X" totalsRowFunction="custom"><totalsRowFormula>SUM(Sales[Qty])</totalsRowFormula></tableColumn></tableColumns></table>`}
				return goneAnd(o)
			}, cli.CodeOperationFailed},
			{"a table of the sheet that cannot be read", func() xlsxtest.Book {
				b := goneAnd(xlsxtest.Sheet{Name: "Sum", Rows: `<row r="1"><c r="A1"><f>SUM(Sales[Qty])</f><v>0</v></c></row>`})
				b.Sheets[0].Tables = []string{`<table id="1" name="Sales" displayName="Sales" ref="B1:B3"><tableColumns count="1">`}
				return b
			}, cli.CodeUnreadableTarget},
			{"an intersection the rewrite would break", func() xlsxtest.Book {
				return goneAnd(xlsxtest.Sheet{Name: "Use", Rows: `<row r="1"><c r="A1"><f>B1:C2 Gone!B1:C2</f><v>0</v></c></row>`})
			}, cli.CodeOperationFailed},
		} {
			t.Run(c.name, func(t *testing.T) {
				runOps(t, c.book(), del).refused(0, c.code, "at")
			})
		}
		// The refusals are about what reads Gone: the same parts reading
		// another sheet let the delete go ahead.
		ok := goneAnd(other)
		ok.Parts = []xlsxtest.Part{pivotCache(`ref="A1:A3" sheet="Other"`)}
		ok.Rels = []string{`<Relationship Id="rIdPC" Type="` + ctypes.RelPivotCacheDefinition + `" Target="pivotCache/pivotCacheDefinition1.xml"/>`}
		ok.Sheets[1].Tables = []string{`<table id="2" name="T2" displayName="T2" ref="D1:D3"><autoFilter ref="D1:D3"/><tableColumns count="1"><tableColumn id="1" name="X"><calculatedColumnFormula>Other!A1*2</calculatedColumnFormula></tableColumn></tableColumns></table>`}
		runOps(t, ok, del).ok()
	})
}

// TestSheetDeleteSharedParts checks that a part another sheet also uses
// stays and one only the sheet uses goes, and that dataValidations
// formulas are rewritten.
func TestSheetDeleteSharedParts(t *testing.T) {
	xlsxtest.Skip(t, func() {
		img := func(n string) string {
			return `<Relationship Id="rIdI` + n + `" Type="` + ctypes.RelImage + `" Target="../media/image` + n + `.png"/>`
		}
		b := goneAnd(xlsxtest.Sheet{Name: "Keep", Rels: []string{img("1")},
			Tail: `<dataValidations count="1"><dataValidation type="list" sqref="A1"><formula1>Gone!$A$1:$A$3</formula1></dataValidation></dataValidations>`})
		b.Sheets[0].Rels = []string{img("1"), img("2")}
		b.Parts = []xlsxtest.Part{
			{Name: "xl/media/image1.png", ContentType: ctypes.CTImagePng, Body: "png1"},
			{Name: "xl/media/image2.png", ContentType: ctypes.CTImagePng, Body: "png2"},
		}
		r := runOps(t, b, &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}).ok()
		if !r.pkg.Has("/xl/media/image1.png") {
			t.Error("the image Keep also uses was deleted")
		}
		if r.pkg.Has("/xl/media/image2.png") {
			t.Error("the image only Gone used is still there")
		}
		if keep := r.sheet(2); !strings.Contains(keep, `<formula1>#REF!</formula1>`) {
			t.Errorf("the validation still reads Gone: %s", keep)
		}
	})
}

// TestSheetDeleteFirstSheet checks workbookView@firstSheet (the first
// tab shown): one after the deleted sheet moves down, one on it stays
// on its place (the next sheet), clamped to the last sheet, and 0 is
// written as no attribute.
func TestSheetDeleteFirstSheet(t *testing.T) {
	xlsxtest.Skip(t, func() {
		sheets := func() []xlsxtest.Sheet {
			return []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}, {Name: "C"}, {Name: "D"}}
		}
		for _, c := range []struct {
			first int
			del   string
			want  string
		}{
			{3, "C", `firstSheet="2"`}, // D moves from 3 to 2
			{2, "C", `firstSheet="2"`}, // on C: D takes its place
			{3, "D", `firstSheet="2"`}, // on the last: clamped
			{1, "A", ``},               // B is now 0: no attribute
			{1, "D", `firstSheet="1"`}, // before the sheet: unchanged
		} {
			r := runOps(t, xlsxtest.Book{FirstSheet: c.first, Sheets: sheets()}, &ops.SheetDelete{At: ops.AtSheet("sheet:" + c.del)}).ok()
			wb, _ := r.ws.WorkbookTree()
			s := string(wb.Bytes())
			if c.want == "" && strings.Contains(s, "firstSheet") || c.want != "" && !strings.Contains(s, c.want) {
				t.Errorf("firstSheet %d, delete %s: want %q in %s", c.first, c.del, c.want, s)
			}
		}
	})
}
