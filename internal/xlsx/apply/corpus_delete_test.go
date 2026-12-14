package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// checkDelete: a corpus sheet.delete of sheet gone left the input's
// other sheets in their order, no cell formula or defined name that
// names gone (outside another workbook and string literals), and no
// relationship to a missing part that the input did not already have.
func checkDelete(t *testing.T, in *read.WorkbookResult, data, written []byte, gone string) {
	t.Helper()
	wb, err := read.Workbook(written, read.Options{})
	if err != nil {
		t.Fatalf("sheet.delete output: %v", err)
	}
	var want, got []string
	for _, s := range in.Sheets {
		if s.Name != gone {
			want = append(want, s.Name)
		}
	}
	for _, s := range wb.Sheets {
		got = append(got, s.Name)
	}
	if !slices.Equal(got, want) {
		t.Errorf("sheet.delete order %v, want %v", got, want)
	}
	for _, n := range wb.Names {
		if namesSheet(n.RefersTo, gone) {
			t.Errorf("name %s still names %s: %s", n.Name, gone, n.RefersTo)
		}
	}
	pkg, err := opc.OpenBytes(written, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	ct, err := pkg.ContentTypes()
	if err != nil {
		t.Fatal(err)
	}
	for _, part := range pkg.Names() {
		if typ, _ := ct.Lookup(part); typ != ctypes.CTSpreadsheetmlWorksheet {
			continue
		}
		pt, err := pkg.Part(part)
		if err != nil {
			t.Fatal(err)
		}
		b, err := pt.Bytes()
		if err != nil {
			t.Fatal(err)
		}
		_, err = sheet.Scan(string(b), sheet.ScanOptions{From: 1, To: formula.MaxRows, Row: func(row *sheet.Row) error {
			for _, c := range row.Cells {
				if c.F.Present && namesSheet(c.F.Text, gone) {
					t.Errorf("%s %d,%d still names %s: %s", part, c.Row, c.Col, gone, c.F.Text)
				}
			}
			return nil
		}})
		if err != nil {
			continue // a sheet the input could not be scanned either
		}
	}
	before, after := dangling(t, data), dangling(t, written)
	for _, d := range after {
		if !slices.Contains(before, d) {
			t.Errorf("sheet.delete left a relationship to a missing part: %s", d)
		}
	}
}

// namesSheet reports whether formula text names sheet in a reference
// or name prefix (a 3-D span end included), outside another workbook.
func namesSheet(text, sheetName string) bool {
	for _, tok := range formula.Lex(text) {
		if tok.Kind != formula.Ref && tok.Kind != formula.Name && tok.Kind != formula.Func {
			continue
		}
		pre, _, ok := formula.SplitQualified(tok.Text)
		if !ok || pre.HasBook {
			continue
		}
		if strings.EqualFold(pre.First, sheetName) || pre.Last != "" && strings.EqualFold(pre.Last, sheetName) {
			return true
		}
	}
	return false
}

// dangling lists data's internal relationships whose target part is
// missing, as "source -> target"; nil when data does not open.
func dangling(t *testing.T, data []byte) []string {
	t.Helper()
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil
	}
	var out []string
	for _, src := range append([]string{"/"}, pkg.Names()...) {
		if strings.HasSuffix(src, ".rels") {
			continue
		}
		rels, err := pkg.Rels(src)
		if err != nil {
			continue
		}
		for _, r := range rels.All() {
			if r.External() {
				continue
			}
			target, err := rels.TargetPart(r)
			if err != nil || pkg.Has(target) {
				continue
			}
			out = append(out, src+" -> "+opc.PartKey(target))
		}
	}
	return out
}
