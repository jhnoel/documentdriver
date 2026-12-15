package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// spellingBook is a workbook whose references to Sheet1 are spelt the
// ways the corpus spells them and a rename does not: quotes no name
// needs ('Sheet1'!, &apos;Sheet1&apos;! in a defined name), another
// case than the sheet's (sheet1!, as tdf137091 stores sayfa2!), a 3-D
// span quoted whole and bare, a reference into another workbook
// ([1]Sheet1!, which a rename never touches), quotes on another sheet's
// reference ('Other'!), and a formula whose text has a raw CR LF and
// &quot; escapes (dataValidationTableRange, tdf171828), in cell,
// conditional formatting, data validation, table column and defined
// name formulas and in a hyperlink location (calamine hyperlinks.xlsx).
func spellingBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: `<definedName name="Rng">&apos;Sheet1&apos;!$A$1:$T$63</definedName>` +
			`<definedName name="Low">sheet1!#REF!</definedName>` +
			`<definedName name="Span">'Sheet1:Sheet3'!$B$2</definedName>` +
			`<definedName name="Ext">[1]Sheet1!$A$1+'Sheet1'!$A$2</definedName>`,
		CalcPr: `<calcPr calcId="191029"/>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "Other", Dimension: "A1:G2",
				Rows: `<row r="1"><c r="A1"><f>'Sheet1'!A1+'Other'!B1</f><v>1</v></c>` +
					`<c r="B1"><f>sheet1!A1*2</f><v>2</v></c>` +
					`<c r="C1"><f>SUM('Sheet1:Sheet3'!A1)+SUM(Sheet1:Sheet3!A2)</f><v>3</v></c>` +
					`<c r="D1"><f>[1]Sheet1!A1+'Sheet1'!B2</f><v>4</v></c>` +
					"<c r=\"E1\" t=\"str\"><f>IF(&apos;Sheet1&apos;!A1=1,&quot;a\r\nb&quot;,&quot;c&quot;)</f><v>c</v></c>" +
					`<c r="F1"><f>'Other'!A1+Sheet3!A1</f><v>5</v></c></row>` +
					`<row r="2"><c r="A2" t="inlineStr"><is><t>h</t></is></c><c r="B2"><v>1</v></c></row>`,
				Tail: `<conditionalFormatting sqref="A1"><cfRule type="expression" dxfId="0" priority="1"><formula>'Sheet1'!A1&gt;0</formula></cfRule></conditionalFormatting>` +
					`<dataValidations count="1"><dataValidation type="list" allowBlank="1" sqref="G1"><formula1>'Sheet1'!$A$1:$A$3</formula1></dataValidation></dataValidations>` +
					`<hyperlinks><hyperlink ref="G2" location="'Sheet1'!B5" display="Sheet1 B5"/></hyperlinks>`,
				Tables: []string{`<table id="1" name="T1" displayName="T1" ref="A2:B3" totalsRowShown="0"><autoFilter ref="A2:B3"/>` +
					`<tableColumns count="2"><tableColumn id="1" name="h"/><tableColumn id="2" name="Column1"><calculatedColumnFormula>'Sheet1'!A1*2</calculatedColumnFormula></tableColumn></tableColumns>` +
					`<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}},
			{Name: "Sheet1", Dimension: "A1:A2", Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row>`},
			{Name: "Sheet2"},
			{Name: "Sheet3", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>3</v></c></row>`},
		},
	}
}

// TestRenameBackKeepsSpelling (rulings R2, R4): Sheet1 renamed to a
// name and back writes nothing, whichever spelling the references to
// it had, when the name between needs quotes as when it needs none,
// and when another sheet is renamed and back in the same plan.
func TestRenameBackKeepsSpelling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		there := func(from, to string) ops.Spec { return &ops.SheetRename{At: ops.AtSheet("sheet:" + from), Name: to} }
		for _, tc := range []struct {
			name  string
			specs []ops.Spec
		}{
			{"through a name that needs quotes", []ops.Spec{there("Sheet1", "DD readd q"), there("DD readd q", "Sheet1")}},
			{"through a name that needs none", []ops.Spec{there("Sheet1", "Tmp"), there("Tmp", "Sheet1")}},
			{"through two names", []ops.Spec{there("Sheet1", "A b"), there("A b", "Tmp"), there("Tmp", "Sheet1")}},
			{"the end of a span", []ops.Spec{there("Sheet3", "Q 3"), there("Q 3", "Sheet3")}},
			{"two sheets, interleaved", []ops.Spec{there("Sheet1", "X y"), there("Sheet3", "Z w"), there("X y", "Sheet1"), there("Z w", "Sheet3")}},
		} {
			res, before, after, err := tbRun(t, spellingBook(), tc.specs...)
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			if after != nil || len(res.Parts) != 0 {
				for _, p := range res.Parts {
					k := strings.TrimPrefix(p, "/")
					t.Errorf("%s: wrote %s:\n was %s\n now %s", tc.name, k, partOf(t, before, k), partOf(t, after, k))
				}
			}
			if staleOf(res) {
				t.Errorf("%s: stale-values reported", tc.name)
			}
		}
	})
}

