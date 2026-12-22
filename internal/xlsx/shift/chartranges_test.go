package shift

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestChartRange checks which formulas of a chart part an edit moves.
func TestChartRange(t *testing.T) {
	insert := formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 15, Count: 1}
	for _, tc := range []struct{ name, xml, want string }{
		{"below", `<c:v xmlns:c="c"><c:f>Data!$A$20:$A$30</c:f></c:v>`, "Data!$A$20:$A$30"},
		{"above", `<c:v xmlns:c="c"><c:f>Data!$A$2:$A$14</c:f></c:v>`, ""},
		{"second", `<c:v xmlns:c="c"><c:f>Data!$A$1</c:f><c:f>'Data'!$B$20</c:f></c:v>`, "'Data'!$B$20"},
		{"other sheet", `<c:v xmlns:c="c"><c:f>Other!$A$20</c:f></c:v>`, ""},
		{"no sheet", `<c:v xmlns:c="c"><c:f>$A$20</c:f></c:v>`, ""},
		{"whole columns", `<c:v xmlns:c="c"><c:f>Data!$A:$A</c:f></c:v>`, ""},
		{"name formula", `<cx:v xmlns:cx="cx"><cx:nf>Data!$B$20</cx:nf></cx:v>`, "Data!$B$20"},
		{"extension", `<c:v xmlns:c="c"><e:sqref xmlns:e="e">Data!$A$15</e:sqref></c:v>`, "Data!$A$15"},
	} {
		got, err := ChartRange(tc.xml, []string{"Data", "Other"}, insert)
		if err != nil || got != tc.want {
			t.Errorf("%s: %q, %v; want %q", tc.name, got, err, tc.want)
		}
	}
	if _, err := ChartRange(`<a><f>`, nil, insert); err == nil {
		t.Error("an unclosed part was read")
	}
}

// TestApplyChart checks that a row edit refuses to move a range of a
// chart drawn on another sheet, writes nothing then, and goes ahead when
// the range stays.
func TestApplyChart(t *testing.T) {
	b := xlsxtest.Book{
		Sheets: []xlsxtest.Sheet{{Name: "Data", Rows: `<row r="20"><c r="A20"><v>1</v></c></row>`}, {Name: "Dash"}},
		Parts:  []xlsxtest.Part{{Name: "xl/charts/chart1.xml", ContentType: ctypes.CTDrawingmlChart, Body: `<c:v xmlns:c="c"><c:f>Data!$A$20:$A$30</c:f></c:v>`}},
	}
	data, err := b.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		at        int
		construct string
	}{{15, "the chart range Data!$A$20:$A$30 (/xl/charts/chart1.xml)"}, {31, ""}} {
		pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		ws, err := edit.New(pkg)
		if err != nil {
			t.Fatal(err)
		}
		_, err = Apply(ws, formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: tc.at, Count: 1})
		var refused *Refused
		if tc.construct == "" {
			if err != nil {
				t.Errorf("at %d: %v", tc.at, err)
			}
		} else if !errors.As(err, &refused) || refused.Construct != tc.construct || len(ws.Touched()) != 0 {
			t.Errorf("at %d: %v, touched %v", tc.at, err, ws.Touched())
		}
	}
}

// TestApplyUnreadableChart checks that a chart part that does not parse,
// named or not, does not stop a row edit.
func TestApplyUnreadableChart(t *testing.T) {
	for _, body := range []string{`<c:v xmlns:c="c"><c:f>Data!$A$20</c:f>`, `<c:v xmlns:c="c">&amp;</c:w>`} {
		data, err := xlsxtest.Book{
			Sheets: []xlsxtest.Sheet{{Name: "Data", Rows: `<row r="20"><c r="A20"><v>1</v></c></row>`}},
			Parts:  []xlsxtest.Part{{Name: "xl/charts/chart1.xml", ContentType: ctypes.CTDrawingmlChart, Body: body}},
		}.Bytes()
		if err != nil {
			t.Fatal(err)
		}
		pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		ws, err := edit.New(pkg)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Apply(ws, formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 15, Count: 1}); err != nil {
			t.Errorf("%s: %v", body, err)
		}
	}
}

// TestApplyWithoutContentTypes checks that a workbook that types no part
// is edited as one without charts.
func TestApplyWithoutContentTypes(t *testing.T) {
	const rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
	rels := func(kind, target string) string {
		return `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="` + rel + "/" + kind + `" Target="` + target + `"/></Relationships>`
	}
	const main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
	data, err := opc.BuildZip(
		opc.ZipMember{Name: "_rels/.rels", Body: rels("officeDocument", "xl/workbook.xml")},
		opc.ZipMember{Name: "xl/_rels/workbook.xml.rels", Body: rels("worksheet", "worksheets/sheet1.xml")},
		opc.ZipMember{Name: "xl/workbook.xml", Body: `<workbook xmlns="` + main + `" xmlns:r="` + rel + `"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>`},
		opc.ZipMember{Name: "xl/worksheets/sheet1.xml", Body: `<worksheet xmlns="` + main + `"><sheetData><row r="20"><c r="A20"><v>1</v></c></row></sheetData></worksheet>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	ws, err := edit.New(pkg)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Apply(ws, formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 15, Count: 1}); err != nil {
		t.Error(err)
	}
}
