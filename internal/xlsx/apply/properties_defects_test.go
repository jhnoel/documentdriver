package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSetPropertiesPackageDefects (contract §10 and its Core properties
// refusals): the three causes by which corpus workbooks that read
// refuse document.set_properties, each built small. apache-poi
// 54764.xlsx (an entity XML does not define in docProps/core.xml),
// libreoffice tdf100709.xlsx and openpyxl empty_with_no_properties.xlsx
// (the package relationship names a core part the package does not
// hold), calamine workbook_properties.xlsx and
// workbook_custom_properties.xlsx (docProps/core.xml with no package
// relationship). Each reads, with the note the contract gives (none for
// an unrelated part: the package has no core properties); a cell.set
// elsewhere saves; document.set_properties refuses at ops[0] with the
// contract's code and changes nothing.
func TestSetPropertiesPackageDefects(t *testing.T) {
	xlsxtest.Skip(t, func() {
		made := filepath.Join(t.TempDir(), "props.xlsx")
		if _, err := Run(propsBook(t), ops.NewPlan(allProps()), Options{Out: made}); err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(made) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		parts, err := xlsxtest.Parts(data)
		if err != nil {
			t.Fatal(err)
		}
		coreRel := regexp.MustCompile(`<Relationship [^>]*Type="` + regexp.QuoteMeta(ctypes.RelMetadataCoreProperties) + `"[^>]*/>`)
		if !coreRel.Match(parts["_rels/.rels"]) {
			t.Fatalf("no core properties relationship in %s", parts["_rels/.rels"])
		}
		coreOverride := regexp.MustCompile(`<Override [^>]*PartName="/docProps/core.xml"[^>]*/>`)
		for _, c := range []struct {
			name   string
			edit   func(map[string]string)
			noteAt string // "" for no note
			code   string
		}{
			{"undefined entity", func(m map[string]string) {
				m["docProps/core.xml"] = strings.Replace(m["docProps/core.xml"], "<dc:title>T", "<dc:title>&bogus;T", 1)
			}, "docProps/core.xml", cli.CodeUnreadableTarget},
			{"relationship to a missing part", func(m map[string]string) {
				delete(m, "docProps/core.xml")
				m["[Content_Types].xml"] = coreOverride.ReplaceAllString(m["[Content_Types].xml"], "")
			}, "_rels/.rels", cli.CodeUnreadableTarget},
			{"part without a relationship", func(m map[string]string) {
				m["_rels/.rels"] = coreRel.ReplaceAllString(m["_rels/.rels"], "")
			}, "", cli.CodeOperationFailed},
		} {
			t.Run(c.name, func(t *testing.T) {
				m := map[string]string{}
				for k, v := range parts {
					m[k] = string(v)
				}
				c.edit(m)
				members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: m["[Content_Types].xml"]}}
				for _, name := range slices.Sorted(maps.Keys(m)) {
					if name != "[Content_Types].xml" {
						members = append(members, opc.ZipMember{Name: name, Body: m[name]})
					}
				}
				z, err := opc.BuildZip(members...)
				if err != nil {
					t.Fatal(err)
				}
				in := filepath.Join(t.TempDir(), "bad.xlsx")
				if err := os.WriteFile(in, z, 0o600); err != nil {
					t.Fatal(err)
				}
				wb, err := read.Workbook(z, read.Options{})
				if err != nil {
					t.Fatalf("read: %v", err)
				}
				if len(wb.Properties) != 0 {
					t.Errorf("summary properties %v, want none", wb.Properties)
				}
				var at []string
				for _, n := range wb.Notes {
					at = append(at, n.At)
				}
				if want := []string{c.noteAt}; c.noteAt == "" && len(at) != 0 || c.noteAt != "" && !slices.Equal(at, want) {
					t.Errorf("notes at %v, want %q", at, c.noteAt)
				}
				if _, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("S!B1"), Value: ops.Num(2)}), Options{Out: filepath.Join(t.TempDir(), "o.xlsx")}); err != nil {
					t.Errorf("an edit elsewhere was blocked: %v", err)
				}
				out := filepath.Join(t.TempDir(), "p.xlsx")
				_, err = Run(in, ops.NewPlan(propsSet("title", "x")), Options{Out: out})
				var e *cli.Error
				if !errors.As(err, &e) || e.Code != c.code || e.Path != "ops[0]" {
					t.Errorf("set_properties: %v, want %s at ops[0]", err, c.code)
				}
				if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
					t.Errorf("a refused plan wrote %s (%v)", out, err)
				}
			})
		}
	})
}
