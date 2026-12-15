package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Tables (table.add, table.delete): a table part beside the sheet, its
// relationship, its content type override and the sheet's tableParts.
// The table markup the fixtures hold is the form Excel writes
// (calamine temperature-table.xlsx).

// tbBook is the table workbook:
//
//   - Data: a header row A1:D1 (a shared string, an inline string, a
//     shared string with a line break, a shared string) over three data
//     rows; no relationships part.
//   - Other: the table T1 on A1:B3 (header a, b), a formula reading it
//     in D1, merged cells F1:G2, an array formula on I1:I2, and a
//     conditional format reading T1 on K1.
//   - Filt: a sheet filter on A1:C5.
//   - Bad: header rows to refuse: B1 empty, C1 a number, D1 a formula,
//     E1 "region" (Data's A1 differs only in case: fine, another
//     table), F1 "Region" twice with G1.
//
// The defined names: Rate (a constant) and UsesT3 (reads T3 on Third).
func tbBook() xlsxtest.Book {
	return xlsxtest.Book{
		SST: []string{"<t>Region</t>", "<t>Line\nTwo</t>", "<t>Total</t>", "<t>a</t>", "<t>b</t>", "<t>x</t>"},
		DefinedNames: `<definedName name="Rate">0.2</definedName>` +
			`<definedName name="UsesT3">SUM(T3[x])</definedName>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "Data", Dimension: "A1:D4", Rows: `<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t>Q1</t></is></c><c r="C1" t="s"><v>1</v></c><c r="D1" t="s"><v>2</v></c></row>` +
				`<row r="2"><c r="A2" t="inlineStr"><is><t>East</t></is></c><c r="B2"><v>1</v></c><c r="D2"><v>3</v></c></row>` +
				`<row r="3"><c r="A3" t="inlineStr"><is><t>West</t></is></c><c r="B3"><v>2</v></c></row>` +
				`<row r="4"><c r="A4" t="inlineStr"><is><t>North</t></is></c><c r="B4"><v>4</v></c></row>`},
			{Name: "Other", Dimension: "A1:K3", Rows: `<row r="1"><c r="A1" t="s"><v>3</v></c><c r="B1" t="s"><v>4</v></c><c r="D1"><f>SUM(T1[b])</f><v>3</v></c><c r="I1"><f t="array" ref="I1:I2">A2:A3</f><v>1</v></c></row>` +
				`<row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>1</v></c><c r="I2"><v>2</v></c></row><row r="3"><c r="A3"><v>2</v></c><c r="B3"><v>2</v></c></row>`,
				Tail:   `<mergeCells count="1"><mergeCell ref="F1:G2"/></mergeCells><conditionalFormatting sqref="K1"><cfRule type="expression" priority="1"><formula>COUNT(T1[a])&gt;1</formula></cfRule></conditionalFormatting>`,
				Tables: []string{`<table id="1" name="T1" displayName="T1" ref="A1:B3" totalsRowShown="0"><autoFilter ref="A1:B3"/><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns><tableStyleInfo name="TableStyleLight9" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}},
			{Name: "Filt", Dimension: "A1:C5", Rows: `<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>2</v></c><c r="C1" t="s"><v>5</v></c></row>`,
				Tail: `<autoFilter ref="A1:C5"/>`},
			{Name: "Bad", Dimension: "A1:G2", Rows: `<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t></t></is></c><c r="C1"><v>7</v></c><c r="D1" t="str"><f>"q"</f><v>q</v></c><c r="E1" t="inlineStr"><is><t>region</t></is></c><c r="F1" t="s"><v>0</v></c><c r="G1" t="s"><v>0</v></c></row>`},
			{Name: "Third", Dimension: "A1:A2", Rows: `<row r="1"><c r="A1" t="s"><v>5</v></c></row><row r="2"><c r="A2"><v>1</v></c></row>`,
				Tables: []string{`<table id="7" name="T3" displayName="T3" ref="A1:A2" totalsRowShown="0"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="x"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}},
		}}
}

// tbRun applies specs to the table workbook (or b) and returns the
// result, the input's bytes and the output's (nil when refused or
// nothing was written).
func tbRun(t *testing.T, b xlsxtest.Book, specs ...ops.Spec) (*Result, []byte, []byte, error) {
	t.Helper()
	in, before := hlWrite(t, b)
	out := filepath.Join(t.TempDir(), "out.xlsx")
	res, err := Run(in, ops.NewPlan(specs...), Options{Out: out})
	if err != nil || res.Saved == "" {
		return res, before, nil, err
	}
	after, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	return res, before, after, nil
}

// tablesOf is read's tables entries of data, as JSON.
func tablesOf(t *testing.T, data []byte) string {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	b, err := cli.Marshal(wb.Tables)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestTableAdd: a table over Data!A1:D4 is written as Excel writes one
// (its id one past the workbook's largest, 7; the workbook's default
// style; the header texts as column names, a line break as _x000a_),
// with its relationship, override and tableParts; read lists it as for
// an Excel-authored table; changed shows it; only the sheet, its new
// relationships part, the content types and the new part change.
func TestTableAdd(t *testing.T) {
	xlsxtest.Skip(t, func() {
		res, before, after, err := tbRun(t, tbBook(), &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "Sales"})
		if err != nil {
			t.Fatal(err)
		}
		want := `{"name":"Sales","sheet":"sheet:Data","ref":"Data!A1:D4","columns":["Region","Q1","Line_x000a_Two","Total"]}`
		if got := tablesOf(t, after); !strings.Contains(got, want) {
			t.Errorf("read tables %s, want %s in it", got, want)
		}
		if len(res.Changed) != 1 || string(res.Changed[0]) != `{"id":"table:Sales",`+want[1:] {
			t.Errorf("changed %s", res.Changed)
		}
		checkUntouched(t, before, after, res.Parts)
		wantParts := []string{"/[Content_Types].xml", "/xl/tables/table3.xml", "/xl/worksheets/_rels/sheet1.xml.rels", "/xl/worksheets/sheet1.xml"}
		if strings.Join(res.Parts, " ") != strings.Join(wantParts, " ") {
			t.Errorf("parts %v, want %v", res.Parts, wantParts)
		}
		parts, err := xlsxtest.Parts(after)
		if err != nil {
			t.Fatal(err)
		}
		wantXML := `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
			`<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="8" name="Sales" displayName="Sales" ref="A1:D4" totalsRowShown="0"><autoFilter ref="A1:D4"/>` +
			`<tableColumns count="4"><tableColumn id="1" name="Region"/><tableColumn id="2" name="Q1"/><tableColumn id="3" name="Line_x000a_Two"/><tableColumn id="4" name="Total"/></tableColumns>` +
			`<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`
		if got := string(parts["xl/tables/table3.xml"]); got != wantXML {
			t.Errorf("table part\n%s\nwant\n%s", got, wantXML)
		}
		if got := string(parts["xl/worksheets/sheet1.xml"]); !strings.Contains(got, `<tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>`) {
			t.Errorf("sheet tail %s", got[max(0, len(got)-200):])
		}
		if got := string(parts["[Content_Types].xml"]); !strings.Contains(got, `<Override PartName="/xl/tables/table3.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/>`) {
			t.Errorf("content types %s", got)
		}
	})
}

