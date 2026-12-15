package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestOpenErrorsSayWhatIsWrong: a file that is not a zip package (an
// OLE compound file, as apache-poi 58616.xlsx, a legacy or encrypted
// workbook; random bytes) is invalid_document from read and apply, and
// the message and detail say what is wrong without the tool's internal
// error chain or the file's directory, whether the caller gave a
// relative or an absolute path.
func TestOpenErrorsSayWhatIsWrong(t *testing.T) {
	dir := t.TempDir()
	compound := append([]byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}, make([]byte, 504)...)
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	t.Chdir(dir)
	for name, c := range map[string]struct {
		data []byte
		want string
	}{
		"compound.xlsx": {compound, "OLE compound file"},
		"noise.xlsx":    {[]byte("not a package at all"), "not a zip package"},
	} {
		if err := os.WriteFile(filepath.Join(dir, name), c.data, 0o600); err != nil {
			t.Fatal(err)
		}
		for _, path := range []string{name, filepath.Join(dir, name)} {
			for _, args := range [][]string{{"read", path}, {"apply", path, plan, "--dry-run"}} {
				var stdout, stderr bytes.Buffer
				code := run(args, &stdout, &stderr)
				var v struct {
					Errors []struct{ Code, Message, Detail string } `json:"errors"`
				}
				if err := json.Unmarshal(stderr.Bytes(), &v); err != nil || code != 1 || len(v.Errors) != 1 {
					t.Fatalf("%v: exit %d %s", args, code, stderr.String())
				}
				e := v.Errors[0]
				text := e.Message + " " + e.Detail
				if e.Code != "invalid_document" || !strings.Contains(text, c.want) || strings.Contains(text, "opc:") || strings.Contains(text, "zip:") || strings.Contains(text, dir) {
					t.Errorf("%v: %+v", args, e)
				}
			}
		}
	}
}

// TestNoWorkbookSaysWhatIsWrong: a package that relates no workbook
// part (calamine backward_slash_part_name.xlsx), or whose workbook part
// has another root (apache-poi sample-beta.xlsx), is invalid_document
// from read and apply alike, in the same words and without the edit
// layer's error prefix.
func TestNoWorkbookSaysWhatIsWrong(t *testing.T) {
	const ct = `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Override PartName="/xl/workbook.xml" ContentType="` + ctypes.CTSpreadsheetmlSheetMain + `"/></Types>`
	rels := func(body string) string {
		return `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + body + `</Relationships>`
	}
	wbRel := rels(`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="xl/workbook.xml"/>`)
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		name    string
		members []opc.ZipMember
		want    string
	}{
		{"no workbook", []opc.ZipMember{{Name: "[Content_Types].xml", Body: ct}, {Name: "_rels/.rels", Body: rels("")}}, "the package has no workbook part"},
		{"another root", []opc.ZipMember{{Name: "[Content_Types].xml", Body: ct}, {Name: "_rels/.rels", Body: wbRel}, {Name: "xl/workbook.xml", Body: `<x/>`}}, "the workbook part has no workbook root"},
	} {
		data, err := opc.BuildZip(c.members...)
		if err != nil {
			t.Fatal(err)
		}
		in := filepath.Join(dir, "in.xlsx")
		if err := os.WriteFile(in, data, 0o600); err != nil {
			t.Fatal(err)
		}
		for _, args := range [][]string{{"read", in}, {"apply", in, plan, "--dry-run"}} {
			code, _, errs := runCLI(t, args...)
			if code != 1 || len(errs) != 1 {
				t.Fatalf("%s %v: exit %d %+v", c.name, args, code, errs)
			}
			e := errs[0]
			if e.Code != cli.CodeInvalidDocument || e.Message != c.want || laws.Unexplained(e.Message+" "+e.Detail) != "" {
				t.Errorf("%s %v: %+v, want invalid_document %q", c.name, args, e, c.want)
			}
		}
	}
}
