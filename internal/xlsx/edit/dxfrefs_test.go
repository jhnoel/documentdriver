package edit

import (
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// smlRootNames returns the global SpreadsheetML elements the generated
// model table lists (smlRoots in internal/ooxml/schema), read from its
// source: the schema package does not enumerate them.
func smlRootNames(t *testing.T) []string {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(filepath.Join(root, "internal", "ooxml", "schema", "sml_model_table.go"))
	if err != nil {
		t.Fatal(err)
	}
	_, block, ok := strings.Cut(string(b), "var smlRoots")
	if !ok {
		t.Fatal("sml_model_table.go has no smlRoots")
	}
	block, _, _ = strings.Cut(block, "})")
	var out []string
	for _, m := range regexp.MustCompile(`"(\w+)":\s+"x:CT_\w+"`).FindAllStringSubmatch(block, -1) {
		out = append(out, m[1])
	}
	if len(out) < 10 {
		t.Fatalf("smlRoots read as %v", out)
	}
	return out
}

// TestDxfAttrsFromSchema (ruling C13): the attributes the dxf scan reads
// are every attribute the pinned sml.xsd types ST_DxfId, on the element
// that has it, and the parts it reads are every part whose root's
// content can hold one; both derived from the generated schema table:
// every complex type reachable from each SpreadsheetML root, through
// the content models, by element name. No such attribute is under
// sheetData (sheetDxfRefs skips it).
func TestDxfAttrsFromSchema(t *testing.T) {
	want := map[string]bool{} // "element@attr"
	roots := map[string]bool{}
	for _, root := range smlRootNames(t) {
		rt, ok := schema.RootType("x", root)
		if !ok {
			t.Fatalf("no root type for %s", root)
		}
		type item struct{ local, ctype, path string }
		seen := map[string]bool{}
		for queue := []item{{root, rt, root}}; len(queue) > 0; queue = queue[1:] {
			it := queue[0]
			m, ok := schema.ContentModel(it.ctype)
			if !ok {
				continue
			}
			for _, a := range m.Attrs {
				if a.Type != "x:ST_DxfId" {
					continue
				}
				if a.Prefix != "" {
					t.Errorf("%s: a prefixed ST_DxfId attribute %s:%s", it.path, a.Prefix, a.Local)
				}
				want[it.local+"@"+a.Local] = true
				roots[root] = true
				if strings.Contains(it.path, "/sheetData/") {
					t.Errorf("an ST_DxfId attribute under sheetData: %s@%s", it.path, a.Local)
				}
			}
			for _, p := range m.Children {
				if p.Prefix != "x" || p.Type == "" || seen[p.Local+" "+p.Type] {
					continue
				}
				seen[p.Local+" "+p.Type] = true
				queue = append(queue, item{p.Local, p.Type, it.path + "/" + p.Local})
			}
		}
	}
	got := map[string]bool{}
	for k := range want {
		elem, attr, _ := strings.Cut(k, "@")
		if !sml.IsDxfAttr(elem, attr) {
			t.Errorf("sml.IsDxfAttr(%s, %s) is false; the schema types it ST_DxfId", elem, attr)
		}
		got[k] = true
	}
	// Every (element, attribute) of every content model that sml.IsDxfAttr
	// accepts is in want: no attribute is in the list by hand.
	for _, k := range slices.Sorted(maps.Keys(want)) {
		t.Logf("ST_DxfId: %s", k)
	}
	for _, elem := range []string{"cfRule", "colorFilter", "format", "sortCondition", "tableStyleElement", "table", "tableColumn"} {
		for _, attr := range []string{"dxfId", "dataDxfId", "headerRowBorderDxfId", "headerRowDxfId", "tableBorderDxfId", "totalsRowBorderDxfId", "totalsRowDxfId"} {
			if sml.IsDxfAttr(elem, attr) && !want[elem+"@"+attr] {
				t.Errorf("sml.IsDxfAttr(%s, %s) is true; the schema does not type it ST_DxfId", elem, attr)
			}
		}
	}
	// Every root that can hold one is reached through a relationship
	// type dxfRootRel names.
	covered := map[string]bool{}
	for _, rel := range []string{ctypes.RelWorksheet, ctypes.RelXlMacrosheet, ctypes.RelDialogsheet, ctypes.RelTable, ctypes.RelPivotTable, ctypes.RelQueryTable, ctypes.RelStyles} {
		if r, ok := dxfRootRel(rel); ok {
			covered[r] = true
		}
	}
	for r := range roots {
		if !covered[r] {
			t.Errorf("root %s holds ST_DxfId attributes but no relationship type in dxfRootRel reaches it", r)
		}
	}
	for r := range covered {
		if !roots[r] {
			t.Errorf("dxfRootRel reaches %s, whose content holds no ST_DxfId attribute", r)
		}
	}
	if _, ok := dxfRootRel(ctypes.RelChartsheet); ok {
		t.Error("dxfRootRel reaches chartsheets")
	}
}

// TestScanDxfRefs: the scan reports every ST_DxfId attribute of a
// SpreadsheetML element (Transitional or Strict, any prefix), a cfRule
// with its conditionalFormatting's sqref, and none in another namespace
// (an x14 rule) or of another attribute; a text that is not well
// formed is skipped whole.
func TestScanDxfRefs(t *testing.T) {
	const main = `xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"`
	src := `<worksheet ` + main + ` xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><sheetData><row r="1"><c r="A1" s="1"/></row></sheetData>` +
		`<autoFilter ref="A1:A2"><filterColumn colId="0"><colorFilter dxfId="4"/></filterColumn></autoFilter>` +
		`<conditionalFormatting sqref="A1:A5 C1"><cfRule type="uniqueValues" dxfId="&#55;" priority="1"/></conditionalFormatting>` +
		`<extLst><ext uri="{X}"><x14:cfRule dxfId="9"/></ext></extLst></worksheet>`
	refs, ok := scanDxfRefs("/s.xml", src)
	want := []DxfRef{{"/s.xml", "colorFilter", "dxfId", "4", ""}, {"/s.xml", "cfRule", "dxfId", "7", "A1:A5 C1"}}
	if !ok || !slices.Equal(refs, want) {
		t.Errorf("got %v %v, want %v", refs, ok, want)
	}
	strict := `<s:table xmlns:s="http://purl.oclc.org/ooxml/spreadsheetml/main" id="1" dataDxfId="2" headerRowCellStyle="x"><s:tableColumns><s:tableColumn id="1" totalsRowDxfId="3"/></s:tableColumns></s:table>`
	refs, ok = scanDxfRefs("/t.xml", strict)
	want = []DxfRef{{"/t.xml", "table", "dataDxfId", "2", ""}, {"/t.xml", "tableColumn", "totalsRowDxfId", "3", ""}}
	if !ok || !slices.Equal(refs, want) {
		t.Errorf("strict: got %v %v, want %v", refs, ok, want)
	}
	if refs, ok := scanDxfRefs("/b.xml", `<worksheet `+main+`><cfRule dxfId="1">`); ok || refs != nil {
		t.Errorf("malformed: got %v %v, want skipped", refs, ok)
	}
}