// TestTableAddOptions: header false writes headerRowCount="0", no
// filter and the columns Column1..; a style the workbook names (one T1
// uses) is taken in the workbook's spelling; a second table on a sheet
// with one appends its tablePart and counts two.
func TestTableAddOptions(t *testing.T) {
	xlsxtest.Skip(t, func() {
		_, _, after, err := tbRun(t, tbBook(), &ops.TableAdd{At: ops.AtRange("Data!B2:B3"), Name: "NoHead", Header: ops.Ptr(false), Style: ops.Ptr("tablestylelight9")})
		if err != nil {
			t.Fatal(err)
		}
		parts, err := xlsxtest.Parts(after)
		if err != nil {
			t.Fatal(err)
		}
		got := string(parts["xl/tables/table3.xml"])
		for _, w := range []string{`ref="B2:B3" headerRowCount="0" totalsRowShown="0"><tableColumns count="1"><tableColumn id="1" name="Column1"/>`, `<tableStyleInfo name="TableStyleLight9" `} {
			if !strings.Contains(got, w) {
				t.Errorf("table part %s lacks %s", got, w)
			}
		}
		if strings.Contains(got, "autoFilter") {
			t.Errorf("a table without a header row has a filter: %s", got)
		}
		if tb := tablesOf(t, after); !strings.Contains(tb, `{"name":"NoHead","sheet":"sheet:Data","ref":"Data!B2:B3","columns":["Column1"]}`) {
			t.Errorf("read tables %s", tb)
		}

		_, _, after, err = tbRun(t, tbBook(), &ops.TableAdd{At: ops.AtRange("Other!K5:L6"), Name: "Second", Header: ops.Ptr(false)})
		if err != nil {
			t.Fatal(err)
		}
		if parts, err = xlsxtest.Parts(after); err != nil {
			t.Fatal(err)
		}
		if got := string(parts["xl/worksheets/sheet2.xml"]); !strings.Contains(got, `<tableParts count="2"><tablePart r:id="rIdT1"/><tablePart r:id="rId1"/></tableParts>`) {
			t.Errorf("sheet tail %s", got[max(0, len(got)-200):])
		}
	})
}

