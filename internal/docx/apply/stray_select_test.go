package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// strayBody is a paragraph of a run "kept", a w:t "bare" outside any run
// and a run "more".
const strayBody = `<w:p w14:paraId="00000001"><w:r><w:t>kept</w:t></w:r><w:t>bare</w:t><w:r><w:t>more</w:t></w:r></w:p>`

// strayKept is the stretch of strayBody around the stray w:t that every
// edit beside it keeps as stored.
const strayKept = `<w:t>bare</w:t><w:r><w:t>more</w:t></w:r>`

// TestStraySelection is ruling B89's selection rows: content outside a
// run is not selectable, so select "bare" is not_found, and a selection
// whose range would span it ("keptmore") is unreadable_target at
// ops[0].select with nothing written, in both modes; a selection beside
// it ("kept") is written and leaves the stray w:t byte-identical where it
// stood. paragraph.replace with read's markup writes nothing, and with a
// word changed in a run keeps the stray w:t where it stood. In the
// rich-bare-text fixture select "bare" is not_found.
func TestStraySelection(t *testing.T) {
	for _, mode := range []string{"direct", "track"} {
		for _, c := range []struct {
			sel, code string
		}{
			{"bare", "not_found"},
			{"keptmore", "unreadable_target"},
			{"keptbaremore", "not_found"},
		} {
			path := writeDocx(t, strayBody)
			before, _ := os.ReadFile(path) //nolint:errcheck,gosec // compared below
			st, _ := os.Stat(path)         //nolint:errcheck // compared below
			r, err := runText(path, planOf(t, path, mode, &ops.ReplaceText{At: "00000001", Select: c.sel, With: "x"}), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Rejected || r.Diagnostic.Code != c.code || r.Diagnostic.Path != "ops[0].select" {
				t.Errorf("%s: select %q: %s %+v, want %s at ops[0].select", mode, c.sel, r.Outcome, r.Diagnostic, c.code)
			}
			unchangedFile(t, path, before, st.ModTime())
		}
		path := writeDocx(t, strayBody)
		c := commit(t, path, planOf(t, path, mode, &ops.ReplaceText{At: "00000001", Select: "kept", With: "held"}))
		if c.Outcome != Committed || len(c.Parts) == 0 {
			t.Fatalf("%s: select kept: %s %+v", mode, c.Outcome, c.Diagnostic)
		}
		if doc := documentXML(t, path); !strings.Contains(doc, strayKept) || !strings.Contains(doc, "held") {
			t.Errorf("%s: after select kept, want %s kept as stored:\n%s", mode, strayKept, doc)
		}
	}

	path := writeDocx(t, strayBody)
	_, els := paragraphElements(readMarkup(t, path))
	el := els["00000001"]
	if el != `<p id="00000001">keptmore</p>` {
		t.Fatalf("read shows %q, want keptmore", el)
	}
	for _, mode := range []string{"direct", "track"} {
		before, _ := os.ReadFile(path) //nolint:errcheck,gosec // compared below
		st, _ := os.Stat(path)         //nolint:errcheck // compared below
		c := commit(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: "00000001", HTML: el}))
		if c.Outcome != Committed || len(c.Parts) != 0 {
			t.Errorf("%s: paragraph.replace with read's markup: %s changed %v", mode, c.Outcome, c.Parts)
		}
		unchangedFile(t, path, before, st.ModTime())
	}
	c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "00000001", HTML: `<p id="00000001">keptless</p>`}))
	if c.Outcome != Committed || len(c.Parts) == 0 {
		t.Fatalf("paragraph.replace changing a word: %s %+v", c.Outcome, c.Diagnostic)
	}
	if doc := documentXML(t, path); !strings.Contains(doc, `<w:r><w:t>kept</w:t></w:r><w:t>bare</w:t><w:r>`) || !strings.Contains(doc, "less") {
		t.Errorf("paragraph.replace changing a word: want the stray w:t kept where it stood:\n%s", doc)
	}

	// The rich-bare-text fixture: its stray w:t "bare" is not
	// selectable.
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	src := laws.Private(t, filepath.Join(root, "testdata", "docx", "rich-bare-text.docx"))
	r, err := runText(src, planOf(t, src, "direct", &ops.ReplaceText{At: "3AD8DD8D", Select: "bare", With: "x"}), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome != Rejected || r.Diagnostic.Code != "not_found" || r.Diagnostic.Path != "ops[0].select" {
		t.Errorf("rich-bare-text select bare: %s %+v, want not_found at ops[0].select", r.Outcome, r.Diagnostic)
	}
}

