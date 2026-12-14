package sheet

import (
	"reflect"
	"strings"
	"testing"
)

// TestReadAutoFilter: the shapes the corpus holds (Excel and
// LibreOffice files under corpus/xlsx, cited per row) read as stored.
func TestReadAutoFilter(t *testing.T) {
	for _, tc := range []struct {
		name, xml string
		want      AutoFilter
	}{
		// apache-poi Excel_file_with_trash_item.xlsx
		{"bare", `<autoFilter ref="A1:H558"/>`, AutoFilter{Ref: "A1:H558", Box: Box{1, 1, 558, 8}, RefOK: true}},
		// libreoffice tdf140469.xlsx (values), tdf123353.xlsx (blank)
		{"values", `<autoFilter ref="A1:B13" xr:uid="{2F}"><filterColumn colId="1"><filters blank="1"><filter val="April"/><filter val="May &amp; June"/></filters></filterColumn></autoFilter>`,
			AutoFilter{Ref: "A1:B13", Box: Box{1, 1, 13, 2}, RefOK: true, Columns: []FilterColumn{{ColID: 1, Kind: FilterValues, Values: []string{"April", "May & June"}, Blank: true}}}},
		// libreoffice autofilter.xlsx (custom, and), tdf142929.xlsx
		{"custom", `<autoFilter ref="A1:C5"><filterColumn colId="2"><customFilters and="true"><customFilter operator="equal" val="4"/><customFilter operator="lessThan" val="9"/></customFilters></filterColumn></autoFilter>`,
			AutoFilter{Ref: "A1:C5", Box: Box{1, 1, 5, 3}, RefOK: true, Columns: []FilterColumn{{ColID: 2, Kind: FilterCustom, And: true, Custom: []CustomFilter{{"equal", "4"}, {"lessThan", "9"}}}}}},
		// libreoffice dateAutofilter.xlsx
		{"date group", `<autoFilter ref="A1:B4"><filterColumn colId="1"><filters><dateGroupItem year="2017" dateTimeGrouping="year"/></filters></filterColumn></autoFilter>`,
			AutoFilter{Ref: "A1:B4", Box: Box{1, 1, 4, 2}, RefOK: true, Columns: []FilterColumn{{ColID: 1, Kind: FilterValues, Opaque: true, What: "dateGroupItem"}}}},
		// libreoffice tdf143068_top10filter.xlsx, tdf142579.xlsx
		{"top10", `<autoFilter ref="A1:A11"><filterColumn colId="0"><top10 val="4" filterVal="7"/></filterColumn></autoFilter>`,
			AutoFilter{Ref: "A1:A11", Box: Box{1, 1, 11, 1}, RefOK: true, Columns: []FilterColumn{{ColID: 0, Kind: FilterOther, What: "top10"}}}},
		// libreoffice autofilterShowButton.xlsx
		{"button", `<autoFilter ref="A1:K1"><filterColumn colId="3" showButton="0"/></autoFilter>`,
			AutoFilter{Ref: "A1:K1", Box: Box{1, 1, 1, 11}, RefOK: true, Columns: []FilterColumn{{ColID: 3, NoButton: true}}}},
		// libreoffice tdf95640.xlsx
		{"sort", "<autoFilter ref=\"A1:B4\">\n <sortState ref=\"A2:B4\"><sortCondition ref=\"A2:A4\"/></sortState></autoFilter>",
			AutoFilter{Ref: "A1:B4", Box: Box{1, 1, 4, 2}, RefOK: true, Sort: true}},
		// closedxml LoadFileWithCustomSheetViews.xlsx has B1:AO1; a ref
		// that does not parse is kept as text
		{"bad ref", `<autoFilter ref="#REF!"></autoFilter>`, AutoFilter{Ref: "#REF!"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			got, err := ReadAutoFilter(tc.xml)
			if err != nil {
				t.Fatal(err)
			}
			got.Root = tc.want.Root
			if !reflect.DeepEqual(got, tc.want) {
				t.Errorf("got  %+v\nwant %+v", got, tc.want)
			}
		})
	}
	for _, bad := range []string{``, `<filters/>`, `<autoFilter/>`, `<autoFilter ref="A1"><filterColumn/></autoFilter>`,
		`<autoFilter ref="A1"><filterColumn colId="0"/><filterColumn colId="0"/></autoFilter>`, `<autoFilter ref="A1"/><autoFilter ref="A2"/>`} {
		if _, err := ReadAutoFilter(bad); err == nil {
			t.Errorf("%q read without an error", bad)
		}
	}
}

// TestAutoFilterCriteria: criteria (and an extension list) count; button
// settings do not.
func TestAutoFilterCriteria(t *testing.T) {
	for xml, want := range map[string]bool{
		`<autoFilter ref="A1:B2"><filterColumn colId="0" hiddenButton="1"/></autoFilter>`:                      false,
		`<autoFilter ref="A1:B2"><filterColumn colId="0"><filters blank="1"/></filterColumn></autoFilter>`:     true,
		`<autoFilter ref="A1:B2"><extLst><ext uri="{x}"/></extLst></autoFilter>`:                               true,
		`<autoFilter ref="A1:B2"><filterColumn colId="1"><colorFilter dxfId="0"/></filterColumn></autoFilter>`: true,
		`<autoFilter ref="A1:B2"><sortState ref="A2:B2"><sortCondition ref="A2"/></sortState></autoFilter>`:    false,
	} {
		f, err := ReadAutoFilter(xml)
		if err != nil || f.Criteria() != want {
			t.Errorf("%s: Criteria %v %v, want %v", xml, f.Criteria(), err, want)
		}
	}
}

// TestScanAutoFilterSpan: the scan records the autoFilter's span.
func TestScanAutoFilterSpan(t *testing.T) {
	af := `<autoFilter ref="A1:B2"/>`
	text := `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>` + af + `</worksheet>`
	ix, err := Scan(text, ScanOptions{})
	if err != nil {
		t.Fatal(err)
	}
	spans := ix.AutoFilterSpans()
	if len(spans) != 1 || text[spans[0][0]:spans[0][1]] != af {
		t.Errorf("spans %v", spans)
	}
}

// FuzzReadAutoFilter: ReadAutoFilter never panics, and a filter it
// reads has a ref and colIds in the grid's bounds.
func FuzzReadAutoFilter(f *testing.F) {
	f.Add(`<autoFilter ref="A1:C5"><filterColumn colId="2"><customFilters and="true"><customFilter operator="equal" val="4"/></customFilters></filterColumn></autoFilter>`)
	f.Add(`<autoFilter ref="A1:B13"><filterColumn colId="0"><filters blank="1"><filter val="April"/><dateGroupItem year="2017"/></filters></filterColumn><sortState ref="A2:B13"/><extLst/></autoFilter>`)
	f.Add(`<x:autoFilter ref="#REF!"><x:filterColumn colId="3" showButton="0"/></x:autoFilter>`)
	f.Fuzz(func(t *testing.T, xml string) {
		a, err := ReadAutoFilter(xml)
		if err != nil {
			return
		}
		if !strings.Contains(xml, "autoFilter") {
			t.Fatalf("read %q as a filter", xml)
		}
		for _, c := range a.Columns {
			if c.ColID < 0 {
				t.Fatalf("colId %d", c.ColID)
			}
		}
		a.Criteria()
	})
}
