package shift

import (
	"errors"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// xrefTail is the conditional formatting and validations of sheet Data
// in hunt 6's xref.xlsx: formulas that name cells of sheet Other.
const xrefTail = `<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!$B$1</formula></cfRule></conditionalFormatting>` +
	`<dataValidations count="2"><dataValidation type="list" sqref="A1:A3"><formula1>Other!$A$1:$A$3</formula1></dataValidation>` +
	`<dataValidation type="custom" sqref="B1:B3"><formula1>B1&gt;Other!$B$1</formula1></dataValidation></dataValidations>`

// xrefWorkspace opens a workbook of sheets Data (with tail after its
// sheetData, and ext as its End markup) and Other (three values in
// column A) as an edit workspace.
func xrefWorkspace(t *testing.T, tail, ext string) *edit.Workspace {
	t.Helper()
	return xrefWorkspaceNamed(t, "Data", tail, ext)
}

// xrefWorkspaceNamed is xrefWorkspace with the first sheet named data.
func xrefWorkspaceNamed(t *testing.T, data, tail, ext string) *edit.Workspace {
	t.Helper()
	return openBook(t, xlsxtest.Book{
		Dxfs: []string{`<font><b/></font>`},
		Sheets: []xlsxtest.Sheet{
			{Name: data, Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, Tail: tail, End: ext},
			{Name: "Other", Rows: otherRows},
		},
	})
}

// otherRows are sheet Other's rows in the xref workbooks: three values
// in column A.
const otherRows = `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row>`

// xrefWorkspaceRows is xrefWorkspace with rows as sheet Data's rows and
// no tail.
func xrefWorkspaceRows(t *testing.T, rows string) *edit.Workspace {
	t.Helper()
	return openBook(t, xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Data", Rows: rows}, {Name: "Other", Rows: otherRows}}})
}

// openBook writes b and opens it as an edit workspace, closed when the
// test ends.
func openBook(t *testing.T, b xlsxtest.Book) *edit.Workspace {
	t.Helper()
	path, err := b.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := pkg.Close(); err != nil {
			t.Error(err)
		}
	})
	ws, err := edit.New(pkg)
	if err != nil {
		t.Fatal(err)
	}
	return ws
}

// element returns the top-level element local of sheet name in ws.
func element(t *testing.T, ws *edit.Workspace, name, local string) string {
	t.Helper()
	s, err := ws.Sheet(name)
	if err != nil {
		t.Fatal(err)
	}
	xml, _, err := s.Element(local)
	if err != nil {
		t.Fatal(err)
	}
	return xml
}

// TestApplyOtherSheetFormats: a row or column shift of sheet Other
// adjusts the conditional formatting and data validation formulas of
// sheet Data that name Other's cells (hunt 6 #1), as it adjusts Data's
// cell formulas; their ranges, on Data, stay. A reference a delete
// removes becomes #REF! with a ref-error hazard naming the block.
func TestApplyOtherSheetFormats(t *testing.T) {
	cases := []struct {
		name     string
		e        formula.Edit
		cf, dv   string
		adjusted int
		refs     []string
	}{
		{
			name: "insert row before 1",
			e:    formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 1, Count: 1},
			cf:   `<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!$B$2</formula></cfRule></conditionalFormatting>`,
			dv: `<dataValidations count="2"><dataValidation type="list" sqref="A1:A3"><formula1>Other!$A$2:$A$4</formula1></dataValidation>` +
				`<dataValidation type="custom" sqref="B1:B3"><formula1>B1&gt;Other!$B$2</formula1></dataValidation></dataValidations>`,
			adjusted: 3,
		},
		{
			name: "delete row 1",
			e:    formula.Edit{Sheet: "Other", Kind: formula.DeleteRows, At: 1, Count: 1},
			cf:   `<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!#REF!</formula></cfRule></conditionalFormatting>`,
			dv: `<dataValidations count="2"><dataValidation type="list" sqref="A1:A3"><formula1>Other!$A$1:$A$2</formula1></dataValidation>` +
				`<dataValidation type="custom" sqref="B1:B3"><formula1>B1&gt;Other!#REF!</formula1></dataValidation></dataValidations>`,
			adjusted: 3,
			refs:     []string{"Data!A1:C3", "Data!B1:B3"},
		},
		{
			name: "insert column A",
			e:    formula.Edit{Sheet: "Other", Kind: formula.InsertCols, At: 1, Count: 1},
			cf:   `<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!$C$1</formula></cfRule></conditionalFormatting>`,
			dv: `<dataValidations count="2"><dataValidation type="list" sqref="A1:A3"><formula1>Other!$B$1:$B$3</formula1></dataValidation>` +
				`<dataValidation type="custom" sqref="B1:B3"><formula1>B1&gt;Other!$C$1</formula1></dataValidation></dataValidations>`,
			adjusted: 3,
		},
		{
			name:     "insert row after the references",
			e:        formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 9, Count: 1},
			cf:       `<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!$B$1</formula></cfRule></conditionalFormatting>`,
			dv:       xrefTail[len(`<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!$B$1</formula></cfRule></conditionalFormatting>`):],
			adjusted: 0,
		},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			ws := xrefWorkspace(t, xrefTail, "")
			rep, err := Apply(ws, c.e)
			if err != nil {
				t.Fatal(err)
			}
			if got := element(t, ws, "Data", "conditionalFormatting"); got != c.cf {
				t.Errorf("conditionalFormatting:\n got %s\nwant %s", got, c.cf)
			}
			if got := element(t, ws, "Data", "dataValidations"); got != c.dv {
				t.Errorf("dataValidations:\n got %s\nwant %s", got, c.dv)
			}
			if rep.Adjusted["Data"] != c.adjusted {
				t.Errorf("Adjusted = %v, want Data %d", rep.Adjusted, c.adjusted)
			}
			if !slices.Equal(rep.RefErrors, c.refs) {
				t.Errorf("RefErrors = %q, want %q", rep.RefErrors, c.refs)
			}
		})
	}
}

