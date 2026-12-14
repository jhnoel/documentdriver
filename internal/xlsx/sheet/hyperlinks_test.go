package sheet

import (
	"testing"
)

const (
	testRel       = ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"`
	testRelStrict = ` xmlns:s="http://purl.oclc.org/ooxml/officeDocument/relationships"`
)

// TestReadHyperlinks: spans, decoded attributes and r:id found by
// namespace (declared on the root, on the element, Strict), and the
// content end of an open and a self-closing element.
func TestReadHyperlinks(t *testing.T) {
	xml := `<hyperlinks><!-- c --><hyperlink ref="A1" r:id="rId1" display="a &amp; b"/>` +
		`<hyperlink xmlns:q="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ref="B2:c3" q:id="rId2" location="'S 1'!A1" tooltip="t"></hyperlink>` +
		`<hyperlink ref="D4" s:id="rId3" x:id="no"/><hyperlink ref="nope"/></hyperlinks>`
	list, err := ReadHyperlinks(xml, ` xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"`+testRel+testRelStrict+` xmlns:x="u"`)
	if err != nil {
		t.Fatal(err)
	}
	if list.Empty || xml[list.ContentEnd:] != "</hyperlinks>" || len(list.Links) != 4 {
		t.Fatalf("list %+v", list)
	}
	want := []struct{ span, ref, rid, loc, disp, tip string }{
		{`<hyperlink ref="A1" r:id="rId1" display="a &amp; b"/>`, "A1", "rId1", "", "a & b", ""},
		{`<hyperlink xmlns:q="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ref="B2:c3" q:id="rId2" location="'S 1'!A1" tooltip="t"></hyperlink>`, "B2:c3", "rId2", "'S 1'!A1", "", "t"},
		{`<hyperlink ref="D4" s:id="rId3" x:id="no"/>`, "D4", "rId3", "", "", ""},
		{`<hyperlink ref="nope"/>`, "nope", "", "", "", ""},
	}
	for i, w := range want {
		h := list.Links[i]
		if xml[h.Start:h.End] != w.span || h.Ref != w.ref || h.RID != w.rid || h.Location != w.loc || h.Display != w.disp || h.Tooltip != w.tip {
			t.Errorf("link %d: %+v (span %q)", i, h, xml[h.Start:h.End])
		}
	}
	if !list.Links[1].AreaOK || list.Links[1].Area.String() != "B2:C3" || list.Links[3].AreaOK {
		t.Errorf("areas %+v %+v", list.Links[1], list.Links[3])
	}

	empty, err := ReadHyperlinks(`<x:hyperlinks />`, ` xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"`)
	if err != nil || !empty.Empty || empty.ContentEnd != len(`<x:hyperlinks />`) || len(empty.Links) != 0 {
		t.Errorf("empty: %+v %v", empty, err)
	}
	for _, bad := range []string{`<mergeCells/>`, `<hyperlinks><mergeCell ref="A1"/></hyperlinks>`, `<hyperlinks/><hyperlinks/>`, `<hyperlinks>`} {
		if _, err := ReadHyperlinks(bad, testRel); err == nil {
			t.Errorf("%s: read", bad)
		}
	}
}

// TestScanHyperlinks: Scan indexes hyperlinks after a band the reader
// stopped, with r:id resolved by namespace.
func TestScanHyperlinks(t *testing.T) {
	src := `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"` + testRel + `><sheetData>` +
		`<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row></sheetData>` +
		`<hyperlinks><hyperlink ref="A2" r:id="rId9" tooltip="x"/><hyperlink ref="C1:D2" location="S!A1"/></hyperlinks></worksheet>`
	ix, err := Scan(src, ScanOptions{From: 1, To: 2, Row: func(*Row) error { return ErrStopRows }})
	if err != nil {
		t.Fatal(err)
	}
	got := ix.Hyperlinks()
	if len(got) != 2 || got[0].RID != "rId9" || got[0].Tooltip != "x" || got[1].Location != "S!A1" || got[1].Area.String() != "C1:D2" {
		t.Errorf("hyperlinks %+v", got)
	}
}