// TestTableAddRefusals: each refusal names its field, code and detail.
func TestTableAddRefusals(t *testing.T) {
	cases := []struct {
		name         string
		op           *ops.TableAdd
		code, path   string
		detail, text string
	}{
		{"table name", &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "t1"}, cli.CodeOperationFailed, "ops[0].name", "table T1", "exists"},
		{"defined name", &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "RATE"}, cli.CodeOperationFailed, "ops[0].name", "name Rate", "defined name"},
		{"overlaps a table", &ops.TableAdd{At: ops.AtRange("Other!B3:C4"), Name: "N", Header: ops.Ptr(false)}, cli.CodeOperationFailed, "ops[0].at", "table T1", "overlaps the table"},
		{"merged cells", &ops.TableAdd{At: ops.AtRange("Other!G2:H3"), Name: "N", Header: ops.Ptr(false)}, cli.CodeOperationFailed, "ops[0].at", "merged cells Other!F1:G2", "merged"},
		{"array formula", &ops.TableAdd{At: ops.AtRange("Other!I2:I4"), Name: "N", Header: ops.Ptr(false)}, cli.CodeOperationFailed, "ops[0].at", "an array formula Other!I1:I2", "array"},
		{"sheet filter", &ops.TableAdd{At: ops.AtRange("Filt!C5:D6"), Name: "N", Header: ops.Ptr(false)}, cli.CodeOperationFailed, "ops[0].at", "auto_filter Filt!A1:C5", "filter"},
		{"empty header", &ops.TableAdd{At: ops.AtRange("Bad!A1:B2"), Name: "N"}, cli.CodeOperationFailed, "ops[0].at", "header Bad!B1", "empty"},
		{"missing header cell", &ops.TableAdd{At: ops.AtRange("Data!D1:E2"), Name: "N"}, cli.CodeOperationFailed, "ops[0].at", "header Data!E1", "is empty"},
		{"number header", &ops.TableAdd{At: ops.AtRange("Bad!C1:C2"), Name: "N"}, cli.CodeOperationFailed, "ops[0].at", "header Bad!C1", "a number"},
		{"formula header", &ops.TableAdd{At: ops.AtRange("Bad!D1:D2"), Name: "N"}, cli.CodeOperationFailed, "ops[0].at", "header Bad!D1", "a formula"},
		{"duplicate header", &ops.TableAdd{At: ops.AtRange("Bad!E1:G2"), Name: "N"}, cli.CodeOperationFailed, "ops[0].at", "header Bad!F1", "repeats the column name of Bad!E1"},
		{"unnamed style", &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "N", Style: ops.Ptr("TableStyleDark1")}, cli.CodeOperationFailed, "ops[0].style", "style TableStyleDark1", "TableStyleMedium2, TableStyleLight9"},
		{"no sheet", &ops.TableAdd{At: ops.AtRange("Nope!A1:B2"), Name: "N"}, cli.CodeNotFound, "ops[0].at", "", "Nope"},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				_, _, _, err := tbRun(t, tbBook(), c.op)
				var e *cli.Error
				if !errors.As(err, &e) {
					t.Fatalf("err %v", err)
				}
				if e.Code != c.code || e.Path != c.path || e.Detail != c.detail || !strings.Contains(e.Message, c.text) {
					t.Errorf("got %s at %s detail %q: %s", e.Code, e.Path, e.Detail, e.Message)
				}
			})
		})
	}
}

