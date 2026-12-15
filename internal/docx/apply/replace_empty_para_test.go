package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestEmptyTextParagraphCorpus (ruling B24): tdf131203.docx's empty
// paragraphs are a run with a size and an empty w:t; read shows them
// with no font-size, and each sent back through paragraph.replace
// writes nothing in either mode. Needs DOCX_CORPUS.
func TestEmptyTextParagraphCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	in := filepath.Join(dir, "ooxmlexport", "tdf131203.docx")
	if _, err := os.Stat(in); err != nil {
		t.Fatal(err)
	}
	ids := markupIDs(t, in)
	if len(ids) < 2 {
		t.Fatalf("tdf131203 shows %d paragraphs", len(ids))
	}
	m := paragraphMarkup(t, in, ids[:2])[ids[1]]
	if m != `<p id="`+ids[1]+`" style="text-align:left;"></p>` {
		t.Fatalf("second paragraph reads %q, want an empty <p> with no font-size", m)
	}
	if first := paragraphMarkup(t, in, ids[:1])[ids[0]]; !strings.Contains(first, "font-size:10pt;") {
		t.Errorf("first paragraph (text) reads %q, want its font-size:10pt", first)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, replaceOp(ids[1], m)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || len(r.Parts) != 0 || len(r.Changed) != 0 {
			t.Errorf("%s: identity replace wrote %v, changed %v (%+v)", mode, r.Parts, r.Changed, r.Diagnostic)
		}
	}
}
