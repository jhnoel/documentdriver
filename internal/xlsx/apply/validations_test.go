package apply

import (
	"bytes"
	"errors"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Data validation: read shows it in validations, range.set_validation
// and range.delete_validation write it, and the write takes back what
// read shows.

// dvX14 is an Excel 2010 extension list holding one x14 list
// validation on Other!A1:A3 from another sheet (the form of ClosedXML's
// ValidationWithSheetReference.xlsx in the corpus).
const dvX14 = `<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
	`<x14:dataValidations count="1" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidation type="list" allowBlank="1" showInputMessage="1" showErrorMessage="1">` +
	`<x14:formula1><xm:f>Budget!$H$1:$H$3</xm:f></x14:formula1><xm:sqref>A1:A3</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>`

// dvBook is the validation workbook. Budget holds a typed list on
// A2:A10 and C2 with an input message, an error alert and an imeMode
// the tool does not model; a whole-number range on B2:B5; a list from
// H1:H3 on D2; a custom formula on E2:E5 with a warning; a decimal
// bound on F1 with an information alert. Other holds an input message
// only (type absent) on B1 and an x14 list on A1:A3.
func dvBook() xlsxtest.Book {
	return xlsxtest.Book{
		Sheets: []xlsxtest.Sheet{
			{Name: "Budget", Dimension: "A1:H3",
				Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>Who</t></is></c><c r="H1" t="inlineStr"><is><t>a</t></is></c></row>` +
					`<row r="2"><c r="B2"><v>5</v></c><c r="H2" t="inlineStr"><is><t>b</t></is></c></row><row r="3"><c r="H3" t="inlineStr"><is><t>c</t></is></c></row>`,
				Tail: `<dataValidations count="5">` +
					`<dataValidation type="list" allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="No" error="Pick one" promptTitle="Who" prompt="Male or Female" sqref="A2:A10 C2" imeMode="off"><formula1>"Male,Female"</formula1></dataValidation>` +
					`<dataValidation type="whole" operator="between" allowBlank="1" showErrorMessage="1" sqref="B2:B5"><formula1>0</formula1><formula2>100</formula2></dataValidation>` +
					`<dataValidation type="list" showErrorMessage="1" sqref="D2"><formula1>$H$1:$H$3</formula1></dataValidation>` +
					`<dataValidation type="custom" errorStyle="warning" showErrorMessage="1" error="E must be &gt; 0" sqref="E2:E5"><formula1>E2&gt;0</formula1></dataValidation>` +
					`<dataValidation type="decimal" errorStyle="information" operator="greaterThan" sqref="F1"><formula1>0.5</formula1></dataValidation>` +
					`</dataValidations>`},
			{Name: "Other", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`,
				Tail: `<dataValidations count="1"><dataValidation showInputMessage="1" promptTitle="Note" prompt="Any value" sqref="B1"/></dataValidations>`,
				End:  dvX14},
		}}
}

// The read forms of dvBook's validations.
const (
	dvA = `{"at":"Budget!A2:A10 C2","type":"list","items":["Male","Female"],"allow_blank":true,"show_input_message":true,"show_error_message":true,"prompt":{"title":"Who","text":"Male or Female"},"error":{"title":"No","text":"Pick one"}}`
	dvB = `{"at":"Budget!B2:B5","type":"whole","operator":"between","formula1":"=0","formula2":"=100","allow_blank":true,"show_error_message":true}`
	dvD = `{"at":"Budget!D2","type":"list","formula1":"=$H$1:$H$3","show_error_message":true}`
	dvE = `{"at":"Budget!E2:E5","type":"custom","formula1":"=E2>0","show_error_message":true,"error":{"style":"warning","text":"E must be > 0"}}`
	dvF = `{"at":"Budget!F1","type":"decimal","operator":"greater_than","formula1":"=0.5","error":{"style":"information"}}`
	dvO = `{"at":"Other!B1","type":"none","show_input_message":true,"prompt":{"title":"Note","text":"Any value"}}`
)

// validationsOf is read --range rng's validations, as JSON.
func validationsOf(t *testing.T, data []byte, rng string) string {
	t.Helper()
	c, err := read.Cells(data, read.CellsRequest{Range: rng}, read.Options{})
	if err != nil {
		return "error: " + err.Error()
	}
	b, err := cli.Marshal(c.Validations)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestValidationsRead: read lists every validation with a cell in the
// range, at its whole sqref, in document order; the x14 one is left out
// with a note; --sheet lists them all, used range or not.
func TestValidationsRead(t *testing.T) {
	_, data := hlWrite(t, dvBook())
	for rng, want := range map[string]string{
		"Budget!A1:H20":  "[" + dvA + "," + dvB + "," + dvD + "," + dvE + "," + dvF + "]",
		"Budget!C2":      "[" + dvA + "]",
		"Budget!A10:B10": "[" + dvA + "]",
		"Budget!B5:E5":   "[" + dvB + "," + dvE + "]",
		"Budget!G1:H9":   `[]`,
		"Budget!3:3":     "[" + dvA + "," + dvB + "," + dvE + "]",
		"Other!A1:C5":    "[" + dvO + "]",
	} {
		if got := validationsOf(t, data, rng); got != want {
			t.Errorf("%s:\n got %s\nwant %s", rng, got, want)
		}
	}
	c, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Budget"}, read.Options{})
	if err != nil || len(c.Validations) != 5 {
		t.Fatalf("--sheet: %v %+v", err, c)
	}
	// Other's used range is A1: its validation on B1 is still listed.
	whole, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Other"}, read.Options{})
	if err != nil || len(whole.Validations) != 1 || whole.Validations[0].At != "Other!B1" {
		t.Errorf("--sheet Other: %v %+v", err, whole.Validations)
	}
	o, err := read.Cells(data, read.CellsRequest{Range: "Other!A2"}, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	if len(o.Validations) != 0 || !hasNote(o.Notes, "Other!A1:A3", "x14") {
		t.Errorf("x14: %+v notes %+v", o.Validations, o.Notes)
	}
}

// hasNote reports whether notes has one at at whose reason contains
// word.
func hasNote(notes []model.Note, at, word string) bool {
	for _, n := range notes {
		if n.At == at && strings.Contains(n.Reason, word) {
			return true
		}
	}
	return false
}

// dvNoX14 is dvBook without Other's extension list, for the structural
// cases (a row or column shift on Budget would have to rewrite the x14
// formula on Other, which the tool refuses).
func dvNoX14() xlsxtest.Book {
	b := dvBook()
	b.Sheets[1].End = ""
	return b
}

type dvCase struct {
	name string
	book func() xlsxtest.Book
	plan *ops.Plan
	// rng and want are read --range rng's validations after the plan;
	// part are substrings Budget's sheet part must hold, nopart those it
	// must not.
	rng, want    string
	part, nopart []string
}

// dvCases are the writing cases of TestValidationsWrite. Their
// expected rows are derived from dvBook by hand: the areas a target
// holds whole are replaced or removed, the rest kept byte for byte.
func dvCases() []dvCase {
	all := "Budget!A1:H20"
	return []dvCase{
		{name: "new list from items", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!G1:G5"), Type: "list", Items: []string{"Yes", "No"}, ShowErrorMessage: ops.Ptr(true)}),
			rng: all, want: "[" + dvA + "," + dvB + "," + dvD + "," + dvE + "," + dvF + `,{"at":"Budget!G1:G5","type":"list","items":["Yes","No"],"show_error_message":true}]`,
			part: []string{`<dataValidations count="6">`, `<dataValidation type="list" showErrorMessage="1" sqref="G1:G5"><formula1>"Yes,No"</formula1></dataValidation></dataValidations>`}},
		{name: "replacing a validation at its areas keeps imeMode", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!A2:A10 C2"), Type: "list", Items: []string{"Yes", "No"}, AllowBlank: ops.Ptr(true)}),
			rng: all, want: `[{"at":"Budget!A2:A10 C2","type":"list","items":["Yes","No"],"allow_blank":true},` + dvB + "," + dvD + "," + dvE + "," + dvF + "]",
			part: []string{`<dataValidations count="5"><dataValidation type="list" allowBlank="1" sqref="A2:A10 C2" imeMode="off"><formula1>"Yes,No"</formula1></dataValidation><dataValidation type="whole"`}},
		{name: "new bounds", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!B2:B5"), Type: "whole", Operator: ops.Ptr("not_between"), Formula1: ops.Ptr("=1"), Formula2: ops.Ptr("=B1*2")}),
			rng: "Budget!B2", want: `[{"at":"Budget!B2:B5","type":"whole","operator":"not_between","formula1":"=1","formula2":"=B1*2"}]`,
			part: []string{`<dataValidation type="whole" operator="notBetween" sqref="B2:B5"><formula1>1</formula1><formula2>B1*2</formula2></dataValidation>`}},
		{name: "an area replaces the validations inside it", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!D1:F5"), Type: "none", ShowInputMessage: ops.Ptr(true), Prompt: &ops.ValidationInput{Text: ops.Ptr("Hi <you>\nline 2")}}),
			rng: all, want: "[" + dvA + "," + dvB + `,{"at":"Budget!D1:F5","type":"none","show_input_message":true,"prompt":{"text":"Hi <you>\nline 2"}}]`,
			part: []string{`<dataValidations count="3">`, `prompt="Hi &lt;you&gt;&#10;line 2"`}, nopart: []string{`sqref="E2:E5"`, `sqref="F1"`, `sqref="D2"`}},
		{name: "several areas", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!G1 G3:H4 G10"), Type: "date", Operator: ops.Ptr("greater_than_or_equal"), Formula1: ops.Ptr("=DATE(2024,1,1)"),
			Error: &ops.ValidationError{Style: ops.Ptr("stop"), Title: ops.Ptr("Date"), Text: ops.Ptr(`"2024" or later`)}}),
			rng: "Budget!H4", want: `[{"at":"Budget!G1 G3:H4 G10","type":"date","operator":"greater_than_or_equal","formula1":"=DATE(2024,1,1)","error":{"style":"stop","title":"Date","text":"\"2024\" or later"}}]`,
			part: []string{`<dataValidation type="date" errorStyle="stop" operator="greaterThanOrEqual" errorTitle="Date" error="&quot;2024&quot; or later" sqref="G1 G3:H4 G10"><formula1>DATE(2024,1,1)</formula1></dataValidation>`}},
		{name: "a whole column is stored as Excel stores it", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!H:H"), Type: "text_length", Operator: ops.Ptr("less_than"), Formula1: ops.Ptr("=10")}),
			rng: "Budget!H7", want: `[{"at":"Budget!H1:H1048576","type":"text_length","operator":"less_than","formula1":"=10"}]`,
			part: []string{`<dataValidation type="textLength" operator="lessThan" sqref="H1:H1048576"><formula1>10</formula1></dataValidation>`}},
		{name: "delete one", plan: ops.NewPlan(&ops.RangeDeleteValidation{At: ops.AtSqref("Budget!D2")}),
			rng: all, want: "[" + dvA + "," + dvB + "," + dvE + "," + dvF + "]", part: []string{`<dataValidations count="4">`}, nopart: []string{`$H$1:$H$3`}},
		{name: "delete several areas", plan: ops.NewPlan(&ops.RangeDeleteValidation{At: ops.AtSqref("Budget!A1:A20 C1:C3")}),
			rng: all, want: "[" + dvB + "," + dvD + "," + dvE + "," + dvF + "]", part: []string{`<dataValidations count="4"><dataValidation type="whole"`}, nopart: []string{`imeMode`}},
		{name: "delete all removes the element", plan: ops.NewPlan(&ops.RangeDeleteValidation{At: ops.AtSqref("Budget!A1:H20")}),
			rng: all, want: `[]`, nopart: []string{`dataValidation`}},
		{name: "row.insert moves a validation the plan wrote", book: dvNoX14, plan: ops.NewPlan(
			&ops.RangeSetValidation{At: ops.AtSqref("Budget!G1"), Type: "list", Items: []string{"x"}},
			&ops.RowInsert{At: ops.AtRows("Budget!1:1"), Position: ops.Before}),
			rng: all, want: `[` + strings.Replace(dvA, "A2:A10 C2", "A3:A11 C3", 1) + "," + strings.Replace(dvB, "B2:B5", "B3:B6", 1) +
				`,{"at":"Budget!D3","type":"list","formula1":"=$H$2:$H$4","show_error_message":true}` +
				`,{"at":"Budget!E3:E6","type":"custom","formula1":"=E3>0","show_error_message":true,"error":{"style":"warning","text":"E must be > 0"}}` +
				"," + strings.Replace(dvF, "F1", "F2", 1) + `,{"at":"Budget!G2","type":"list","items":["x"]}]`},
		{name: "column.delete then a validation over the moved one", book: dvNoX14, plan: ops.NewPlan(
			&ops.ColumnDelete{At: ops.AtCols("Budget!A:A")},
			&ops.RangeSetValidation{At: ops.AtSqref("Budget!B2"), Type: "list", Items: []string{"z"}}),
			rng: all, want: `[{"at":"Budget!B2","type":"list","items":["z"]},` + strings.Replace(dvB, "B2:B5", "A2:A5", 1) +
				`,{"at":"Budget!C2","type":"list","formula1":"=$G$1:$G$3","show_error_message":true}` +
				`,{"at":"Budget!D2:D5","type":"custom","formula1":"=D2>0","show_error_message":true,"error":{"style":"warning","text":"E must be > 0"}}` +
				"," + strings.Replace(dvF, "F1", "E1", 1) + "]",
			part: []string{`sqref="B2" imeMode="off"`}},
		{name: "row.delete removes the validations whose rows all go", book: dvNoX14, plan: ops.NewPlan(
			&ops.RowDelete{At: ops.AtRows("Budget!2:10")},
			&ops.RangeSetValidation{At: ops.AtSqref("Budget!F1"), Type: "decimal", Operator: ops.Ptr("greater_than"), Formula1: ops.Ptr("=0.5"), AllowBlank: ops.Ptr(true)}),
			rng: all, want: `[{"at":"Budget!F1","type":"decimal","operator":"greater_than","formula1":"=0.5","allow_blank":true}]`,
			part: []string{`<dataValidations count="1"><dataValidation type="decimal" operator="greaterThan" allowBlank="1" sqref="F1">`}},
		{name: "column.insert moves validations and their formulas, then one is deleted", book: dvNoX14, plan: ops.NewPlan(
			&ops.ColumnInsert{At: ops.AtCols("Budget!D:D"), Position: ops.Before},
			&ops.RangeDeleteValidation{At: ops.AtSqref("Budget!G1")}),
			rng: all, want: "[" + dvA + "," + dvB + `,{"at":"Budget!E2","type":"list","formula1":"=$I$1:$I$3","show_error_message":true}` +
				`,{"at":"Budget!F2:F5","type":"custom","formula1":"=F2>0","show_error_message":true,"error":{"style":"warning","text":"E must be > 0"}}]`,
			part: []string{`<dataValidations count="4">`}},
		{name: "a sheet with an x14 validation elsewhere", plan: ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Other!C1:C2"), Type: "list", Formula1: ops.Ptr("=Budget!$H$1:$H$3")}),
			rng: "Other!A1:C5", want: "[" + dvO + `,{"at":"Other!C1:C2","type":"list","formula1":"=Budget!$H$1:$H$3"}]`},
	}
}

// TestValidationsWrite: each writing case through Run with the real
// gate: read after write, the sheet part, untouched parts byte for
// byte, no stale-values, atomicity under injected save faults,
// determinism.
func TestValidationsWrite(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range dvCases() {
			t.Run(c.name, func(t *testing.T) {
				book := dvBook
				if c.book != nil {
					book = c.book
				}
				in, before := hlWrite(t, book())
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, c.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				if got := validationsOf(t, written, c.rng); got != c.want {
					t.Errorf("validations:\n got %s\nwant %s", got, c.want)
				}
				part := partOf(t, written, "xl/worksheets/sheet1.xml")
				for _, s := range c.part {
					if !strings.Contains(part, s) {
						t.Errorf("sheet lacks %s:\n%s", s, part)
					}
				}
				for _, s := range c.nopart {
					if strings.Contains(part, s) {
						t.Errorf("sheet keeps %s", s)
					}
				}
				checkUntouched(t, before, written, res.Parts)
				checkUnitsRoundTrip(t, written, res)
				for _, h := range res.Hazards {
					if h.Kind == "stale-values" && c.book == nil {
						t.Errorf("a validation write reported stale-values")
					}
				}
				again := filepath.Join(t.TempDir(), "again.xlsx")
				if _, err := Run(in, c.plan, Options{Out: again}); err != nil {
					t.Fatal(err)
				}
				if b, _ := os.ReadFile(again); !bytes.Equal(b, written) { //nolint:gosec // test output
					t.Error("a second run wrote different bytes")
				}
				checkAtomic(t, in, before, c.plan)
			})
		}
	})
}

// sendBackValidation is the range.set_validation that writes e as read
// shows it.
func sendBackValidation(e read.ValidationEntry) *ops.RangeSetValidation {
	o := &ops.RangeSetValidation{At: ops.AtSqref(e.At), Type: e.Type, Items: e.Items}
	for _, f := range []struct {
		v string
		p **string
	}{{e.Operator, &o.Operator}, {e.Formula1, &o.Formula1}, {e.Formula2, &o.Formula2}} {
		if f.v != "" {
			*f.p = ops.Ptr(f.v)
		}
	}
	for _, f := range []struct {
		v bool
		p **bool
	}{{e.AllowBlank, &o.AllowBlank}, {e.ShowDropDown, &o.ShowDropDown}, {e.ShowInputMessage, &o.ShowInputMessage}, {e.ShowErrorMessage, &o.ShowErrorMessage}} {
		if f.v {
			*f.p = ops.Ptr(true)
		}
	}
	opt := func(s string) *string {
		if s == "" {
			return nil
		}
		return ops.Ptr(s)
	}
	if e.Prompt != nil {
		o.Prompt = &ops.ValidationInput{Title: opt(e.Prompt.Title), Text: opt(e.Prompt.Text)}
	}
	if e.Error != nil {
		o.Error = &ops.ValidationError{Style: opt(e.Error.Style), Title: opt(e.Error.Title), Text: opt(e.Error.Text)}
	}
	return o
}

// TestValidationsIdentity: every validation read shows, sent back as
// range.set_validation (through its JSON, as an agent sends it), and a
// delete over cells without validations, write nothing.
func TestValidationsIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, dvBook())
		var plan strings.Builder
		plan.WriteString(`{"ops":[`)
		for _, rng := range []string{"Budget!A1:H20", "Other!A1:H20"} {
			c, err := read.Cells(before, read.CellsRequest{Range: rng}, read.Options{})
			if err != nil {
				t.Fatal(err)
			}
			for _, e := range c.Validations {
				b, err := cli.Marshal(e)
				if err != nil {
					t.Fatal(err)
				}
				plan.WriteString(`{"op":"range.set_validation",` + string(b[1:]) + ",")
			}
		}
		plan.WriteString(`{"op":"range.delete_validation","at":"Budget!G1:H9 A20"},{"op":"range.delete_validation","at":"Other!C1:D3"},` +
			// A validation set and deleted in one plan leaves nothing.
			`{"op":"range.set_validation","at":"Budget!G1","type":"list","items":["a"]},{"op":"range.delete_validation","at":"Budget!G1"}]}`)
		p, errs := ops.ParsePlan([]byte(plan.String()))
		if len(errs) > 0 {
			t.Fatalf("%v\n%s", errs, plan.String())
		}
		if len(p.Ops) != 10 {
			t.Fatalf("%d ops", len(p.Ops))
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, p, Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 || len(res.Changed) != 0 {
			t.Errorf("identity write: saved %q parts %v changed %s", res.Saved, res.Parts, res.Changed)
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Error("an identity write wrote a file")
		}
	})
}

// TestValidationsRefused: what the ops refuse, with the code and path.
func TestValidationsRefused(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, dvBook())
		opaque := dvBook()
		opaque.Sheets[1].Tail = `<dataValidations count="1"><dataValidation type="list" sqref="D1"><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="x12ac" xmlns:x12ac="http://schemas.microsoft.com/office/spreadsheetml/2011/1/ac"><x12ac:list>1,"2,3"</x12ac:list></mc:Choice><mc:Fallback><formula1>"1,2,3"</formula1></mc:Fallback></mc:AlternateContent></dataValidation></dataValidations>`
		opaqueIn, _ := hlWrite(t, opaque)
		for _, c := range []struct {
			name, in, plan, code, path string
		}{
			{"cuts a validation", in, `{"ops":[{"op":"range.set_validation","at":"Budget!B1:F5","type":"none"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"delete cuts a validation", in, `{"ops":[{"op":"range.delete_validation","at":"Budget!A2:A5"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"x14 set", in, `{"ops":[{"op":"range.set_validation","at":"Other!A2","type":"list","items":["a"]}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"x14 delete", in, `{"ops":[{"op":"range.delete_validation","at":"Other!A1:C3"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"replace unmodeled markup", opaqueIn, `{"ops":[{"op":"range.set_validation","at":"Other!D1","type":"list","items":["a"]}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"type", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"textLength","formula1":"=1"}]}`, cli.CodeInvalidOperation, "ops[0].type"},
			{"operator", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"whole","operator":"lessThan","formula1":"=1"}]}`, cli.CodeInvalidOperation, "ops[0].operator"},
			{"style", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"none","error":{"style":"fatal"}}]}`, cli.CodeInvalidOperation, "ops[0].error"},
			{"items with whole", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"whole","items":["1"]}]}`, cli.CodeInvalidOperation, "ops[0].items"},
			{"item with a comma", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"list","items":["a,b"]}]}`, cli.CodeInvalidOperation, "ops[0].items"},
			{"formula without =", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"list","formula1":"Yes,No"}]}`, cli.CodeInvalidOperation, "ops[0].formula1"},
			{"bad formula", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"custom","formula1":"=(1"}]}`, cli.CodeInvalidOperation, "ops[0].formula1"},
			{"between without formula2", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"decimal","formula1":"=1"}]}`, cli.CodeInvalidOperation, "ops[0].formula2"},
			{"no formula1", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"list"}]}`, cli.CodeInvalidOperation, "ops[0].formula1"},
			{"none with a formula", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"none","formula1":"=1"}]}`, cli.CodeInvalidOperation, "ops[0].formula1"},
			{"overlapping areas", in, `{"ops":[{"op":"range.delete_validation","at":"Budget!A1:B2 B2"}]}`, cli.CodeInvalidOperation, "ops[0].at"},
			{"two sheets", in, `{"ops":[{"op":"range.delete_validation","at":"Budget!A1 Other!B2"}]}`, cli.CodeInvalidOperation, "ops[0].at"},
			{"dollar", in, `{"ops":[{"op":"range.delete_validation","at":"Budget!A1 $B$2"}]}`, cli.CodeInvalidOperation, "ops[0].at"},
			{"control character", in, `{"ops":[{"op":"range.set_validation","at":"Budget!G1","type":"none","prompt":{"text":"\u0001"}}]}`, cli.CodeInvalidOperation, "ops[0].prompt"},
			{"no such sheet", in, `{"ops":[{"op":"range.set_validation","at":"Gone!A1","type":"none"}]}`, cli.CodeNotFound, "ops[0].at"},
		} {
			t.Run(c.name, func(t *testing.T) {
				p, errs := ops.ParsePlan([]byte(c.plan))
				var err error
				if len(errs) > 0 {
					err = errs
				} else {
					_, err = Run(c.in, p, Options{DryRun: true})
				}
				code, path := errCodePath(err)
				if code != c.code || path != c.path {
					t.Errorf("got %s at %s (%v), want %s at %s", code, path, err, c.code, c.path)
				}
			})
		}
		// The unmodeled validation can be deleted, and read leaves it out
		// with a note.
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(opaqueIn, ops.NewPlan(&ops.RangeDeleteValidation{At: ops.AtSqref("Other!D1")}), Options{Out: out}); err != nil {
			t.Fatalf("delete unmodeled: %v", err)
		}
		_, data := hlWrite(t, opaque)
		c, err := read.Cells(data, read.CellsRequest{Range: "Other!D1"}, read.Options{})
		if err != nil || len(c.Validations) != 0 || !hasNote(c.Notes, "Other!D1", "does not model") {
			t.Errorf("unmodeled read: %v %+v %+v", err, c.Validations, c.Notes)
		}
	})
}