// TestTableAddRules: the rules refuse without the document.
func TestTableAddRules(t *testing.T) {
	for _, plan := range []string{
		`{"ops":[{"op":"table.add","at":"Data!A:C","name":"N"}]}`,
		`{"ops":[{"op":"table.add","at":"Data!A1:C3","name":"A1"}]}`,
		`{"ops":[{"op":"table.add","at":"Data!A1:C3","name":"1x"}]}`,
		`{"ops":[{"op":"table.add","at":"Data!A1:C1","name":"N"}]}`,
		`{"ops":[{"op":"table.add","at":"Data!A1:C3","name":"N","style":""}]}`,
		`{"ops":[{"op":"table.add","at":"Data!A1:C3","name":"N","totals":true}]}`,
		`{"ops":[{"op":"table.delete","at":"Data!A1"}]}`,
	} {
		if p, errs := ops.ParsePlan([]byte(plan)); p != nil || len(errs) == 0 {
			t.Errorf("%s: accepted", plan)
		}
	}
	for _, plan := range []string{
		`{"ops":[{"op":"table.add","at":"Data!A1:C1","name":"N","header":false}]}`,
		`{"ops":[{"op":"table.add","at":"Data!A1","name":"_x.y","header":false,"style":"TableStyleMedium2"}]}`,
		`{"ops":[{"op":"table.delete","at":"table:Sales"}]}`,
	} {
		if _, errs := ops.ParsePlan([]byte(plan)); len(errs) != 0 {
			t.Errorf("%s: %v", plan, errs)
		}
	}
}

// TestTableAddSendBack: table.add of a table read shows, at its range
// with its header setting (and its style, when given), writes nothing.
func TestTableAddSendBack(t *testing.T) {
	xlsxtest.Skip(t, func() {
		res, _, after, err := tbRun(t, tbBook(),
			&ops.TableAdd{At: ops.AtRange("Other!A1:B3"), Name: "T1"},
			&ops.TableAdd{At: ops.AtRange("Third!A1:A2"), Name: "t3", Style: ops.Ptr("TableStyleMedium2")})
		if err != nil || after != nil || len(res.Parts) != 0 {
			t.Errorf("send back: %v, wrote %v", err, res.Parts)
		}
		_, _, _, err = tbRun(t, tbBook(), &ops.TableAdd{At: ops.AtRange("Other!A1:B3"), Name: "T1", Style: ops.Ptr("TableStyleMedium2")})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0].name" {
			t.Errorf("another style: %v", err)
		}
	})
}

// TestTableDelete: deleting T3 needs the name reading it gone first;
// in one plan with name.delete the part, its relationship, override
// and the sheet's tableParts go, and read lists no T3. The cells stay.
func TestTableDelete(t *testing.T) {
	xlsxtest.Skip(t, func() {
		res, before, after, err := tbRun(t, tbBook(), &ops.NameDelete{At: ops.AtName("name:UsesT3")}, &ops.TableDelete{At: ops.AtTable("table:t3")})
		if err != nil {
			t.Fatal(err)
		}
		if strings.Join(res.Deleted, " ") != "name:UsesT3 table:T3" {
			t.Errorf("deleted %v", res.Deleted)
		}
		if got := tablesOf(t, after); strings.Contains(got, "T3") {
			t.Errorf("read tables %s", got)
		}
		checkUntouched(t, before, after, res.Parts)
		parts, err := xlsxtest.Parts(after)
		if err != nil {
			t.Fatal(err)
		}
		if _, ok := parts["xl/tables/table2.xml"]; ok {
			t.Error("the table part stayed")
		}
		sh := string(parts["xl/worksheets/sheet5.xml"])
		if strings.Contains(sh, "tableParts") || !strings.Contains(sh, `<c r="A1" t="s"><v>5</v></c>`) {
			t.Errorf("sheet %s", sh)
		}
		if strings.Contains(string(parts["xl/worksheets/_rels/sheet5.xml.rels"]), "table") || strings.Contains(string(parts["[Content_Types].xml"]), "table2.xml") {
			t.Error("the relationship or the override stayed")
		}
	})
}

