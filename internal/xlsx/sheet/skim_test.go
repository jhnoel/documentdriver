package sheet

import (
	"fmt"
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// skimFields is what SkimAfterBand's doc comment says is complete: the
// same as a full scan's.
func skimFields(ix *Index) string {
	r1, c1, r2, c2, ok := ix.UsedRange()
	v, x := ix.ValidationSpans()
	return fmt.Sprintf("dim %q %v\nused %d %d %d %d %v\nmerges %v\nlinks %+v\nhidden %v\nstyled %v\nvalidations %v\next %v\ncf %v\naf %v",
		ix.Dimension, ix.HasDimension, r1, c1, r2, c2, ok, ix.Merges(), ix.Hyperlinks(),
		ix.HiddenCols(1, formula.MaxCols), ix.StyledCols(1, formula.MaxCols), v, x, ix.ConditionalFormatSpans(), ix.AutoFilterSpans())
}

// skimAgrees scans src over rows from..to twice, in full and with
// SkimAfterBand, and fails t when the full scan passes and the skim
// does not, hands over other rows, or differs in a complete field. It
// reports whether the full scan passed.
func skimAgrees(t *testing.T, src string, from, to int) bool {
	t.Helper()
	scan := func(skim bool) (*Index, []Row, error) {
		var rows []Row
		ix, err := Scan(src, ScanOptions{From: from, To: to, SkimAfterBand: skim, Row: func(r *Row) error {
			c := *r
			c.Cells = append([]RawCell(nil), r.Cells...)
			c.Index = nil
			rows = append(rows, c)
			return nil
		}})
		return ix, rows, err
	}
	full, fullRows, err := scan(false)
	if err != nil {
		return false
	}
	skim, skimRows, err := scan(true)
	if err != nil {
		t.Fatalf("rows %d-%d: skim failed where the full scan passed: %v", from, to, err)
	}
	if !reflect.DeepEqual(skimRows, fullRows) {
		t.Fatalf("rows %d-%d: skim handed over\n%+v\nfull\n%+v", from, to, skimRows, fullRows)
	}
	if got, want := skimFields(skim), skimFields(full); got != want {
		t.Fatalf("rows %d-%d: skim\n%s\nfull\n%s", from, to, got, want)
	}
	return true
}

// TestSkimAfterBand: on worksheets whose rows after the band hold
// used cells, skipped rows and cells, prefixed and foreign elements, a
// namespace declaration, and units before and after sheetData, a
// SkimAfterBand scan of each band equals a full scan in the fields its
// doc comment says are complete.
func TestSkimAfterBand(t *testing.T) {
	tail := `<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="C9:D9"/></mergeCells>` +
		`<conditionalFormatting sqref="A1:A9"><cfRule type="expression" priority="1"><formula>A1</formula></cfRule></conditionalFormatting>` +
		`<dataValidations count="1"><dataValidation sqref="B5"/></dataValidations>` +
		`<hyperlinks><hyperlink ref="E7" r:id="rId1"/></hyperlinks><extLst><ext uri="{x}"/></extLst>`
	cases := []struct{ name, src string }{
		{"used past band", ws(`<dimension ref="A1:F9"/>`, `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"/><row r="5"><c r="B5"/><c r="F5" t="inlineStr"><is><t>x</t></is></c></row><row r="9"><c r="C9"><f>1</f></c></row>`, tail)},
		{"empty cells only past band", ws("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="4"><c r="Z4"/><c r="AA4" s="1"/></row>`, tail)},
		{"skipped rows and cells past band", ws("", `<row r="3"><c r="A3"><v>1</v></c></row><row r="2"><c r="H2"><v>1</v></c></row><row r="x"><c><v>1</v></c></row><row r="4"><c r="B5"><v>1</v></c><c r="C4"><v>1</v></c><c r="B4"><v>1</v></c><c><v>2</v></c></row><row><c><v>1</v></c></row><row r="6"><c r="Z7"><v>1</v></c></row><row r="1048577"><c r="A1"><v>1</v></c></row>`, tail)},
		{"foreign and nested elements past band", ws("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><r:v>1</r:v></c><c r="B2"><x14ac:foo><v>1</v></x14ac:foo></c><x14ac:c r="C2"><v>1</v></x14ac:c><c r="AZ2"><r:v>1</r:v></c><c r="BA2"><x14ac:foo><v>1</v></x14ac:foo></c></row><r:row r="3"><c r="D3"><v>1</v></c></r:row><extra><row r="4"><c r="E4"><v>1</v></c></row></extra><!-- <row r="9"><c r="J9"><v>1</v></c></row> --><?pi x?><row r="5"><c r="G5"><v><![CDATA[1]]></v></c></row>`, tail)},
		{"entity in r past band", ws("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="&#55;"><c r="&#72;7"><v>1</v></c></row>`, tail)},
		{"prefixed main namespace", `<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetData><x:row r="1"><x:c r="A1"><x:v>1</x:v></x:c></x:row><x:row r="6"><x:c r="Q6"><x:v>1</x:v></x:c></x:row></x:sheetData><x:mergeCells><x:mergeCell ref="Q6:R6"/></x:mergeCells></x:worksheet>`},
		{"namespace declared past band", ws("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="B2"><v>1</v></c></row><row r="3" xmlns="urn:other"><c r="AD3"><v>1</v></c></row><row r="4"><c xmlns:m="urn:m" r="L4"><v>1</v></c></row>`, tail)},
		{"cols and a second sheetData after", ws("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="3"><c r="C3"><v>1</v></c></row>`, `<cols><col min="2" max="4" hidden="1" style="3"/></cols><sheetData><row r="8"><c r="M8"><v>1</v></c></row></sheetData>`+tail)},
		{"no rows after band", ws("", `<row r="1"><c r="A1"><v>1</v></c></row>`, tail)},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			passed := false
			for _, band := range [][2]int{{1, 1}, {1, 2}, {2, 3}, {1, 4}, {5, 5}} {
				passed = skimAgrees(t, c.src, band[0], band[1]) || passed
			}
			if !passed {
				t.Fatal("the full scan failed on the fixture")
			}
		})
	}
}

// TestSkimAfterBandStopsTokenizing: a malformed tag in the rows after
// the band fails a full scan, but a skim never tokenizes it, so it
// passes with the units after sheetData (the doc comment's "not proved
// well formed"); a malformed tail still fails it.
func TestSkimAfterBandStopsTokenizing(t *testing.T) {
	rows := `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="B2"><v>1</v></c></row2>`
	src := ws("", rows, `<mergeCells><mergeCell ref="A1:B2"/></mergeCells>`)
	if _, err := Scan(src, ScanOptions{}); err == nil {
		t.Fatal("full scan passed a mismatched end tag")
	}
	ix, err := Scan(src, ScanOptions{From: 1, To: 1, SkimAfterBand: true, Row: func(*Row) error { return nil }})
	if err != nil {
		t.Fatalf("skim: %v", err)
	}
	if len(ix.Merges()) != 1 {
		t.Fatalf("merges %v", ix.Merges())
	}
	bad := ws("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"/>`, `<mergeCells><mergeCell ref="A1:B2"></mergeCells>`)
	if _, err := Scan(bad, ScanOptions{From: 1, To: 1, SkimAfterBand: true, Row: func(*Row) error { return nil }}); err == nil {
		t.Fatal("skim passed a malformed tail")
	}
}
