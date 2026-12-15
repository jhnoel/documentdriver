package apply

import (
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// hazardsOf returns res's hazards of kind as "id" or, with detail,
// "id=detail", in order; a hazard whose new is false is marked " old".
func hazardsOf(res *Result, kind string, detail bool) []string {
	var out []string
	for _, h := range res.Hazards {
		if h.Kind != kind {
			continue
		}
		s := h.ID
		if detail {
			s += "=" + h.Detail
		}
		if !h.New {
			s += " old"
		}
		out = append(out, s)
	}
	return out
}

// c12Book has Data!F2 reading Gone!A1 and a conditional format over
// Data!A1:A9 whose formula reads Gone: deleting Gone gives the ref-error
// hazards Data!F2 and Data!A1:A9.
func c12Book() xlsxtest.Book {
	return xlsxtest.Book{
		Dxfs: []string{`<dxf><font><b/></font></dxf>`},
		Sheets: []xlsxtest.Sheet{
			{Name: "Data", Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="F2"><f>Gone!A1</f><v>0</v></c></row>`,
				Tail: `<conditionalFormatting sqref="A1:A9"><cfRule type="expression" dxfId="0" priority="1"><formula>Gone!$A$1&gt;0</formula></cfRule></conditionalFormatting>`},
			{Name: "Gone", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
		},
	}
}

// TestRefErrorIDsFollowPlan holds ruling C12: a ref-error hazard's id is
// an address in the output. One an earlier op reported follows later
// inserts, deletes and renames of the plan (a block's range as the
// shift moves it), and one whose cell a later op removed is gone. The
// dry run and the res run give the same ids.
func TestRefErrorIDsFollowPlan(t *testing.T) {
	xlsxtest.Skip(t, func() {
		del := &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}
		for _, tc := range []struct {
			name  string
			specs []ops.Spec
			want  []string
		}{
			{"delete alone", []ops.Spec{del}, []string{"Data!A1:A9", "Data!F2"}},
			{"then row.insert 3 at 1", []ops.Spec{del, &ops.RowInsert{At: ops.AtRows("Data!1:1"), Position: ops.Before, Count: ops.Ptr(3)}},
				[]string{"Data!A4:A12", "Data!F5"}},
			{"then rename", []ops.Spec{del, &ops.SheetRename{At: ops.AtSheet("sheet:Data"), Name: "Facts"}},
				[]string{"Facts!A1:A9", "Facts!F2"}},
			{"then row.delete 2:2", []ops.Spec{del, &ops.RowDelete{At: ops.AtRows("Data!2:2")}},
				[]string{"Data!A1:A8"}},
			{"then column.insert at A, rename, row.insert", []ops.Spec{del, &ops.ColumnInsert{At: ops.AtCols("Data!A:A"), Position: ops.Before},
				&ops.SheetRename{At: ops.AtSheet("sheet:Data"), Name: "My Facts"}, &ops.RowInsert{At: ops.AtRows("'My Facts'!1:1"), Position: ops.Before}},
				[]string{"'My Facts'!B2:B10", "'My Facts'!G3"}},
		} {
			in, before := hlWrite(t, c12Book())
			dry, err := Run(in, ops.NewPlan(tc.specs...), Options{DryRun: true})
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			res, err := Run(in, ops.NewPlan(tc.specs...), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			got, gotDry := hazardsOf(res, "ref-error", false), hazardsOf(dry, "ref-error", false)
			if !slices.Equal(got, tc.want) {
				t.Errorf("%s: ref-error ids %q, want %q", tc.name, got, tc.want)
			}
			if !slices.Equal(got, gotDry) {
				t.Errorf("%s: dry run ids %q, real run %q", tc.name, gotDry, got)
			}
			if bad := resultMismatches(t, before, outputOr(res, before), res, specRenames(tc.specs)...); len(bad) > 0 {
				t.Errorf("%s: %q", tc.name, bad)
			}
		}
	})
}

// c10Book has Data's cell hyperlinks to Other!A1 (A1), Keep!B2 (B1) and
// Ghost!A1 (C1, a sheet the input lacks), and an external link with a
// location naming Other (D1, a place in the other file); Data's drawing
// has a hyperlink to #Other!A1 and a shape whose text links Other!$A$1;
// Data's form control links cell Other!$B$1. Without parts, Data has
// the cell hyperlinks alone (no drawing, which a row shift refuses).
func c10Book(parts bool) xlsxtest.Book {
	const nsX14 = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"
	data := xlsxtest.Sheet{Name: "Data", Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row>`,
		Tail: `<hyperlinks><hyperlink ref="A1" location="Other!A1" display="go"/><hyperlink ref="B1" location="Keep!B2"/>` +
			`<hyperlink ref="C1" location="Ghost!A1"/><hyperlink ref="D1" r:id="rIdH" location="Other!A1"/></hyperlinks>`,
		Rels: []string{`<Relationship Id="rIdH" Type="` + ctypes.RelHyperlink + `" Target="https://example.com/book.xlsx" TargetMode="External"/>`}}
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{data,
		{Name: "Other", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
		{Name: "Keep", Rows: `<row r="2"><c r="B2"><v>1</v></c></row>`},
	}}
	if !parts {
		return b
	}
	b.Sheets[0].End = `<drawing r:id="rIdDr"/>`
	b.Sheets[0].Rels = append(b.Sheets[0].Rels, `<Relationship Id="rIdDr" Type="`+ctypes.RelDrawing+`" Target="../drawings/drawing1.xml"/>`,
		`<Relationship Id="rIdC" Type="`+ctypes.RelCtrlProp+`" Target="../ctrlProps/ctrlProp1.xml"/>`)
	b.Parts = []xlsxtest.Part{
		{Name: "xl/drawings/drawing1.xml", ContentType: ctypes.CTDrawing,
			Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
				`<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">` +
				`<xdr:oneCellAnchor><xdr:from><xdr:col>3</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>3</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:ext cx="914400" cy="457200"/>` +
				`<xdr:sp macro="" textlink="Other!$A$1"><xdr:nvSpPr><xdr:cNvPr id="2" name="Box"><a:hlinkClick r:id="rId1"/></xdr:cNvPr><xdr:cNvSpPr/></xdr:nvSpPr>` +
				`<xdr:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr></xdr:sp><xdr:clientData/></xdr:oneCellAnchor></xdr:wsDr>`},
		{Name: "xl/drawings/_rels/drawing1.xml.rels", ContentType: ctypes.CTPackageRelationships,
			Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
				`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="` + ctypes.RelHyperlink + `" Target="#Other!A1"/></Relationships>`},
		{Name: "xl/ctrlProps/ctrlProp1.xml", ContentType: ctypes.CTMsExcelControlproperties,
			Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
				`<formControlPr xmlns="` + nsX14 + `" objectType="CheckBox" fmlaLink="Other!$B$1" lockText="1"/>`},
	}
	return b
}

// TestDanglingLink holds ruling C10: sheet.delete reports each
// hyperlink, drawing text link and form control cell link left naming
// the deleted sheet as a dangling-link hazard (new; id the hyperlink's
// cell, or the sheet holding the drawing or control; detail the
// location or formula), leaves the reference's bytes as they were, and
// reports none for a location naming another sheet, a sheet the input
// lacked, an external file, or a sheet the plan makes again (R1). Ids
// are addresses in the output (C12).
func TestDanglingLink(t *testing.T) {
	xlsxtest.Skip(t, func() {
		del := &ops.SheetDelete{At: ops.AtSheet("sheet:Other")}
		all := []string{"Data!A1=Other!A1", "sheet:Data=Other!A1", "sheet:Data=Other!$A$1", "sheet:Data=Other!$B$1"}
		for _, tc := range []struct {
			name      string
			specs     []ops.Spec
			want      []string
			cellsOnly bool
		}{
			{"delete", []ops.Spec{del}, all, false},
			{"delete, add again", []ops.Spec{del, &ops.SheetAdd{Name: "Other"}}, nil, false},
			{"delete, rename Keep to other", []ops.Spec{del, &ops.SheetRename{At: ops.AtSheet("sheet:Keep"), Name: "other"}}, nil, false},
			{"delete another sheet", []ops.Spec{&ops.SheetDelete{At: ops.AtSheet("sheet:Keep")}}, []string{"Data!B1=Keep!B2"}, false},
			{"delete, row.insert", []ops.Spec{del, &ops.RowInsert{At: ops.AtRows("Data!1:1"), Position: ops.Before, Count: ops.Ptr(2)}}, []string{"Data!A3=Other!A1"}, true},
			{"delete, rename Data", []ops.Spec{del, &ops.SheetRename{At: ops.AtSheet("sheet:Data"), Name: "Facts"}},
				[]string{"Facts!A1=Other!A1", "sheet:Facts=Other!A1", "sheet:Facts=Other!$A$1", "sheet:Facts=Other!$B$1"}, false},
			{"delete, delete the link", []ops.Spec{del, &ops.RangeDeleteHyperlink{At: ops.AtRange("Data!A1")}},
				[]string{"sheet:Data=Other!A1", "sheet:Data=Other!$A$1", "sheet:Data=Other!$B$1"}, false},
		} {
			in, before := hlWrite(t, c10Book(!tc.cellsOnly))
			out := filepath.Join(t.TempDir(), "out.xlsx")
			res, err := Run(in, ops.NewPlan(tc.specs...), Options{Out: out})
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			dry, err := Run(in, ops.NewPlan(tc.specs...), Options{DryRun: true})
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			got := hazardsOf(res, "dangling-link", true)
			if !slices.Equal(got, tc.want) {
				t.Errorf("%s: dangling-link %q, want %q", tc.name, got, tc.want)
			}
			if gotDry := hazardsOf(dry, "dangling-link", true); !slices.Equal(got, gotDry) {
				t.Errorf("%s: dry run %q, res run %q", tc.name, gotDry, got)
			}
			if bad := resultMismatches(t, before, outputOr(res, before), res, specRenames(tc.specs)...); len(bad) > 0 {
				t.Errorf("%s: %q", tc.name, bad)
			}
			if tc.name == "delete" {
				parts, err := xlsxtest.Parts(res.Output)
				if err != nil {
					t.Fatal(err)
				}
				for name, want := range map[string]string{
					"xl/worksheets/sheet1.xml":            `<hyperlink ref="A1" location="Other!A1" display="go"/>`,
					"xl/drawings/_rels/drawing1.xml.rels": `Target="#Other!A1"`,
					"xl/drawings/drawing1.xml":            `textlink="Other!$A$1"`,
					"xl/ctrlProps/ctrlProp1.xml":          `fmlaLink="Other!$B$1"`,
				} {
					if !strings.Contains(string(parts[name]), want) {
						t.Errorf("%s: %s lacks %s (the reference is left as it was)", tc.name, name, want)
					}
				}
			}
		}
	})
}

// TestEdgeDeleted holds the deleted side of ruling C7: an insert that
// pushes formatting alone past the last row or column lists the rows or
// columns it dropped in deleted, by their input numbers; a run that
// still reaches the edge with the same attributes, so that the last
// column reads as before, lists nothing; a value there still refuses.
func TestEdgeDeleted(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, tc := range []struct {
			name      string
			head      string
			rows      string
			op        ops.Spec
			deleted   []string
			refuseFor string
		}{
			{"run to the edge", `<cols><col min="5" max="16384" width="9" customWidth="1"/></cols>`, `<row r="1"><c r="A1"><v>1</v></c></row>`,
				&ops.ColumnInsert{At: ops.AtCols("S!G:G"), Position: ops.Before}, []string{}, ""},
			{"run at the edge only", `<cols><col min="16384" max="16384" width="30" customWidth="1"/></cols>`, `<row r="1"><c r="A1"><v>1</v></c></row>`,
				&ops.ColumnInsert{At: ops.AtCols("S!G:G"), Position: ops.Before}, []string{"S!XFD:XFD"}, ""},
			{"formatted last row", "", `<row r="1"><c r="A1"><v>1</v></c></row><row r="1048576" ht="30" customHeight="1"/>`,
				&ops.RowInsert{At: ops.AtRows("S!5:5"), Position: ops.Before}, []string{"S!1048576:1048576"}, ""},
			{"styled cell at XFD", "", `<row r="1"><c r="A1"><v>1</v></c><c r="XFD1" s="1"/></row>`,
				&ops.ColumnInsert{At: ops.AtCols("S!B:B"), Position: ops.Before}, []string{"S!XFD:XFD"}, ""},
			{"two styled columns, three inserted", "", `<row r="1"><c r="A1"><v>1</v></c><c r="XFC1" s="1"/><c r="XFD1" s="1"/></row>`,
				&ops.ColumnInsert{At: ops.AtCols("S!B:B"), Position: ops.Before, Count: ops.Ptr(3)}, []string{"S!XFC:XFD"}, ""},
			{"value at XFD", "", `<row r="1"><c r="A1"><v>1</v></c><c r="XFD1"><v>1</v></c></row>`,
				&ops.ColumnInsert{At: ops.AtCols("S!B:B"), Position: ops.Before}, nil, "past column XFD"},
		} {
			b := xlsxtest.Book{XFs: []int{0, 0}, Sheets: []xlsxtest.Sheet{{Name: "S", Head: tc.head, Rows: tc.rows}}}
			in, before := hlWrite(t, b)
			res, err := Run(in, ops.NewPlan(tc.op), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
			if tc.refuseFor != "" {
				if err == nil || !strings.Contains(err.Error()+" "+errDetail(err), tc.refuseFor) {
					t.Errorf("%s: %v, want a refusal naming %q", tc.name, err, tc.refuseFor)
				}
				continue
			}
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			if !slices.Equal(res.Deleted, tc.deleted) {
				t.Errorf("%s: deleted %q, want %q", tc.name, res.Deleted, tc.deleted)
			}
			if bad := resultMismatches(t, before, outputOr(res, before), res); len(bad) > 0 {
				t.Errorf("%s: %q", tc.name, bad)
			}
		}
		// The input numbers: a row the plan inserted earlier is not an
		// input row, and the edge row is listed by its input number.
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="1048575" ht="20" customHeight="1"/><row r="1048576" ht="30" customHeight="1"/>`}}}
		in, _ := hlWrite(t, b)
		res, err := Run(in, ops.NewPlan(&ops.RowInsert{At: ops.AtRows("S!5:5"), Position: ops.Before}, &ops.RowInsert{At: ops.AtRows("S!5:5"), Position: ops.Before}), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		if want := []string{"S!1048576:1048576", "S!1048575:1048575"}; !slices.Equal(res.Deleted, want) {
			t.Errorf("two inserts: deleted %q, want %q", res.Deleted, want)
		}
	})
}

// outputOr is res's output, or in for a plan that wrote nothing.
func outputOr(res *Result, in []byte) []byte {
	if res.Output == nil {
		return in
	}
	return res.Output
}

// specRenames are the sheet renames among specs ([old, new], in order),
// for resultMismatches.
func specRenames(specs []ops.Spec) [][2]string {
	var out [][2]string
	for _, s := range specs {
		if r, ok := s.(*ops.SheetRename); ok {
			out = append(out, [2]string{r.At.Name, r.Name})
		}
	}
	return out
}