// TestApplyOtherSheetFormatsSeveral: every conditionalFormatting
// element of another sheet is adjusted, not only the first.
func TestApplyOtherSheetFormatsSeveral(t *testing.T) {
	two := `<conditionalFormatting sqref="A1"><cfRule type="expression" dxfId="0" priority="1"><formula>Other!$A$1=1</formula></cfRule></conditionalFormatting>` +
		`<conditionalFormatting sqref="B1"><cfRule type="expression" dxfId="0" priority="2"><formula>Other!$A$2=1</formula></cfRule></conditionalFormatting>`
	ws := xrefWorkspace(t, two, "")
	if _, err := Apply(ws, formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 1, Count: 2}); err != nil {
		t.Fatal(err)
	}
	want := `<conditionalFormatting sqref="A1"><cfRule type="expression" dxfId="0" priority="1"><formula>Other!$A$3=1</formula></cfRule></conditionalFormatting>` +
		`<conditionalFormatting sqref="B1"><cfRule type="expression" dxfId="0" priority="2"><formula>Other!$A$4=1</formula></cfRule></conditionalFormatting>`
	if got := element(t, ws, "Data", "conditionalFormatting"); got != want {
		t.Errorf("conditionalFormatting:\n got %s\nwant %s", got, want)
	}
}

// x14List is an extension list of sheet Data with an x14 list
// validation of cells A1:A3 from Other!$A$1:$A$3.
const x14List = `<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
	`<x14:dataValidations count="1" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidation type="list">` +
	`<x14:formula1><xm:f>Other!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>A1:A3</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>`

// TestApplyOtherSheetX14: an x14 formula (extension list) on another
// sheet that a shift would move is refused, as the contract's
// structural list refuses x14 extension references at or after the
// point; one the shift leaves alone does not stop it.
func TestApplyOtherSheetX14(t *testing.T) {
	ws := xrefWorkspace(t, "", x14List)
	_, err := Apply(ws, formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 2, Count: 1})
	var r *Refused
	if !errors.As(err, &r) {
		t.Fatalf("Apply = %v, want *Refused", err)
	}
	if len(ws.Touched()) != 0 {
		t.Errorf("refusal wrote: %v", ws.Touched())
	}
	ws = xrefWorkspace(t, "", x14List)
	if _, err := Apply(ws, formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 4, Count: 1}); err != nil {
		t.Errorf("a shift after the x14 references: %v", err)
	}
}

// TestApplyOwnX14Formula: an x14 formula on the edited sheet whose cells
// are before the point but whose reference is after it is refused too
// (its sqref alone passes the extLst guard).
func TestApplyOwnX14Formula(t *testing.T) {
	ws := xrefWorkspace(t, "", x14List)
	_, err := Apply(ws, formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 4, Count: 1})
	if err != nil {
		t.Fatalf("a shift after the x14 cells and references: %v", err)
	}
	own := strings.Replace(x14List, "Other!$A$1:$A$3", "$C$5:$C$9", 1)
	ws = xrefWorkspace(t, "", own)
	_, err = Apply(ws, formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 4, Count: 1})
	var r *Refused
	if !errors.As(err, &r) {
		t.Fatalf("Apply = %v, want *Refused", err)
	}
	if len(ws.Touched()) != 0 {
		t.Errorf("refusal wrote: %v", ws.Touched())
	}
}

// TestApplyOtherSheetRefErrorQuoted: a ref-error id names a sheet whose
// name needs quotes as an address does ('My Data'!A1:C3).
func TestApplyOtherSheetRefErrorQuoted(t *testing.T) {
	ws := xrefWorkspaceNamed(t, "My Data", xrefTail, "")
	rep, err := Apply(ws, formula.Edit{Sheet: "Other", Kind: formula.DeleteRows, At: 1, Count: 1})
	if err != nil {
		t.Fatal(err)
	}
	if want := []string{"'My Data'!A1:C3", "'My Data'!B1:B3"}; !slices.Equal(rep.RefErrors, want) {
		t.Errorf("RefErrors = %q, want %q", rep.RefErrors, want)
	}
}