// TestValidationsLibreOffice: LibreOffice, converting a written workbook
// to xlsx again (a render check, not a validity check: no Office app is
// run), keeps the validations the plan wrote and kept and drops the one
// it deleted. Needs DD_SOFFICE or soffice.
func TestValidationsLibreOffice(t *testing.T) {
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if bin == "" {
		t.Skip("no LibreOffice (set DD_SOFFICE)")
	}
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, dvBook())
		dir := t.TempDir()
		out := filepath.Join(dir, "written.xlsx")
		p := ops.NewPlan(
			&ops.RangeSetValidation{At: ops.AtSqref("Budget!G1:G10"), Type: "list", Items: []string{"Yes", "No", "Maybe"}, AllowBlank: ops.Ptr(true),
				ShowInputMessage: ops.Ptr(true), ShowErrorMessage: ops.Ptr(true), Prompt: &ops.ValidationInput{Title: ops.Ptr("Answer"), Text: ops.Ptr("Pick one")}},
			&ops.RangeSetValidation{At: ops.AtSqref("Budget!B2:B5"), Type: "whole", Operator: ops.Ptr("greater_than"), Formula1: ops.Ptr("=10"), ShowErrorMessage: ops.Ptr(true)},
			&ops.RangeDeleteValidation{At: ops.AtSqref("Budget!D2")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		profile := (&url.URL{Scheme: "file", Path: filepath.ToSlash(filepath.Join(dir, "profile"))}).String()
		conv := filepath.Join(dir, "conv")
		if b, err := soffice.Run(soffice.Within(t, 2*time.Minute), "", bin, "-env:UserInstallation="+profile, "--headless", "--norestore", "--nologo",
			"--nodefault", "--nolockcheck", "--convert-to", "xlsx", "--outdir", conv, out); err != nil {
			t.Fatalf("soffice: %v: %s", err, b)
		}
		data, err := os.ReadFile(filepath.Join(conv, "written.xlsx")) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		got := validationsOf(t, data, "Budget!A1:H20")
		t.Logf("LibreOffice's validations: %s", got)
		for _, want := range []string{`"items":["Yes","No","Maybe"]`, `"title":"Answer","text":"Pick one"`, `"operator":"greater_than","formula1":"=10"`, `"Male","Female"`, `"formula1":"=E2>0"`} {
			if !strings.Contains(got, want) {
				t.Errorf("LibreOffice lost %s", want)
			}
		}
		if strings.Contains(got, "$H$1:$H$3") {
			t.Error("LibreOffice kept the deleted validation")
		}
	})
}

