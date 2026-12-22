package apply

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// entriesRun applies specs to book, whose parts change rewrites first
// (nil: none), and returns the output's parts.
func entriesRun(t *testing.T, book xlsxtest.Book, change func(name, body string) string, specs ...ops.Spec) (map[string][]byte, error) {
	t.Helper()
	data, err := book.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	in, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	names := make([]string, 0, len(in))
	for name := range in {
		names = append(names, name)
	}
	slices.Sort(names)
	var members []opc.ZipMember
	for _, name := range names {
		body := string(in[name])
		if change != nil {
			body = change(name, body)
		}
		members = append(members, opc.ZipMember{Name: name, Body: body})
	}
	if data, err = opc.BuildZip(members...); err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	src, dst := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	if err := os.WriteFile(src, data, 0o600); err != nil {
		t.Fatal(err)
	}
	if _, err := Run(src, ops.NewPlan(specs...), Options{Out: dst}); err != nil {
		return nil, err
	}
	if data, err = os.ReadFile(dst); err != nil { //nolint:gosec // test output
		t.Fatal(err)
	}
	out, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	return out, nil
}

// TestStrictSheetRelationship: a sheet added to a Strict workbook, new
// or a copy, has the relationship type of the workbook's own sheets.
func TestStrictSheetRelationship(t *testing.T) {
	xlsxtest.Skip(t, func() {
		strict, ok := ctypes.Rebase(sml.NSRelStrict+"/x", ctypes.RelWorksheet)
		if !ok {
			t.Fatal("no Strict type")
		}
		change := func(_, body string) string {
			return strings.NewReplacer(sml.NSMain, sml.NSStrict, sml.NSRel, sml.NSRelStrict).Replace(body)
		}
		book := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A"}}}
		out, err := entriesRun(t, book, change, &ops.SheetAdd{Name: "B"}, &ops.SheetDuplicate{At: ops.AtSheet("sheet:A"), Name: "C"})
		if err != nil {
			t.Fatal(err)
		}
		rels := string(out["xl/_rels/workbook.xml.rels"])
		if n := strings.Count(rels, `"`+strict+`"`); n != 3 || strings.Contains(rels, ctypes.RelWorksheet) {
			t.Errorf("relationships: %s", rels)
		}
	})
}
