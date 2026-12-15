package shift

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestUnlexedFormulaIsUnreadable (ruling C2): a stored formula the
// shift must rewrite that does not lex cleanly is a defect of the
// input in the op's own target: unreadable_target (*edit.Unreadable
// through Apply, *Unlexed from the kernels), with the cell and the
// formula text in the detail, never a *Refused limit of the tool.
func TestUnlexedFormulaIsUnreadable(t *testing.T) {
	ins34 := formula.Edit{Sheet: "Budget", Kind: formula.InsertCols, At: 4, Count: 34}
	for _, tc := range []struct {
		name, xml, where, text string
	}{
		{"plain", `<sheetData><row r="2"><c r="B2"><f>#N/D1</f></c></row></sheetData>`, "Budget!B2", "#N/D1"},
		{"array", `<sheetData><row r="2"><c r="B2"><f t="array" ref="B2">#N/D1</f></c></row></sheetData>`, "Budget!B2", "#N/D1"},
		{"shared master", `<sheetData><row r="2"><c r="B2"><f t="shared" ref="B2:B3" si="0">#N/D1</f></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row></sheetData>`, "Budget!B2", "#N/D1"},
	} {
		_, _, err := SheetData(tc.xml, own, ins34)
		var u *Unlexed
		if !errors.As(err, &u) || u.Where != tc.where || u.Text != tc.text {
			t.Errorf("%s: SheetData = %v, want *Unlexed at %s with %q", tc.name, err, tc.where, tc.text)
		}
	}
	// A shift that leaves the formula lexing as it did is not refused.
	if _, _, err := SheetData(`<sheetData><row r="2"><c r="B2"><f>#N/D1</f></c></row></sheetData>`, own, formula.Edit{Sheet: "Budget", Kind: formula.InsertCols, At: 4, Count: 1}); err != nil {
		t.Errorf("a shift the formula survives: %v", err)
	}
	// A well-formed formula the shift refuses stays a limit of the tool.
	_, _, err := SheetData(`<sheetData><row r="2"><c r="B2"><f>XFD1</f></c></row></sheetData>`, own, formula.Edit{Sheet: "Budget", Kind: formula.InsertCols, At: 1, Count: 1})
	var r *Refused
	if !errors.As(shiftError(err, "Budget"), &r) {
		t.Errorf("a reference past XFD: %v, want *Refused", err)
	}
	// Another sheet's formula that does not lex and names the sheet.
	doc := `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>Budget!A2&amp;?</f></c></row></sheetData></worksheet>`
	_, _, err = OtherSheet(doc, formula.Sheets{Own: "Other", Order: own.Order}, insRow2)
	var u *Unlexed
	if !errors.As(err, &u) || u.Where != "Other!A1" || u.Text != "Budget!A2&?" || u.Target != "sheet:Other" {
		t.Errorf("OtherSheet = %v, want *Unlexed at Other!A1", err)
	}
	var un *edit.Unreadable
	if !errors.As(shiftError(err, "Budget"), &un) || un.Target != "sheet:Other" || !strings.Contains(un.Detail, "Other!A1") || !strings.Contains(un.Detail, "Budget!A2&?") {
		t.Errorf("shiftError(%v) = %+v, want *edit.Unreadable naming Other!A1", err, un)
	}
}

// TestApplyUnlexedFormula (ruling C2) through Apply: the formula on the
// edited sheet refuses as unreadable and writes nothing; the same
// workbook shifted on another sheet, whose edit touches no reference of
// the formula, applies.
func TestApplyUnlexedFormula(t *testing.T) {
	cases := []struct {
		e    formula.Edit
		fail bool
	}{
		{formula.Edit{Sheet: "Data", Kind: formula.InsertCols, At: 4, Count: 34}, true},
		{formula.Edit{Sheet: "Other", Kind: formula.InsertCols, At: 4, Count: 34}, false},
	}
	for _, c := range cases {
		ws := xrefWorkspaceRows(t, `<row r="2"><c r="B2"><f>#N/D1</f></c></row>`)
		_, err := Apply(ws, c.e)
		if !c.fail {
			if err != nil {
				t.Errorf("%+v: %v", c.e, err)
			}
			continue
		}
		var u *edit.Unreadable
		if !errors.As(err, &u) || u.Target != "sheet:Data" || !strings.Contains(u.Detail, "Data!B2") || !strings.Contains(u.Detail, "#N/D1") {
			t.Errorf("%+v: Apply = %v, want *edit.Unreadable naming Data!B2 and #N/D1", c.e, err)
		}
		if len(ws.Touched()) != 0 {
			t.Errorf("refusal wrote: %v", ws.Touched())
		}
	}
}
