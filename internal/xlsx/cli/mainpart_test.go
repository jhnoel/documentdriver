package xlsxcli

import (
	"bytes"
	"encoding/json"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestMainPartSameInEveryCommand pins ruling R7 for xlsx: read, find and
// apply take the same workbook part, the target of the package's one
// officeDocument relationship. Two such relationships, none, or a
// target the package lacks are invalid_document from every command,
// with one message; a target that differs from the part's name only in
// case names that part (part names are case-insensitive). The messages
// are opc.MainPartError's, one wording for the four tools (ruling
// C-batch3-8, rule R7, superseding d09c490's "package has no ..."
// strings).
func TestMainPartSameInEveryCommand(t *testing.T) {
	base, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}}}.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	rel := func(id, target string) string {
		return `<Relationship Id="` + id + `" Type="` + ctypes.RelOfficeDocument + `" Target="` + target + `"/>`
	}
	rels := func(body string) string {
		return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + body + `</Relationships>`
	}
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"range.set","at":"S!A1","values":[[2]]}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	const noRels = "\x00" // marker: drop _rels/.rels
	for _, c := range []struct {
		name, rels string
		want       string // "" for success, else the invalid_document message
	}{
		{"normal", rels(rel("rId1", "xl/workbook.xml")), ""},
		{"case-differing target", rels(rel("rId1", "XL/Workbook.XML")), ""},
		{"two, first missing", rels(rel("rId1", "xl/missing.xml") + rel("rId2", "xl/workbook.xml")), "the package has 2 officeDocument relationships; it may have one"},
		{"two, both present", rels(rel("rId1", "xl/workbook.xml") + rel("rId2", "/xl/workbook.xml")), "the package has 2 officeDocument relationships; it may have one"},
		{"target missing", rels(rel("rId1", "xl/missing.xml")), "the package has no workbook part: its relationship names xl/missing.xml, which is not in the package"},
		{"no officeDocument relationship", rels(""), "the package has no workbook part"},
		{"no package relationships", noRels, "the package has no workbook part"},
		{"external only", rels(`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="http://example.com/x.xlsx" TargetMode="External"/>`), "the package has no workbook part"},
	} {
		t.Run(c.name, func(t *testing.T) {
			parts, err := xlsxtest.Parts(base)
			if err != nil {
				t.Fatal(err)
			}
			if c.rels == noRels {
				delete(parts, "_rels/.rels")
			} else {
				parts["_rels/.rels"] = []byte(c.rels)
			}
			var members []opc.ZipMember
			for _, name := range slices.Sorted(maps.Keys(parts)) {
				members = append(members, opc.ZipMember{Name: name, Body: string(parts[name])})
			}
			data, err := opc.BuildZip(members...)
			if err != nil {
				t.Fatal(err)
			}
			in := filepath.Join(t.TempDir(), "in.xlsx")
			if err := os.WriteFile(in, data, 0o600); err != nil {
				t.Fatal(err)
			}
			for _, args := range [][]string{
				{"read", in},
				{"read", in, "--range", "S!A1"},
				{"find", in, "1"},
				{"apply", in, plan, "--dry-run"},
			} {
				var stdout, stderr bytes.Buffer
				code := run(args, &stdout, &stderr)
				if c.want == "" {
					if code != 0 {
						t.Errorf("%v: exit %d: %s", args[0:1], code, stderr.String())
					}
					continue
				}
				var v struct {
					Errors []struct{ Code, Message, Detail, Path string } `json:"errors"`
				}
				if err := json.Unmarshal(stderr.Bytes(), &v); err != nil || code != 1 || len(v.Errors) != 1 {
					t.Errorf("%v: exit %d stdout %s stderr %s", args[0:1], code, stdout.String(), stderr.String())
					continue
				}
				e := v.Errors[0]
				if e.Code != "invalid_document" || e.Message != c.want || e.Detail != "" || e.Path != "" {
					t.Errorf("%v: %+v, want invalid_document %q", args[0:1], e, c.want)
				}
			}
		})
	}
}
