package integrity

import (
	"errors"
	"strconv"
	"strings"
	"testing"
)

// stylesWithCounts is the base styles part with each list's count
// attribute as counts says (a list not in counts keeps its true count;
// "-" drops the attribute), and one entry more in every list, so each
// count can be too low, too high or missing.
func stylesWithCounts(counts map[string]string) string {
	list := func(name, body string, n int) string {
		c, ok := counts[name]
		switch {
		case !ok:
			c = ` count="` + strconv.Itoa(n) + `"`
		case c == "-":
			c = ""
		default:
			c = ` count="` + c + `"`
		}
		return `<` + name + c + `>` + body + `</` + name + `>`
	}
	return hdrMain + `<styleSheet ` + xmlnsS + `>` +
		list("numFmts", `<numFmt numFmtId="164" formatCode="0.0"/><numFmt numFmtId="165" formatCode="0.00"/>`, 2) +
		list("fonts", `<font/><font><b/></font>`, 2) +
		list("fills", `<fill/><fill/>`, 2) +
		list("borders", `<border/><border/>`, 2) +
		list("cellStyleXfs", `<xf/><xf/>`, 2) +
		list("cellXfs", `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0"/>`, 2) +
		list("cellStyles", `<cellStyle name="Normal" xfId="0" builtinId="0"/><cellStyle name="Other" xfId="1"/>`, 2) +
		list("dxfs", `<dxf/><dxf/>`, 2) +
		`</styleSheet>`
}

// styleLists are the count-bearing lists of a styles part.
var styleLists = []string{"numFmts", "fonts", "fills", "borders", "cellStyleXfs", "cellXfs", "cellStyles", "dxfs"}

// TestGateCountPreExisting: a count attribute the input already had
// wrong (too low, too high) is not introduced by an output that keeps it,
// nor by one that corrects it or rewrites another list; a count the
// output gets wrong where the input had it right (or missing) is. For
// every count-bearing list of the styles part, the shared strings'
// uniqueCount and a table's tableColumns count, through GateScoped
// with the scope a cell write gives (no part: the styles, workbook and
// shared strings are always checked) and with the table in scope.
func TestGateCountPreExisting(t *testing.T) {
	sheetScope := Scope{Parts: []string{"/xl/worksheets/sheet1.xml"}}
	gate := func(in, out parts, s Scope) error {
		_, err := GateScoped(in.zip(t), out.zip(t), s)
		return err
	}
	introduced := func(err error, kind Kind) bool {
		var g *GateFailure
		if !errors.As(err, &g) {
			return false
		}
		for _, f := range g.Introduced {
			if f.Kind == kind {
				return true
			}
		}
		return false
	}
	for _, name := range styleLists {
		for _, wrong := range []string{"1", "3"} {
			bad := baseParts().set("xl/styles.xml", stylesWithCounts(map[string]string{name: wrong}))
			if err := Check(bad.zip(t)); !err.HasKind(StylesCount) {
				t.Fatalf("%s count %s: the fixture has no styles.count finding: %s", name, wrong, err.dump())
			}
			// Kept as it was (a write elsewhere), corrected (a write
			// that appends to the list sets the true count) or
			// dropped: none is introduced.
			for label, out := range map[string]parts{
				"kept":      bad,
				"corrected": baseParts().set("xl/styles.xml", stylesWithCounts(nil)),
				"dropped":   baseParts().set("xl/styles.xml", stylesWithCounts(map[string]string{name: "-"})),
			} {
				if err := gate(bad, out, sheetScope); err != nil {
					t.Errorf("%s count %s, output %s: %v", name, wrong, label, err)
				}
			}
			// Introduced: right (or missing) in the input, wrong in
			// the output.
			for label, in := range map[string]parts{
				"right":   baseParts().set("xl/styles.xml", stylesWithCounts(nil)),
				"missing": baseParts().set("xl/styles.xml", stylesWithCounts(map[string]string{name: "-"})),
			} {
				if err := gate(in, bad, sheetScope); !introduced(err, StylesCount) {
					t.Errorf("%s count %s, input %s: %v, want styles.count introduced", name, wrong, label, err)
				}
			}
		}
	}

	sst := func(unique string) parts {
		p := baseParts()
		p["xl/sharedStrings.xml"] = strings.Replace(p["xl/sharedStrings.xml"], `uniqueCount="2"`, `uniqueCount="`+unique+`"`, 1)
		return p
	}
	for _, wrong := range []string{"1", "3"} {
		if err := gate(sst(wrong), sst(wrong), sheetScope); err != nil {
			t.Errorf("uniqueCount %s kept: %v", wrong, err)
		}
		if err := gate(sst("2"), sst(wrong), sheetScope); !introduced(err, SSTUniqueCount) {
			t.Errorf("uniqueCount 2 -> %s: %v, want sst.unique-count introduced", wrong, err)
		}
	}

	table := func(count string) parts {
		p := baseParts().withTable("")
		p["xl/tables/table1.xml"] = strings.Replace(p["xl/tables/table1.xml"], `<tableColumns count="2">`, `<tableColumns count="`+count+`">`, 1)
		return p
	}
	tableScope := Scope{Parts: []string{"/xl/worksheets/sheet1.xml", "/xl/tables/table1.xml"}}
	for _, wrong := range []string{"1", "3"} {
		if err := gate(table(wrong), table(wrong), tableScope); err != nil {
			t.Errorf("tableColumns count %s kept: %v", wrong, err)
		}
		if err := gate(table("2"), table(wrong), tableScope); !introduced(err, TableColumnCount) {
			t.Errorf("tableColumns count 2 -> %s: %v, want table.column-count introduced", wrong, err)
		}
	}
}

