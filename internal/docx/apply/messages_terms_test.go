package apply

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestRefusalsInDocumentTerms: a refusal says where in document terms
// (the body, a table cell), never by part name (hunt6 #10): a table-cell
// paragraph given to paragraph.delete is refused naming the body, not
// word/document.xml.
func TestRefusalsInDocumentTerms(t *testing.T) {
	b, err := create.Build(`<table><tr><td><p>cell</p></td></tr></table><p>body</p>`)
	if err != nil {
		t.Fatal(err)
	}
	m := regexp.MustCompile(`<w:tc>.*?w14:paraId="([0-9A-F]{8})"`).FindSubmatch(zipEntries(t, b)["word/document.xml"])
	if m == nil {
		t.Fatal("no cell paragraph id")
	}
	src := filepath.Join(t.TempDir(), "in.docx")
	if err := os.WriteFile(src, b, 0o600); err != nil {
		t.Fatal(err)
	}
	err = applyInPlace(laws.Private(t, src), filepath.Join(t.TempDir(), "out.docx"), laws.Direct,
		[]string{`{"op":"paragraph.delete","at":["` + string(m[1]) + `"]}`})
	var r refusal
	if !errors.As(err, &r) || r.d.Code != "operation_failed" {
		t.Fatalf("paragraph.delete of a cell paragraph: %v, want operation_failed", err)
	}
	if msg := r.d.Message; strings.Contains(msg, ".xml") || strings.Contains(msg, "word/") || !strings.Contains(msg, "of the body") {
		t.Errorf("message %q: want it in document terms (of the body), no part name", msg)
	}
}
