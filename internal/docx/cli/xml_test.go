package docxcli

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestXMLParts: with no address, xml lists every part with its content
// type and size; with a part's name, with or without its leading slash,
// it prints the part's bytes exactly.
func TestXMLParts(t *testing.T) {
	doc := rich(t)
	entries := zipEntries(t, doc)
	code, out, errs := runCLI(t, "xml", doc)
	if code != 0 {
		t.Fatalf("%d %+v", code, errs)
	}
	var list struct {
		Format string `json:"format"`
		Base   string `json:"base"`
		Parts  []struct {
			Name        string `json:"name"`
			ContentType string `json:"content_type"`
			Size        int    `json:"size"`
		} `json:"parts"`
	}
	dec := json.NewDecoder(strings.NewReader(out))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&list); err != nil {
		t.Fatalf("%v\n%s", err, out)
	}
	if list.Format != "docx" || !strings.HasPrefix(list.Base, "sha256:") || len(list.Parts) != len(entries) {
		t.Fatalf("listed %d parts, the zip has %d: %s", len(list.Parts), len(entries), out)
	}
	for _, p := range list.Parts {
		b, ok := entries[strings.TrimPrefix(p.Name, "/")]
		if !strings.HasPrefix(p.Name, "/") || !ok || p.Size != len(b) {
			t.Errorf("part %+v: zip has %d bytes (present %v)", p, len(b), ok)
		}
	}
	// rich.docx has no content types stream; in a complete package each
	// part has the type the stream gives it, the stream itself too (by
	// its Default for xml).
	full := filepath.Join(t.TempDir(), "three.docx")
	writePackage(t, full, threeDoc)
	if _, out, _ := runCLI(t, "xml", full); !strings.Contains(out, `{"name":"/word/document.xml","content_type":"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"`) ||
		!strings.Contains(out, `{"name":"/[Content_Types].xml","content_type":"application/xml"`) {
		t.Errorf("content types: %s", out)
	}
	if code, _, errs := runCLI(t, "xml", doc, "word/media/a.png"); code != 2 || errs[0].Code != "usage" {
		t.Errorf("a binary part: %d %+v", code, errs)
	}
	for _, name := range []string{"word/document.xml", "/word/document.xml", "WORD/Document.xml"} {
		code, out, errs := runCLI(t, "xml", doc, name)
		if code != 0 || out != string(entries["word/document.xml"]) {
			t.Errorf("xml %s: %d %+v, %d bytes, want the part's %d", name, code, errs, len(out), len(entries["word/document.xml"]))
		}
	}
}

// TestXMLParagraph: an address read shows prints that paragraph's
// source <w:p>, in the main document (where the file holds no address
// yet) and in a header; an unknown address is not_found.
func TestXMLParagraph(t *testing.T) {
	doc := filepath.Join(t.TempDir(), "three.docx")
	writePackage(t, doc, threeDoc)
	code, out, errs := runCLI(t, "find", doc, "Beta")
	if code != 0 {
		t.Fatalf("find: %d %+v", code, errs)
	}
	var found struct {
		Matches []struct {
			ID string `json:"id"`
		} `json:"matches"`
	}
	if err := json.Unmarshal([]byte(out), &found); err != nil || len(found.Matches) != 1 {
		t.Fatalf("find: %v %s", err, out)
	}
	code, out, errs = runCLI(t, "xml", doc, found.Matches[0].ID)
	if want := `<w:p><w:r><w:t>Beta names acme corp here.</w:t></w:r></w:p>`; code != 0 || out != want {
		t.Errorf("paragraph: %d %+v %q, want %q", code, errs, out, want)
	}

	code, out, errs = runCLI(t, "xml", rich(t), "ABCDEF01")
	if code != 0 || !strings.HasPrefix(out, "<w:p") || !strings.Contains(out, ">head<") || !strings.HasSuffix(out, "</w:p>") {
		t.Errorf("header paragraph: %d %+v %q", code, errs, out)
	}

	if code, _, errs := runCLI(t, "xml", doc, "0BADBEEF"); code != 1 || len(errs) != 1 || errs[0].Code != "not_found" {
		t.Errorf("unknown address: %d %+v", code, errs)
	}
}

// TestXMLOpenFailure: a file that is not a package is refused as read
// refuses it, in the same words and without the engine's package names.
func TestXMLOpenFailure(t *testing.T) {
	bad := filepath.Join(t.TempDir(), "bad.docx")
	if err := os.WriteFile(bad, []byte("not a zip"), 0o600); err != nil {
		t.Fatal(err)
	}
	_, _, want := runCLI(t, "read", bad)
	for _, args := range [][]string{{"xml", bad}, {"xml", bad, "word/document.xml"}, {"xml", bad, "0BADBEEF"}} {
		code, out, errs := runCLI(t, args...)
		if code != 1 || out != "" || len(errs) != 1 || errs[0].Code != "invalid_document" || errs[0].Message != want[0].Message || strings.Contains(errs[0].Message, "opc:") {
			t.Errorf("%v: %d %q %+v, want read's %+v", args, code, out, errs, want)
		}
	}
}