// altXfs is a cellXfs list whose entry 1 is an mc:AlternateContent
// (sml.Entries: its Fallback's xf), with count attribute count; choice
// is the Choice branch's members.
func altXfs(count, choice string) string {
	return hdrMain + `<styleSheet ` + xmlnsS + ` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">` +
		`<fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders>` +
		`<cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="` + count + `"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>` +
		`<mc:AlternateContent><mc:Choice Requires="hs">` + choice + `</mc:Choice>` +
		`<mc:Fallback><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0"/></mc:Fallback></mc:AlternateContent>` +
		`<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs></styleSheet>`
}

// TestStylesAlternateContentCount: an mc:AlternateContent in a style list
// is the entries of its Fallback for the count and for the cells' style
// indexes, so a count that counts it once is right, one that leaves it
// out (what an append that counted plain xfs only wrote) is a finding,
// and a cell's s of the last entry is in range. When the branches hold
// different numbers of entries the list's count and the indexes into it
// are not judged. Its Fallback xf's ids are checked like any xf's.
func TestStylesAlternateContentCount(t *testing.T) {
	const choice = `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>`
	withCell := func(styles string) []byte {
		return baseParts().set("xl/styles.xml", styles).
			set("xl/worksheets/sheet1.xml", sheet(`<row r="1"><c r="A1" s="2"><v>1</v></c></row>`, "")).zip(t)
	}
	if f := Check(withCell(altXfs("3", choice))); !f.Empty() {
		t.Errorf("count 3 with an AlternateContent entry: %s", f.dump())
	}
	f := Check(withCell(altXfs("2", choice)))
	if !f.Has(Finding{Kind: StylesCount, Part: "/xl/styles.xml", Key: "cellXfs"}) {
		t.Errorf("count 2 with three entries: %s, want styles.count", f.dump())
	}
	if f.HasKind(WorksheetStyle) {
		t.Errorf("s=2 is entry 2 of three: %s", f.dump())
	}
	if f := Check(withCell(altXfs("2", choice+choice))); !f.Empty() {
		t.Errorf("branches of 2 and 1 entries are not judged: %s", f.dump())
	}
	bad := strings.Replace(altXfs("3", choice), `<mc:Fallback><xf numFmtId="14" fontId="0"`, `<mc:Fallback><xf numFmtId="14" fontId="7"`, 1)
	if f := Check(withCell(bad)); !f.Has(Finding{Kind: StylesRange, Part: "/xl/styles.xml", Key: "fontId"}) {
		t.Errorf("a Fallback xf naming font 7 of 1: %s, want styles.id-range", f.dump())
	}
}
