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
		"compound.vsdx": {compound, "OLE compound file"},
		"noise.vsdx":    {[]byte("not a package at all"), "not a zip package"},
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

// TestNoContentTypesSaysWhatIsWrong: a drawing without a content types
// stream (libvisio recursion-cycle.vsdx, tab-short-prefix.vsdx) is
// invalid_document from read and apply, saying the stream is missing
// without the tool's internal error chain.
func TestNoContentTypesSaysWhatIsWrong(t *testing.T) {
	in := laws.WithoutParts(t, drawingFile(t), "[Content_Types].xml")
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, args := range [][]string{{"read", in}, {"apply", in, plan, "--dry-run"}} {
		code, _, errs := runCLI(t, args...)
		if code != 1 || len(errs) != 1 {
			t.Fatalf("%v: exit %d %+v", args, code, errs)
		}
		e := errs[0]
		text := e.Message + " " + e.Detail
		if e.Code != cli.CodeInvalidDocument || !strings.Contains(text, "no content types stream") || laws.Unexplained(text) != "" {
			t.Errorf("%v: %+v", args, e)
		}
	}
}

// TestNoVisioDocumentSaysWhatIsWrong: a package without a Visio
// document relationship (a pptx), or whose document part has another
// root, is invalid_document from read and apply, saying so in the
// words the other tools use, without the tool's internal "vsdx:"
// prefix.
func TestNoVisioDocumentSaysWhatIsWrong(t *testing.T) {
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	for name, c := range map[string]struct{ in, want string }{
		"no document part": {laws.WithParts(t, drawingFile(t), map[string]string{"_rels/.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>`}), "the package has no Visio document part"},
		"another root":     {laws.WithParts(t, drawingFile(t), map[string]string{"visio/document.xml": `<Other xmlns="x"/>`}), "visio/document.xml has no VisioDocument root"},
	} {
		for _, args := range [][]string{{"read", c.in}, {"apply", c.in, plan, "--dry-run"}} {
			code, _, errs := runCLI(t, args...)
			if code != 1 || len(errs) != 1 {
				t.Fatalf("%s %v: exit %d %+v", name, args[0], code, errs)
			}
			e := errs[0]
			text := e.Message + " " + e.Detail
			if e.Code != cli.CodeInvalidDocument || !strings.Contains(text, c.want) || strings.Contains(text, "vsdx:") || laws.Unexplained(text) != "" {
				t.Errorf("%s %v: %+v, want invalid_document saying %q", name, args[0], e, c.want)
			}
		}
	}
}

// TestDefectivePageLists (contract section 10; hunt5 finding 7,
// vsdx-no-docrels.vsdx and vsdx-empty-pagesrels.vsdx): a drawing whose
// document relationships are missing reads with no pages and a note
// saying why, not silently; a page whose part cannot be found shows no
// object count (none can be derived) and a note, never 0; no note
// carries an internal error chain.
func TestDefectivePageLists(t *testing.T) {
	for name, c := range map[string]struct {
		in   string
		at   string
		want string
	}{
		"no document relationships": {laws.WithoutParts(t, drawingFile(t), "visio/_rels/document.xml.rels"), "/visio/_rels/document.xml.rels", "is not in the package"},
		"empty pages relationships": {laws.WithParts(t, drawingFile(t), map[string]string{"visio/pages/_rels/pages.xml.rels": ""}), "/visio/pages/pages.xml", "visio/pages/_rels/pages.xml.rels is not well-formed XML"},
	} {
		code, out, errs := runCLI(t, "read", c.in)
		if code != 0 {
			t.Fatalf("%s: exit %d %+v", name, code, errs)
		}
		var r struct {
			Pages []map[string]any              `json:"pages"`
			Notes []struct{ At, Reason string } `json:"notes"`
		}
		if err := json.Unmarshal([]byte(out), &r); err != nil {
			t.Fatal(err)
		}
		noted := false
		for _, n := range r.Notes {
			noted = noted || n.At == c.at && strings.Contains(n.Reason, c.want)
		}
		if !noted {
			t.Errorf("%s: no note at %s says %q: %+v", name, c.at, c.want, r.Notes)
		}
		for _, p := range r.Pages {
			if _, ok := p["objects"]; ok {
				t.Errorf("%s: page %v shows objects for a part it could not find", name, p["id"])
			}
		}
		if p := laws.Unexplained(out); p != "" || strings.Contains(out, "vsdx:") {
			t.Errorf("%s: read carries an internal chain: %s", name, out)
		}
	}
}