// TestRenameSpelling: a rename that is not undone writes the new name
// in every reference to the sheet, keeping quotes the input chose when
// the new name needs none and adding them when it does; references to
// other sheets and into other workbooks keep their bytes. A rename that
// changes only the sheet name's case writes the new case, directly or
// through another name (the input's spelling is kept only for the
// input's name).
func TestRenameSpelling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, tc := range []struct {
			name string
			to   []string // Sheet1 renamed to each in turn
			want []string // substrings of Other's sheet part and the workbook
		}{
			{"needs quotes", []string{"Q 1"}, []string{
				`<f>'Q 1'!A1+'Other'!B1</f>`, `<f>'Q 1'!A1*2</f>`, `<f>SUM('Q 1:Sheet3'!A1)+SUM('Q 1:Sheet3'!A2)</f>`,
				`<f>[1]Sheet1!A1+'Q 1'!B2</f>`, `<f>'Other'!A1+Sheet3!A1</f>`, `location="'Q 1'!B5"`,
				`<formula>'Q 1'!A1&gt;0</formula>`, `<formula1>'Q 1'!$A$1:$A$3</formula1>`,
				`>'Q 1'!$A$1:$T$63<`, `>'Q 1'!#REF!<`, `>[1]Sheet1!$A$1+'Q 1'!$A$2<`}},
			{"needs none", []string{"Tmp"}, []string{
				`<f>'Tmp'!A1+'Other'!B1</f>`, `<f>Tmp!A1*2</f>`, `<f>SUM('Tmp:Sheet3'!A1)+SUM(Tmp:Sheet3!A2)</f>`,
				`<f>[1]Sheet1!A1+'Tmp'!B2</f>`, `location="'Tmp'!B5"`, `<formula>'Tmp'!A1&gt;0</formula>`}},
			{"case only", []string{"SHEET1"}, []string{`<f>'SHEET1'!A1+'Other'!B1</f>`, `<f>SHEET1!A1*2</f>`, `>SHEET1!#REF!<`}},
			{"case only, through a name that needs none", []string{"Tmp", "SHEET1"}, []string{`<f>'SHEET1'!A1+'Other'!B1</f>`, `<f>SHEET1!A1*2</f>`, `>SHEET1!#REF!<`}},
			// The quotes the input chose are lost through a name that needs
			// them, as for any rename that does not end at the input's name.
			{"case only, through a name that needs quotes", []string{"Q 1", "SHEET1"}, []string{`<f>SHEET1!A1+'Other'!B1</f>`, `<f>SHEET1!A1*2</f>`, `>SHEET1!#REF!<`}},
		} {
			var specs []ops.Spec
			from := "Sheet1"
			for _, to := range tc.to {
				specs = append(specs, &ops.SheetRename{At: ops.AtSheet("sheet:" + from), Name: to})
				from = to
			}
			res, _, after, err := tbRun(t, spellingBook(), specs...)
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			if after == nil {
				t.Fatalf("%s: nothing written: %v", tc.name, res.Parts)
			}
			got := partOf(t, after, "xl/worksheets/sheet1.xml") + partOf(t, after, "xl/workbook.xml")
			for _, w := range tc.want {
				if !strings.Contains(got, w) {
					t.Errorf("%s: no %s in\n%s", tc.name, w, got)
				}
			}
		}
	})
}

// TestRenameBackKeepsOtherEdits: a rename back restores the input's
// spelling only where nothing else changed. A hyperlink whose display
// an operation between the renames set keeps that display, and its
// location is written as the rename writes it; a cell formula set in
// between keeps the new formula, and a formula cell formatted in between
// keeps its format and its input formula.
func TestRenameBackKeepsOtherEdits(t *testing.T) {
	xlsxtest.Skip(t, func() {
		res, _, after, err := tbRun(t, spellingBook(),
			&ops.SheetRename{At: ops.AtSheet("sheet:Sheet1"), Name: "Q 1"},
			&ops.RangeSetHyperlink{At: ops.AtRange("Other!G2"), Location: ops.Ptr("'Q 1'!B5"), Display: ops.Ptr("changed")},
			&ops.RangeSet{At: ops.AtRange("Other!B1"), Values: ops.Grid{{ops.Fx("='Q 1'!A1*3")}}},
			&ops.RangeFormat{At: ops.AtRange("Other!A1"), NumberFormat: ops.Ptr("0.00")},
			&ops.SheetRename{At: ops.AtSheet("sheet:Q 1"), Name: "Sheet1"})
		if err != nil {
			t.Fatal(err)
		}
		if after == nil {
			t.Fatalf("nothing written: %v", res.Parts)
		}
		got := partOf(t, after, "xl/worksheets/sheet1.xml")
		for _, w := range []string{`location="Sheet1!B5" display="changed"`, `<f>Sheet1!A1*3</f>`, "<f>IF(&apos;Sheet1&apos;!A1=1,&quot;a\r\nb&quot;", `<c r="A1" s="1"><f>'Sheet1'!A1+'Other'!B1</f>`} {
			if !strings.Contains(got, w) {
				t.Errorf("no %s in\n%s", w, got)
			}
		}
	})
}
