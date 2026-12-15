package integrity

import (
	"errors"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// A conditional format rule's dxfId names an entry of the styles part's
// dxfs list (sml.Entries): one at or past its end, or one that is not
// an index, is a WorksheetDxf finding keyed by the value, so the gate
// refuses a rule the plan wrote that names a missing entry and never a
// dangling dxfId the input already had (contract section 10).

// dxfBook is a workbook whose dxfs list holds dxfs and whose one sheet
// has the conditional formats tail.
func dxfBook(t *testing.T, dxfs []string, tail string) []byte {
	t.Helper()
	b := xlsxtest.Book{Dxfs: dxfs, Sheets: []xlsxtest.Sheet{{Name: "A",
		Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, Tail: tail}}}
	data, err := b.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// cf is a conditionalFormatting element on A1 with one rule naming
// dxfId (none when dxfID is "").
func cf(dxfIDs ...string) string {
	out := ""
	for i, id := range dxfIDs {
		attr := ""
		if id != "" {
			attr = ` dxfId="` + id + `"`
		}
		out += `<conditionalFormatting sqref="A1"><cfRule type="cellIs"` + attr + ` priority="` + string(rune('1'+i)) + `" operator="greaterThan"><formula>0</formula></cfRule></conditionalFormatting>`
	}
	return out
}

const oneDxf = `<dxf><font><b/></font></dxf>`

const sheet1 = "/xl/worksheets/sheet1.xml"

func TestDxfRange(t *testing.T) {
	cases := []struct {
		name string
		dxfs []string
		tail string
		want []string // the keys of the WorksheetDxf findings
	}{
		{"in range", []string{oneDxf}, cf("0"), nil},
		{"no dxfId", []string{oneDxf}, cf(""), nil},
		{"one past the end", []string{oneDxf}, cf("1"), []string{"1"}},
		{"empty dxfs", nil, cf("0"), []string{"0"}},
		{"not an index", []string{oneDxf}, cf("x"), []string{"x"}},
		{"two dangling", []string{oneDxf}, cf("0", "4", "4"), []string{"4"}},
		// Which entry an id past an AlternateContent whose branches
		// differ names is not derived: no finding.
		// Every ST_DxfId attribute of a worksheet, not only a rule's
		// (rulings C16, C18): a color filter and a sort condition,
		// top-level, in a filter, and in a custom view's filter.
		{"color filter past the end", []string{oneDxf}, `<autoFilter ref="A1"><filterColumn colId="0"><colorFilter dxfId="3"/></filterColumn></autoFilter>`, []string{"3"}},
		{"color filter in range", []string{oneDxf}, `<autoFilter ref="A1"><filterColumn colId="0"><colorFilter dxfId="0"/></filterColumn></autoFilter>`, nil},
		{"color filter without dxfId", []string{oneDxf}, `<autoFilter ref="A1"><filterColumn colId="0"><colorFilter/></filterColumn></autoFilter>`, nil},
		{"sort condition past the end", []string{oneDxf}, `<sortState ref="A1"><sortCondition ref="A1" sortBy="cellColor" dxfId="2"/></sortState>`, []string{"2"}},
		{"filter's sort condition not an index", []string{oneDxf}, `<autoFilter ref="A1"><sortState ref="A1"><sortCondition ref="A1" sortBy="fontColor" dxfId="y"/></sortState></autoFilter>`, []string{"y"}},
		{"custom view's color filter", []string{oneDxf}, `<customSheetViews><customSheetView guid="{00000000-0000-0000-0000-000000000001}"><autoFilter ref="A1"><filterColumn colId="0"><colorFilter dxfId="7"/></filterColumn></autoFilter></customSheetView></customSheetViews>`, []string{"7"}},
		{"ambiguous dxfs", []string{`<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="x14">` + oneDxf + oneDxf + `</mc:Choice><mc:Fallback>` + oneDxf + `</mc:Fallback></mc:AlternateContent>`}, cf("5"), nil},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			f := Check(dxfBook(t, tc.dxfs, tc.tail))
			var got []string
			for _, k := range f.Kinds() {
				if k.Kind == WorksheetDxf {
					if k.Part != sheet1 {
						t.Errorf("finding in %q", k.Part)
					}
					got = append(got, k.Key)
				}
			}
			if len(got) != len(tc.want) {
				t.Fatalf("WorksheetDxf keys %v, want %v (all: %v)", got, tc.want, f.Kinds())
			}
			for i := range got {
				if got[i] != tc.want[i] {
					t.Errorf("WorksheetDxf keys %v, want %v", got, tc.want)
				}
			}
		})
	}
	// The second "4" is a second occurrence.
	f := Check(dxfBook(t, []string{oneDxf}, cf("0", "4", "4")))
	if n := f.Count(Finding{Kind: WorksheetDxf, Part: sheet1, Key: "4"}); n != 2 {
		t.Errorf("two rules naming dxfId 4: count %d", n)
	}
}

