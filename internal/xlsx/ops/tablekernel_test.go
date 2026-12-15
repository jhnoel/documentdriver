package ops_test

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestColumnName: header text becomes the name Excel stores: a line
// break as _x000a_ (corpus "Handle_x000a_Bars"), a literal escape's
// "_" as _x005F_, other text as it is.
func TestColumnName(t *testing.T) {
	for in, want := range map[string]string{
		"Region":        "Region",
		"Handle\nBars":  "Handle_x000a_Bars",
		"a\tb\r\nc":     "a_x0009_b_x000D__x000a_c",
		"_x0041_":       "_x005F_x0041_",
		"Price [$]":     "Price [$]",
		"Q1 & \"Q2\" <": "Q1 & \"Q2\" <",
	} {
		if got := ops.ColumnName(in); got != want {
			t.Errorf("ColumnName(%q) = %q, want %q", in, got, want)
		}
	}
}

// TestTablePartsAdd: a new element, one appended to (prefixed sheet,
// count updated), an empty element opened, and a root without a
// relationships prefix (one declared on the tablePart).
func TestTablePartsAdd(t *testing.T) {
	const root = `<worksheet xmlns="m" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">`
	cases := []struct{ xml, p, root, want string }{
		{"", "", root, `<tableParts count="1"><tablePart r:id="rId3"/></tableParts>`},
		{`<x:tableParts count="1"><x:tablePart r:id="rId1"/></x:tableParts>`, "x:", root, `<x:tableParts count="2"><x:tablePart r:id="rId1"/><x:tablePart r:id="rId3"/></x:tableParts>`},
		{`<tableParts count="0"/>`, "", root, `<tableParts count="1"><tablePart r:id="rId3"/></tableParts>`},
		{`<tableParts><tablePart r:id="rId1"/></tableParts>`, "", `<worksheet xmlns="m">`, `<tableParts count="2"><tablePart r:id="rId1"/><tablePart xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId3"/></tableParts>`},
	}
	for _, c := range cases {
		got, err := ops.TablePartsAdd(c.xml, c.p, c.root, "rId3")
		if err != nil || got != c.want {
			t.Errorf("TablePartsAdd(%q)\n got %q, %v\nwant %q", c.xml, got, err, c.want)
		}
	}
	if _, err := ops.TablePartsAdd(`<tableParts><other/></tableParts>`, "", root, "rId3"); err == nil {
		t.Error("a tableParts with another child was read")
	}
}

// TestTablePartsRemove: the tablePart goes with its count updated; the
// last one takes the element; an id not there changes nothing.
func TestTablePartsRemove(t *testing.T) {
	two := `<tableParts count="2"><tablePart r:id="rId1"/> <tablePart r:id="rId2"/></tableParts>`
	got, found, err := ops.TablePartsRemove(two, "rId1")
	if err != nil || !found || got != `<tableParts count="1"> <tablePart r:id="rId2"/></tableParts>` {
		t.Errorf("remove rId1: %q %v %v", got, found, err)
	}
	got, found, err = ops.TablePartsRemove(`<tableParts count="1"><tablePart r:id="rId2"/></tableParts>`, "rId2")
	if err != nil || !found || got != "" {
		t.Errorf("remove the last: %q %v %v", got, found, err)
	}
	got, found, err = ops.TablePartsRemove(two, "rId9")
	if err != nil || found || got != two {
		t.Errorf("remove a missing id: %q %v %v", got, found, err)
	}
}

// TestReadsTable: structured references and the bare name read the
// table, ignoring case; another workbook's, a longer name, a string and
// a nameless reference outside the table do not.
func TestReadsTable(t *testing.T) {
	cases := []struct {
		f      string
		inside bool
		want   bool
	}{
		{"SUM(Sales[Amount])", false, true},
		{"SUM(sales[#All])", false, true},
		{"Sales[[#This Row],[Qty]]*2", false, true},
		{"ROWS(Sales)", false, true},
		{"SUM(Sales2[Amount])", false, false},
		{"SUM([1]!Sales[Amount])", false, false},
		{`"Sales[Amount]"`, false, false},
		{"[@Qty]*2", false, false},
		{"[@Qty]*2", true, true},
		{"A1+Sales_Tax", false, false},
	}
	for _, c := range cases {
		if got := ops.ReadsTable(c.f, "Sales", c.inside); got != c.want {
			t.Errorf("ReadsTable(%q, inside %v) = %v, want %v", c.f, c.inside, got, c.want)
		}
	}
}
