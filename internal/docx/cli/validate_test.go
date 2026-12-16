package docxcli

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// trackedDoc makes a document with tracked changes the way an agent
// would: create from HTML, then a tracked replacement. It returns the
// document's path and its word/document.xml.
func trackedDoc(t *testing.T) (string, string) {
	t.Helper()
	dir := t.TempDir()
	html := filepath.Join(dir, "in.html")
	if err := os.WriteFile(html, []byte(`<h1>Terms</h1><p>Acme Corp shall pay.</p><p>Nothing else.</p>`), 0o644); err != nil {
		t.Fatal(err)
	}
	doc := filepath.Join(dir, "doc.docx")
	if code, _, errs := runCLI(t, "create", html, "-o", doc); code != 0 {
		t.Fatalf("create: %d %+v", code, errs)
	}
	plan := `{"author":"Ed","change_mode":"track","ops":[{"op":"text.revise","all":true,"edits":[{"select":"Acme Corp","with":"Globex Ltd"}]}]}`
	if code, _, errs := applyPlan(t, doc, plan); code != 0 {
		t.Fatalf("apply: %d %+v", code, errs)
	}
	return doc, string(zipEntries(t, doc)["word/document.xml"])
}

// zipEntries reads every entry of the zip at path.
func zipEntries(t *testing.T, path string) map[string][]byte {
	t.Helper()
	zr, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer zr.Close() //nolint:errcheck // read only
	out := map[string][]byte{}
	for _, f := range zr.File {
		rc, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		b, err := io.ReadAll(rc)
		rc.Close() //nolint:errcheck,gosec // read only
		if err != nil {
			t.Fatal(err)
		}
		out[f.Name] = b
	}
	return out
}

// writeZip writes entries as a zip at path, [Content_Types].xml first.
func writeZip(t *testing.T, path string, entries map[string][]byte) {
	t.Helper()
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	names := []string{"[Content_Types].xml"}
	for name := range entries {
		if name != names[0] {
			names = append(names, name)
		}
	}
	for _, name := range names {
		w, err := zw.Create(name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write(entries[name]); err != nil {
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

// withDocumentXML copies the package at src with its main document
// replaced by xml.
func withDocumentXML(t *testing.T, src, xml string) string {
	t.Helper()
	out := filepath.Join(t.TempDir(), "edited.docx")
	entries := zipEntries(t, src)
	entries["word/document.xml"] = []byte(xml)
	writeZip(t, out, entries)
	return out
}

type validation struct {
	Format   string `json:"format"`
	Base     string `json:"base"`
	Valid    bool   `json:"valid"`
	Findings []struct {
		Part    string `json:"part"`
		Message string `json:"message"`
		Count   int    `json:"count"`
		At      []struct {
			Element string `json:"element"`
			Offset  int    `json:"offset"`
		} `json:"at"`
		New *bool `json:"new"`
	} `json:"findings"`
}

func validate(t *testing.T, args ...string) validation {
	t.Helper()
	code, out, errs := runCLI(t, append([]string{"validate"}, args...)...)
	if code != 0 {
		t.Fatalf("validate %v: %d %+v", args, code, errs)
	}
	var v validation
	dec := json.NewDecoder(strings.NewReader(out))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&v); err != nil || v.Format != "docx" {
		t.Fatalf("%v\n%s", err, out)
	}
	return v
}

// TestValidate: a document the tool wrote is valid; a hand edit that
// drops a revision's author is reported at the w:ins whose start tag
// begins at the reported offset, marked new against the original; XML
// that does not parse is reported where parsing stopped.
func TestValidate(t *testing.T) {
	doc, xml := trackedDoc(t)
	if v := validate(t, doc); !v.Valid || len(v.Findings) != 0 || !strings.HasPrefix(v.Base, "sha256:") {
		t.Fatalf("the tool's own output: %+v", v)
	}

	i := strings.Index(xml, "<w:ins ")
	if i < 0 {
		t.Fatalf("no tracked insertion in %s", xml)
	}
	end := i + strings.Index(xml[i:], ">")
	tag := xml[i:end]
	noAuthor := tag
	if j := strings.Index(tag, ` w:author="`); j >= 0 {
		k := j + len(` w:author="`) + strings.Index(tag[j+len(` w:author="`):], `"`) + 1
		noAuthor = tag[:j] + tag[k:]
	}
	broken := withDocumentXML(t, doc, xml[:i]+noAuthor+xml[end:])
	v := validate(t, broken, "--against", doc)
	if v.Valid || len(v.Findings) != 1 {
		t.Fatalf("missing author: %+v", v)
	}
	f := v.Findings[0]
	if f.Part != "word/document.xml" || f.Message != "schema: w:ins lacks required attribute w:author" || f.Count != 1 {
		t.Errorf("finding: %+v", f)
	}
	if len(f.At) != 1 || f.At[0].Element != "w:ins" || f.At[0].Offset != i {
		t.Errorf("at: %+v, want w:ins at %d", f.At, i)
	}
	if f.New == nil || !*f.New {
		t.Errorf("new: %v, want true against the original", f.New)
	}
	// Against itself the fault is old; without --against there is no new.
	if v := validate(t, broken, "--against", broken); v.Findings[0].New == nil || *v.Findings[0].New {
		t.Errorf("against itself: %+v", v.Findings[0])
	}
	if v := validate(t, broken); v.Findings[0].New != nil {
		t.Errorf("without --against: new = %v", *v.Findings[0].New)
	}

	// XML that does not parse: one finding, located where parsing stopped.
	cut := strings.Index(xml, "</w:p>")
	unclosed := withDocumentXML(t, doc, xml[:cut]+xml[cut+len("</w:p>"):])
	v = validate(t, unclosed)
	if v.Valid || len(v.Findings) != 1 || !strings.HasPrefix(v.Findings[0].Message, "xml: not well-formed") {
		t.Fatalf("unclosed: %+v", v)
	}
	if at := v.Findings[0].At; len(at) != 1 || at[0].Element != "" || at[0].Offset < cut {
		t.Errorf("unclosed at: %+v, want an offset at or after %d", at, cut)
	}

	// Not a package at all: a fault of the package, still exit 0.
	junk := filepath.Join(t.TempDir(), "junk.docx")
	if err := os.WriteFile(junk, []byte("not a zip"), 0o644); err != nil {
		t.Fatal(err)
	}
	if v := validate(t, junk); v.Valid || len(v.Findings) == 0 || v.Findings[0].Part != "" {
		t.Errorf("junk: %+v", v)
	}
	if code, _, errs := runCLI(t, "validate", filepath.Join(t.TempDir(), "missing.docx")); code != 1 || errs[0].Code != "io" {
		t.Errorf("missing file: %d %+v", code, errs)
	}
}
