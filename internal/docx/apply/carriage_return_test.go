package apply

import (
	"crypto/sha256"
	"encoding/hex"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// crRun is a run holding a w:cr between two words, as stored.
const crRun = `<w:r><w:t>one</w:t><w:cr/><w:t>two</w:t></w:r>`

// TestCarriageReturnRoundTrip: read shows a w:cr as <br> (ruling B76
// (a)); sending that markup back with paragraph.replace writes nothing,
// and changing one word elsewhere in the paragraph leaves the w:cr run
// byte-identical (the w:cr is kept as stored, not rewritten as a w:br;
// R4); text.replace selecting across the w:cr with "\n" matches it
// (select follows find's text, contract §6).
func TestCarriageReturnRoundTrip(t *testing.T) {
	body := `<w:p w14:paraId="00000001">` + crRun + `<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve"> three</w:t></w:r></w:p>`
	path := writeDocx(t, body)
	markup := readMarkup(t, path)
	_, els := paragraphElements(markup)
	el := els["00000001"]
	if !strings.Contains(el, "one<br>two") {
		t.Fatalf("read shows %q, want one<br>two", el)
	}
	before, _ := os.ReadFile(path) //nolint:errcheck,gosec // compared below
	st, _ := os.Stat(path)         //nolint:errcheck // compared below
	c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "00000001", HTML: el}))
	if c.Outcome != Committed || len(c.Parts) != 0 {
		t.Fatalf("paragraph.replace with read's markup: %s changed %v", c.Outcome, c.Parts)
	}
	unchangedFile(t, path, before, st.ModTime())

	c = commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "00000001", HTML: strings.Replace(el, "three", "four", 1)}))
	if c.Outcome != Committed || len(c.Parts) == 0 {
		t.Fatalf("paragraph.replace changing one word: %s changed %v", c.Outcome, c.Parts)
	}
	after, err := os.ReadFile(path) //nolint:gosec // the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	doc := string(zipEntries(t, after)["word/document.xml"])
	if !strings.Contains(doc, crRun) || !strings.Contains(doc, "four") {
		t.Errorf("after changing one word, want the w:cr run %s kept as stored:\n%s", crRun, doc)
	}

	for _, mode := range []string{"direct", "track"} {
		path := writeDocx(t, body)
		c := commit(t, path, planOf(t, path, mode, &ops.ReplaceText{At: "00000001", Select: "one\ntwo", With: "one\ntwo!"}))
		if c.Outcome != Committed || len(c.Parts) == 0 {
			t.Errorf("%s: text.replace selecting across the w:cr: %s %+v", mode, c.Outcome, c.Diagnostic)
		}
	}
}

// TestRunContentCorpusRows are ruling B76's rows on the documents it
// names: the paragraphs whose w:cr read now shows as <br> (77 and 452 in
// testOuterShdw, 1 in tdf118691 and in tdf170171's footer) show one <br>
// for each, find's text has one "\n" for each, and their markup sent back
// with paragraph.replace writes nothing in either mode; the paragraphs
// with content outside a run (a w:t in the rich-bare-text fixture, a
// page w:br in tdf108714) get read's note. rich-bare-text runs always;
// the corpus rows need DOCX_CORPUS, and a named file missing from it
// fails.
func TestRunContentCorpusRows(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	corpus := corpustest.Dir(t, "DOCX_CORPUS")
	type row struct {
		path, id string
		breaks   int // -1: a note row
	}
	rows := []row{{filepath.Join(root, "testdata", "docx", "rich-bare-text.docx"), "3AD8DD8D", -1}}
	if corpus != "" {
		for _, r := range []row{
			{"ooxmlexport/testOuterShdw.docx", "60C951DC", 77},
			{"ooxmlexport/testOuterShdw.docx", "794F3C8F", 452},
			{"ooxmlexport/tdf118691.docx", "6FC324EC", 1},
			{"ooxmlimport/tdf170171.docx", "5D387741", 1},
			{"ooxmlimport/tdf108714.docx", "77456D6F", -1},
		} {
			r.path = filepath.Join(corpus, filepath.FromSlash(r.path))
			rows = append(rows, r)
		}
	}
	for _, r := range rows {
		b, err := os.ReadFile(r.path)
		if err != nil {
			t.Fatal(err)
		}
		res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatal(err)
		}
		if r.breaks < 0 {
			if !slices.Contains(res.Notes, model.Note{At: r.id, Reason: "content outside a run is not shown"}) {
				t.Errorf("%s: read's notes %v, want the note at %s", r.path, res.Notes, r.id)
			}
			continue
		}
		_, els := paragraphElements(res.Value["markup"].(string))
		el, ok := els[r.id]
		if !ok {
			t.Fatalf("%s: read does not show %s", r.path, r.id)
		}
		if got := strings.Count(el, "<br>"); got != r.breaks {
			t.Errorf("%s %s: %d <br>, want %d", r.path, r.id, got, r.breaks)
		}
		f, err := read.Find(b, "", false, "markup", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatal(err)
		}
		for _, m := range f.Value["matches"].([]any) {
			if o := m.(read.Object); o["id"] == r.id {
				if got := strings.Count(o["text"].(string), "\n"); got != r.breaks {
					t.Errorf("%s %s: find's text has %d line breaks, want %d", r.path, r.id, got, r.breaks)
				}
			}
		}
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		for _, mode := range []string{"direct", "track"} {
			p, d := ops.NewPlan(base, "Ann", ops.ChangeMode(mode), &ops.ReplaceParagraph{At: ops.ParagraphAddress(r.id), HTML: el})
			if d != nil {
				t.Fatalf("plan: %+v", d)
			}
			out, err := Run(r.path, p, Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if out.Outcome == Rejected || len(out.Parts) != 0 {
				t.Errorf("%s %s %s: paragraph.replace with read's markup: %s %v %+v", r.path, r.id, mode, out.Outcome, out.Parts, out.Diagnostic)
			}
		}
	}
}