// TestOneTextCorpusRows are ruling B89's rows on the corpus documents it
// names (DOCX_CORPUS; a named file missing from it fails):
// tdf108714 77456D6F, whose page break stands outside a run, has find
// text without it and no selectable_text; in tdf159158 A and B the
// paragraph's text, find's and select's alike, has two U+FFFC (the
// mc:AlternateContent of one run and the w:pict of the next), so select
// "￼￼" resolves: with itself as with it writes nothing, and a
// change across the objects follows the rule for objects today, refused
// operation_failed at ops[0].select (a drawing is a blocking structure).
func TestOneTextCorpusRows(t *testing.T) {
	corpus := corpustest.Dir(t, "DOCX_CORPUS")
	if corpus == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	hit := func(path, id string) read.Object {
		t.Helper()
		b, err := os.ReadFile(path) //nolint:gosec // a corpus file
		if err != nil {
			t.Fatal(err)
		}
		f, err := read.Find(b, "", false, "markup", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatal(err)
		}
		for _, m := range f.Value["matches"].([]any) {
			if o := m.(read.Object); o["id"] == id {
				return o
			}
		}
		t.Fatalf("%s: find lists no %s", path, id)
		return nil
	}
	o := hit(filepath.Join(corpus, "ooxmlimport", "tdf108714.docx"), "77456D6F")
	if _, ok := o["selectable_text"]; ok || o["text"] != "Paragraph 5 in table" {
		t.Errorf("tdf108714 77456D6F: %v, want text without the stray break and no selectable_text", o)
	}
	for _, c := range []struct{ name, id string }{
		{"tdf159158_zOrder_behindDocA.docx", "13B0C425"},
		{"tdf159158_zOrder_behindDocB.docx", "005B8614"},
	} {
		src := filepath.Join(corpus, "ooxmlexport", c.name)
		o := hit(src, c.id)
		if _, ok := o["selectable_text"]; ok || o["text"] != "￼￼" {
			t.Errorf("%s %s: %v, want text of two U+FFFC and no selectable_text", c.name, c.id, o)
		}
		b, err := os.ReadFile(src) //nolint:gosec // a corpus file
		if err != nil {
			t.Fatal(err)
		}
		path := filepath.Join(t.TempDir(), "in.docx")
		if err := os.WriteFile(path, b, 0o600); err != nil {
			t.Fatal(err)
		}
		for _, mode := range []string{"direct", "track"} {
			r, err := runText(path, planOf(t, path, mode, &ops.ReplaceText{At: ops.ParagraphAddress(c.id), Select: "￼￼", With: "￼￼"}), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome == Rejected || len(r.Parts) != 0 {
				t.Errorf("%s %s: select and with of two U+FFFC: %s %v %+v, want nothing written", c.name, mode, r.Outcome, r.Parts, r.Diagnostic)
			}
			r, err = runText(path, planOf(t, path, mode, &ops.ReplaceText{At: ops.ParagraphAddress(c.id), Select: "￼￼", With: "x￼￼"}), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].select" {
				t.Errorf("%s %s: a change across the objects: %s %+v, want operation_failed at ops[0].select", c.name, mode, r.Outcome, r.Diagnostic)
			}
		}
	}
}