// TestTableDeleteRefusals: a table something reads is refused, naming
// the first reader; so is one whose filter has criteria; an unknown
// table is not_found.
func TestTableDeleteRefusals(t *testing.T) {
	criteria := tbBook()
	criteria.Sheets[4].Tables[0] = strings.Replace(criteria.Sheets[4].Tables[0], `<autoFilter ref="A1:A2"/>`, `<autoFilter ref="A1:A2"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn></autoFilter>`, 1)
	noCell := tbBook()
	noCell.Sheets[1].Rows = strings.Replace(noCell.Sheets[1].Rows, `<c r="D1"><f>SUM(T1[b])</f><v>3</v></c>`, "", 1)
	inside := tbBook()
	inside.Sheets[1].Rows = strings.Replace(inside.Sheets[1].Rows, `<c r="D1"><f>SUM(T1[b])</f><v>3</v></c>`, "", 1)
	inside.Sheets[1].Rows = strings.Replace(inside.Sheets[1].Rows, `<c r="B2"><v>1</v></c>`, `<c r="B2"><f>[@a]*2</f><v>2</v></c>`, 1)
	inside.Sheets[1].Tail = `<mergeCells count="1"><mergeCell ref="F1:G2"/></mergeCells>`
	other := tbBook()
	other.Sheets[4].Tables[0] = strings.Replace(other.Sheets[4].Tables[0], `<tableColumn id="1" name="x"/>`, `<tableColumn id="1" name="x"><calculatedColumnFormula>T1[[#This Row],[a]]</calculatedColumnFormula></tableColumn>`, 1)
	other.Sheets[1].Rows, other.Sheets[1].Tail = noCell.Sheets[1].Rows, inside.Sheets[1].Tail
	cases := []struct {
		name         string
		b            xlsxtest.Book
		at           string
		code, detail string
	}{
		{"defined name", tbBook(), "table:T3", cli.CodeOperationFailed, "name UsesT3"},
		{"cell formula", tbBook(), "table:T1", cli.CodeOperationFailed, "formula Other!D1"},
		{"conditional format", noCell, "table:T1", cli.CodeOperationFailed, "conditional format sheet:Other"},
		{"inside the table", inside, "table:T1", cli.CodeOperationFailed, "formula Other!B2"},
		{"another table's column", other, "table:T1", cli.CodeOperationFailed, "table T3"},
		{"criteria", criteria, "table:T3", cli.CodeOperationFailed, "auto_filter table:T3"},
		{"no such table", tbBook(), "table:Nope", cli.CodeNotFound, ""},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				specs := []ops.Spec{&ops.TableDelete{At: ops.AtTable(c.at)}}
				if c.name == "criteria" {
					specs = append([]ops.Spec{&ops.NameDelete{At: ops.AtName("name:UsesT3")}}, specs...)
				}
				_, _, _, err := tbRun(t, c.b, specs...)
				var e *cli.Error
				if !errors.As(err, &e) {
					t.Fatalf("err %v", err)
				}
				if e.Code != c.code || e.Detail != c.detail || !strings.HasSuffix(e.Path, ".at") {
					t.Errorf("got %s at %s detail %q: %s", e.Code, e.Path, e.Detail, e.Message)
				}
			})
		})
	}
}

// TestTableAddDeleteNoOp: table.add then table.delete of it in one plan
// writes nothing, on a sheet without a relationships part (Data) and
// on one with a table already (Other).
func TestTableAddDeleteNoOp(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, at := range []string{"Data!A1:D4", "Other!K5:L6"} {
			res, _, after, err := tbRun(t, tbBook(),
				&ops.TableAdd{At: ops.AtRange(at), Name: "Tmp", Header: ops.Ptr(!strings.HasPrefix(at, "Other"))},
				&ops.TableDelete{At: ops.AtTable("table:Tmp")})
			if err != nil {
				t.Fatal(err)
			}
			if after != nil || len(res.Parts) != 0 {
				t.Errorf("%s: add then delete wrote %v", at, res.Parts)
			}
		}
		// A sheet holding an empty tableParts (closedxml writes
		// <x:tableParts count="0" />) keeps it.
		b := tbBook()
		b.Sheets[0].End = `<tableParts count="0" />`
		res, _, after, err := tbRun(t, b, &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "Tmp"},
			&ops.TableDelete{At: ops.AtTable("table:Tmp")})
		if err != nil {
			t.Fatal(err)
		}
		if after != nil || len(res.Parts) != 0 {
			t.Errorf("empty tableParts: add then delete wrote %v", res.Parts)
		}
	})
}

// TestTableLibreOffice: LibreOffice converts a workbook with a table
// table.add wrote (Data!A1:D4) and one table.delete removed (T3) to
// xlsx again (a render check, not a validity check: no Office app is
// run) and keeps the new table at its range. Needs
// DD_SOFFICE or soffice.
func TestTableLibreOffice(t *testing.T) {
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if bin == "" {
		t.Skip("no LibreOffice (set DD_SOFFICE)")
	}
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, tbBook())
		out := filepath.Join(t.TempDir(), "written.xlsx")
		p := ops.NewPlan(&ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "Sales"},
			&ops.NameDelete{At: ops.AtName("name:UsesT3")}, &ops.TableDelete{At: ops.AtTable("table:T3")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		if got := tableLibreOffice(t, bin, out, "Data!A1:D4"); got != "ok" {
			t.Fatalf("LibreOffice: %s", got)
		}
	})
}
