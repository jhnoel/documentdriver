package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// emptyRunPara is fdo73550.docx's second paragraph: a run with run
// properties (a font) and no content, and the same font on the mark.
const emptyRunPara = `<w:p w14:paraId="0000000B"><w:pPr><w:rPr><w:rFonts w:ascii="Segoe UI" w:hAnsi="Segoe UI" w:cs="Segoe UI"/></w:rPr></w:pPr>` +
	`<w:r><w:rPr><w:rFonts w:cs="Segoe UI" w:ascii="Segoe UI" w:hAnsi="Segoe UI"/><w:szCs w:val="20"/></w:rPr></w:r></w:p>`

// TestReplaceEmptyRunParagraph (ruling B17): read shows a paragraph whose
// one run holds nothing as an empty <p>, with no run formatting; sent
// back through paragraph.replace it writes nothing in either mode (the
// empty run is not shown and is kept, R4); text added to it takes no
// formatting from the empty run (there is no text beside it), and the
// empty run is kept beside the new text.
func TestReplaceEmptyRunParagraph(t *testing.T) {
	in := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r></w:p>`+emptyRunPara)
	m := paragraphMarkup(t, in, []string{"0000000B"})["0000000B"]
	if m != `<p id="0000000B"></p>` {
		t.Fatalf("read shows %q, want an empty <p> with no style", m)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, replaceOp("0000000B", m)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || len(r.Parts) != 0 || len(r.Changed) != 0 {
			t.Errorf("%s: identity replace wrote %v, changed %v (%+v)", mode, r.Parts, r.Changed, r.Diagnostic)
		}
	}
	path := laws.Private(t, in)
	r, err := runText(path, opsText(t, path, laws.Direct, replaceOp("0000000B", `<p>new</p>`)), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Rejected {
		t.Fatalf("adding text refused: %+v", r.Diagnostic)
	}
	if after := r.Markup["0000000B"]; after != `<p id="0000000B">new</p>` {
		t.Errorf("after adding text read shows %q", after)
	}
	x := string(zipEntries(t, r.Snapshot)["word/document.xml"])
	if !strings.Contains(x, `<w:szCs w:val="20"/></w:rPr></w:r><w:r><w:t>new</w:t></w:r>`) {
		t.Errorf("new text is not a plain run after the kept empty run:\n%s", x)
	}
}

// TestEmptyRunCorpus (ruling B17): fdo73550.docx reads with no
// font-family on its second paragraph (an empty run's font), and its
// paragraph sent back through paragraph.replace writes nothing. Needs
// DOCX_CORPUS.
func TestEmptyRunCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	in := filepath.Join(dir, "ooxmlexport", "fdo73550.docx")
	if _, err := os.Stat(in); err != nil {
		t.Fatal(err)
	}
	ids := markupIDs(t, in)
	if len(ids) != 3 {
		t.Fatalf("fdo73550 shows %d paragraphs, want 3", len(ids))
	}
	m := paragraphMarkup(t, in, ids)[ids[1]]
	if m != `<p id="`+ids[1]+`"></p>` {
		t.Fatalf("second paragraph reads %q, want an empty <p> with no font-family", m)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, replaceOp(ids[1], m)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || len(r.Parts) != 0 {
			t.Errorf("%s: identity replace wrote %v (%+v)", mode, r.Parts, r.Diagnostic)
		}
	}
}