// TestValidationsKeepStoredFormula: a stored formula Store would write
// differently (a future function without its _xlfn. prefix, as some
// writers store it) is shown as stored, sent back as a no-op, and kept
// as stored when another field of the validation changes; a new formula
// is stored with the prefix.
func TestValidationsKeepStoredFormula(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := dvBook()
		b.Sheets[1].Tail = `<dataValidations count="1"><dataValidation type="custom" sqref="D1"><formula1>concat(A1,"x")="ax"</formula1></dataValidation></dataValidations>`
		in, before := hlWrite(t, b)
		want := `[{"at":"Other!D1","type":"custom","formula1":"=concat(A1,\"x\")=\"ax\""}]`
		if got := validationsOf(t, before, "Other!D1"); got != want {
			t.Fatalf("read %s, want %s", got, want)
		}
		same := ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Other!D1"), Type: "custom", Formula1: ops.Ptr(`=concat(A1,"x")="ax"`)})
		res, err := Run(in, same, Options{DryRun: true})
		if err != nil || len(res.Parts) != 0 {
			t.Fatalf("send back: %v, parts %v", err, res.Parts)
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		changed := ops.NewPlan(
			&ops.RangeSetValidation{At: ops.AtSqref("Other!D1"), Type: "custom", Formula1: ops.Ptr(`=concat(A1,"x")="ax"`), AllowBlank: ops.Ptr(true)},
			&ops.RangeSetValidation{At: ops.AtSqref("Other!E1"), Type: "custom", Formula1: ops.Ptr(`=concat(A1,"x")="ax"`)})
		if _, err := Run(in, changed, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		part := partOf(t, written, "xl/worksheets/sheet2.xml")
		for _, s := range []string{`sqref="D1"><formula1>concat(A1,"x")="ax"</formula1>`, `sqref="E1"><formula1>_xlfn.concat(A1,"x")="ax"</formula1>`} {
			if !strings.Contains(part, s) {
				t.Errorf("sheet lacks %s:\n%s", s, part)
			}
		}
	})
}