// TestDxfRangeNoStyles: with no styles part there is no dxfs entry, so
// every dxfId dangles.
func TestDxfRangeNoStyles(t *testing.T) {
	b := xlsxtest.Book{NoStyles: true, Sheets: []xlsxtest.Sheet{{Name: "A",
		Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, Tail: cf("0")}}}
	data, err := b.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	if !Check(data).Has(Finding{Kind: WorksheetDxf, Part: sheet1, Key: "0"}) {
		t.Errorf("no finding for dxfId 0 with no styles part: %v", Check(data).Kinds())
	}
}

// TestGateDxf: the scoped gate refuses an output whose rules name a
// missing dxfs entry the input's rules did not, and passes an input's
// own dangling dxfId through any edit.
func TestGateDxf(t *testing.T) {
	scope := Scope{Parts: []string{sheet1}}
	in := dxfBook(t, []string{oneDxf}, cf("3"))
	cases := []struct {
		name   string
		out    []byte
		refuse bool
	}{
		{"input's dangling rule kept, a good rule added", dxfBook(t, []string{oneDxf}, cf("3", "0")), false},
		{"input's dangling rule removed", dxfBook(t, []string{oneDxf}, cf("0")), false},
		{"an entry appended", dxfBook(t, []string{oneDxf, oneDxf}, cf("3", "1")), false},
		{"a rule naming a missing entry", dxfBook(t, []string{oneDxf}, cf("3", "1")), true},
		{"a second rule naming the input's missing entry", dxfBook(t, []string{oneDxf}, cf("3", "3")), true},
		{"a rule changed to a missing entry", dxfBook(t, []string{oneDxf}, cf("3", "7")), true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			_, err := GateScoped(in, tc.out, scope)
			var g *GateFailure
			switch {
			case tc.refuse && (!errors.As(err, &g) || len(g.Introduced) != 1 || g.Introduced[0].Kind != WorksheetDxf):
				t.Errorf("not refused for the dxfId: %v", err)
			case !tc.refuse && err != nil:
				t.Errorf("refused: %v", err)
			}
		})
	}
	// Out of scope, the sheet is not read: its dangling dxfId is no
	// finding of the scoped check.
	if CheckScoped(dxfBook(t, []string{oneDxf}, cf("9")), Scope{}).HasKind(WorksheetDxf) {
		t.Error("an out-of-scope sheet's dxfId was checked")
	}
}

// TestDxfRangeX14: a rule in the extension list (x14, its format
// inline as x14:dxf) is not read: no finding whatever it holds.
func TestDxfRangeX14(t *testing.T) {
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A",
		Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`,
		End: `<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
			`<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">` +
			`<x14:cfRule type="cellIs" dxfId="9" priority="1" operator="greaterThan" id="{00000000-0000-0000-0000-000000000001}"><xm:f>0</xm:f></x14:cfRule>` +
			`<xm:sqref>A1</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>`}}}
	data, err := b.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	if f := Check(data); f.HasKind(WorksheetDxf) {
		t.Errorf("an x14 rule was checked: %v", f.Kinds())
	}
}

// TestWorksheetDxfAttrs: the attributes the worksheet scan checks
// (sml.IsDxfAttr) include every one the pinned schema types ST_DxfId
// under CT_Worksheet (a conditional format rule's, a color filter's, a
// sort condition's dxfId), derived here from the generated table, not
// listed by hand.
func TestWorksheetDxfAttrs(t *testing.T) {
	got := map[string][]string{}
	seen := map[string]bool{}
	type item struct{ local, ctype string }
	for queue := []item{{"worksheet", "x:CT_Worksheet"}}; len(queue) > 0; queue = queue[1:] {
		it := queue[0]
		m, ok := schema.ContentModel(it.ctype)
		if !ok {
			continue
		}
		for _, a := range m.Attrs {
			if a.Type == "x:ST_DxfId" && a.Prefix == "" && !slices.Contains(got[it.local], a.Local) {
				got[it.local] = append(got[it.local], a.Local)
			}
		}
		for _, p := range m.Children {
			if p.Prefix != "x" || p.Type == "" || seen[p.Local+" "+p.Type] {
				continue
			}
			seen[p.Local+" "+p.Type] = true
			queue = append(queue, item{p.Local, p.Type})
		}
	}
	want := map[string]string{"cfRule": "dxfId", "colorFilter": "dxfId", "sortCondition": "dxfId"}
	if len(got) != len(want) {
		t.Fatalf("the schema's worksheet ST_DxfId attributes are %v, want %v", got, want)
	}
	for elem, attr := range want {
		if a := got[elem]; len(a) != 1 || a[0] != attr {
			t.Errorf("the schema's ST_DxfId attributes of %s are %v, want [%s]", elem, a, attr)
		}
		if !sml.IsDxfAttr(elem, attr) {
			t.Errorf("sml.IsDxfAttr(%s, %s) is false; the worksheet scan would not check it", elem, attr)
		}
	}
}
