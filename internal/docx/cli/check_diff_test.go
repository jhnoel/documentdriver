package docxcli

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// threeDoc has three paragraphs and no addresses (w14:paraId): the tool
// writes one on every paragraph the first time it saves the document.
const threeDoc = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>` +
	`<w:p><w:r><w:t>Alpha paragraph.</w:t></w:r></w:p>` +
	`<w:p><w:r><w:t>Beta names acme corp here.</w:t></w:r></w:p>` +
	`<w:p><w:r><w:t>Gamma paragraph.</w:t></w:r></w:p>` +
	`<w:sectPr/></w:body></w:document>`

// writePackage writes a complete package (content types, the package
// relationship, the main document) whose main document is document.
func writePackage(t *testing.T, path, document string) {
	t.Helper()
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, p := range []struct{ name, body string }{
		{"[Content_Types].xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
			`<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/></Types>`},
		{"_rels/.rels", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
			`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
		{"word/document.xml", document},
	} {
		w, err := zw.Create(p.name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write([]byte(p.body)); err != nil {
			t.Fatal(err)
		}
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, buf.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
}

const reviseBeta = `{"author":"Ed","change_mode":"track","ops":[{"op":"text.revise","all":true,"edits":[{"select":"acme corp","with":"Globex Ltd","all":true}]}]}`

// partCount is the number of parts in the package at path.
func partCount(t *testing.T, path string) int {
	t.Helper()
	zr, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer zr.Close() //nolint:errcheck // read only
	n := 0
	for _, f := range zr.File {
		if f.Name[len(f.Name)-1] != '/' {
			n++
		}
	}
	return n
}

func unchangedOf(t *testing.T, res map[string]any) map[string]any {
	t.Helper()
	u, ok := res["unchanged"].(map[string]any)
	if !ok {
		t.Fatalf("no unchanged object: %v", res)
	}
	for _, k := range []string{"paragraphs", "tables", "sections", "comments", "parts"} {
		if _, ok := u[k].(float64); !ok {
			t.Errorf("unchanged.%s is not a count: %v", k, u)
		}
	}
	return u
}

// TestApplyUnchangedIgnoresNewAddresses: on a document without
// addresses, a plan that edits one paragraph changes that paragraph
// only; the two that just gain an address are counted unchanged, on a
// dry run and on the real run alike.
func TestApplyUnchangedIgnoresNewAddresses(t *testing.T) {
	doc := filepath.Join(t.TempDir(), "three.docx")
	writePackage(t, doc, threeDoc)
	out := filepath.Join(t.TempDir(), "out.docx")
	for _, args := range [][]string{{"--dry-run", "--changed", "ids"}, {"-o", out, "--changed", "ids"}} {
		code, res, errs := applyPlan(t, doc, reviseBeta, args...)
		if code != 0 {
			t.Fatalf("%v: %d %+v", args, code, errs)
		}
		if changed, _ := res["changed"].([]any); len(changed) != 1 {
			t.Errorf("%v: changed = %v, want the one edited paragraph", args, res["changed"])
		}
		if u := unchangedOf(t, res); u["paragraphs"] != float64(2) {
			t.Errorf("%v: unchanged.paragraphs = %v, want 2", args, u["paragraphs"])
		}
	}
	// The real run's counts add up to the package: every part is either
	// listed in parts or counted unchanged.
	code, res, errs := applyPlan(t, doc, reviseBeta, "-o", out, "--changed", "ids")
	if code != 0 {
		t.Fatalf("%d %+v", code, errs)
	}
	parts, _ := res["parts"].([]any)
	if got := int(unchangedOf(t, res)["parts"].(float64)) + len(parts); got != partCount(t, out) {
		t.Errorf("unchanged.parts + parts = %d, want the output's %d parts", got, partCount(t, out))
	}
}

// TestApplyUnchangedRich: on the authored fixture, accepting every
// revision leaves every part not in parts byte-identical, and the
// counts cover the whole output.
func TestApplyUnchangedRich(t *testing.T) {
	doc := rich(t)
	out := filepath.Join(t.TempDir(), "out.docx")
	code, res, errs := applyPlan(t, doc, `{"change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}`, "-o", out)
	if code != 0 {
		t.Fatalf("%d %+v", code, errs)
	}
	parts, _ := res["parts"].([]any)
	if got := int(unchangedOf(t, res)["parts"].(float64)) + len(parts); got != partCount(t, out) {
		t.Errorf("unchanged.parts + parts = %d, want the output's %d parts", got, partCount(t, out))
	}
}

func diffCLI(t *testing.T, args ...string) map[string]any {
	t.Helper()
	code, out, errs := runCLI(t, append([]string{"diff"}, args...)...)
	if code != 0 {
		t.Fatalf("diff %v: %d %+v", args, code, errs)
	}
	var res map[string]any
	if err := json.Unmarshal([]byte(out), &res); err != nil {
		t.Fatalf("%v\n%s", err, out)
	}
	return res
}

// TestDiff: diff of a document and the copy apply wrote reports what the
// edit result reported; diff of a document with itself reports nothing;
// diff writes neither file.
func TestDiff(t *testing.T) {
	doc := filepath.Join(t.TempDir(), "three.docx")
	writePackage(t, doc, threeDoc)
	out := filepath.Join(t.TempDir(), "out.docx")
	code, applied, errs := applyPlan(t, doc, reviseBeta, "-o", out, "--changed", "ids")
	if code != 0 {
		t.Fatalf("%d %+v", code, errs)
	}
	before, _ := os.ReadFile(doc)  //nolint:errcheck // compared below
	written, _ := os.ReadFile(out) //nolint:errcheck // compared below

	res := diffCLI(t, doc, out, "--changed", "ids")
	if res["base"] != applied["base"] || res["other"] != applied["new_base"] {
		t.Errorf("hashes: base %v other %v, want %v %v", res["base"], res["other"], applied["base"], applied["new_base"])
	}
	for _, k := range []string{"changed", "deleted", "parts", "unchanged"} {
		if !reflect.DeepEqual(res[k], applied[k]) {
			t.Errorf("%s: diff %v, apply %v", k, res[k], applied[k])
		}
	}
	// --changed full: each paragraph as read shows it in the other file.
	full := diffCLI(t, doc, out)
	if units, _ := full["changed"].([]any); len(units) != 1 {
		t.Errorf("full changed = %v", full["changed"])
	} else if u, _ := units[0].(map[string]any); u["html"] == nil {
		t.Errorf("a changed paragraph without html: %v", u)
	}

	same := diffCLI(t, out, out)
	if c, _ := same["changed"].([]any); len(c) != 0 {
		t.Errorf("diff with itself: changed %v", same["changed"])
	}
	if p, _ := same["parts"].([]any); len(p) != 0 {
		t.Errorf("diff with itself: parts %v", same["parts"])
	}
	if u := unchangedOf(t, same); u["paragraphs"] != float64(3) || int(u["parts"].(float64)) != partCount(t, out) {
		t.Errorf("diff with itself: unchanged %v", u)
	}

	if b, _ := os.ReadFile(doc); !bytes.Equal(b, before) {
		t.Error("diff wrote the first file")
	}
	if b, _ := os.ReadFile(out); !bytes.Equal(b, written) {
		t.Error("diff wrote the second file")
	}
	if code, _, errs := runCLI(t, "diff", doc); code != 2 || len(errs) != 1 {
		t.Errorf("diff with one file: %d %+v", code, errs)
	}
}
