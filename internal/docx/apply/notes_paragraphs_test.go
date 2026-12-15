package apply

import (
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Notes of several paragraphs: create writes them from read's markup,
// and the text operations edit each paragraph of a note by the id read
// shows, the second and later ones included.

// multiParagraphNotes writes a document create made from read's markup
// of a footnote of three paragraphs and an endnote of two, and returns
// its path.
func multiParagraphNotes(t *testing.T) string {
	t.Helper()
	mark := `<opaque data-ref="opaque:1" data-kind="note-mark"></opaque>`
	out, err := create.Build(`<p>Body text<sup data-note="footnote" data-note-id="1"><a>1</a></sup> and more<sup data-note="endnote" data-note-id="1"><a>i</a></sup>.</p>` +
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p data-style="FootnoteText">` + mark + ` First footnote paragraph.</p>` +
		`<p data-style="FootnoteText">Second footnote paragraph here.</p><p data-style="Quote">Third one, quoted.</p></div></aside>` +
		`<aside data-notes="endnote"><div data-note-body="endnote" data-note-id="1"><p data-style="EndnoteText">` + mark + ` Endnote opening.</p>` +
		`<p data-style="EndnoteText">Endnote second paragraph.</p></div></aside>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "notes.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// laterNoteTexts are the second and later paragraphs of each footnote
// and endnote, with their stored ids and texts, as values of their notes
// part.
func laterNoteTexts(path string) ([]laws.Value[string], error) {
	parts, err := laws.Parts(path)
	if err != nil {
		return nil, err
	}
	var out []laws.Value[string]
	for _, kind := range []string{"footnote", "endnote"} {
		part := "word/" + kind + "s.xml"
		b, ok := parts[part]
		if !ok {
			b, ok = parts["/"+part]
		}
		if !ok {
			continue
		}
		doc, err := tree.Parse(b)
		if err != nil {
			return nil, err
		}
		for n := doc.Root().FirstElement(); n != nil; n = model.NextElement(n) {
			if id, err := strconv.Atoi(model.AttrOr(n, "id")); err != nil || id <= 0 || !model.IsW(n, kind) {
				continue
			}
			first := model.ChildW(n, "p")
			for p := first; p != nil; p = model.NextElement(p) {
				id, ok := model.Attr(p, "paraId")
				text := model.ParagraphText(p, model.Current)
				if p == first || !model.IsW(p, "p") || !ok || text == "" {
					continue
				}
				out = append(out, laws.Value[string]{Target: laws.Target{Part: part, Addr: id}, V: text})
			}
		}
	}
	return out, nil
}

// noteUnits are the docx units, with the footnotes and endnotes parts
// divided into paragraphs too, so the untargeted law holds a note
// paragraph's edit to that paragraph's own bytes.
type noteUnits struct{}

// HasUnits reports the docx story parts and the notes parts.
func (noteUnits) HasUnits(doc *tree.Document) bool {
	r := doc.Root()
	return docxedit.Units().HasUnits(doc) || r != nil && model.IsW(r, "footnotes") || r != nil && model.IsW(r, "endnotes")
}

// IsUnit is the docx units' IsUnit.
func (noteUnits) IsUnit(e *tree.Node) bool { return docxedit.Units().IsUnit(e) }

// Describe is the docx units' Describe.
func (noteUnits) Describe(e *tree.Node) string { return docxedit.Units().Describe(e) }

// TestNoteLaterParagraphLaws runs text.replace's value laws (identity
// no-op, read after write, untargeted bytes unchanged, atomicity and
// sequencing) on the second and later paragraphs of a footnote and an
// endnote of several paragraphs, and the change-mode law of a
// replacement in each.
func TestNoteLaterParagraphLaws(t *testing.T) {
	in := multiParagraphNotes(t)
	vals, err := laterNoteTexts(in)
	if err != nil {
		t.Fatal(err)
	}
	if len(vals) != 3 {
		t.Fatalf("%d later note paragraphs, want 3: %+v", len(vals), vals)
	}
	s := textReplaceSuiteOn(laws.Direct, laterNoteTexts)
	s.Name = "text.replace note paragraph"
	s.Units = noteUnits{}
	var rep laws.Report
	s.Check(t, in, 1, &rep)
	if rep.Targets != 3 || rep.IdentityPlans != 1 || rep.InverseOK != 3 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("the laws did not exercise every later note paragraph: %s", rep)
	}
	t.Logf("%s", rep)
	for _, v := range vals {
		word := strings.Fields(v.V)[0]
		ops := `[{"op":"text.replace","at":"` + v.Target.Addr + `","select":"` + word + `","with":"Changed"}]`
		m := spanSuite("text.replace "+v.Target.Part+" "+v.Target.Addr, ops, laws.AcceptAuthored)
		// revision.reject's all is the body's and the headers' and
		// footers' revisions (docs/contract.md): the notes parts are
		// settled by the revision core directly.
		m.Settle = func(src, dst string, accept bool) error {
			return settleStories(src, dst, revise.Options{Accept: accept})
		}
		m.Check(t, in)
	}
}

// TestNoteLaterParagraphEdit: text.replace and text.insert on the second
// paragraph of a note change that paragraph only, in both modes, and
// read shows the change in the note's paragraph, after its first.
func TestNoteLaterParagraphEdit(t *testing.T) {
	src := multiParagraphNotes(t)
	vals, err := laterNoteTexts(src)
	if err != nil {
		t.Fatal(err)
	}
	if len(vals) != 3 {
		t.Fatalf("%d later note paragraphs, want 3: %+v", len(vals), vals)
	}
	second := vals[0].Target.Addr
	for _, mode := range []string{"direct", "track"} {
		path := laws.Private(t, src)
		ops := `[{"op":"text.replace","at":"` + second + `","select":"here","with":"there"},{"op":"text.insert","at":"` + second + `","position":"after","with":" Added."}]`
		if r := commit(t, path, opsText(t, path, mode, ops)); r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		got, err := laterNoteTexts(path)
		if err != nil {
			t.Fatal(err)
		}
		if len(got) != 3 || got[0].V != "Second footnote paragraph there. Added." || got[1].V != vals[1].V || got[2].V != vals[2].V {
			t.Errorf("%s: later note paragraphs read %+v", mode, got)
		}
		m := readMarkup(t, path)
		first := strings.Index(m, "First footnote paragraph.")
		at := strings.Index(m, `<p id="`+second+`"`)
		if first < 0 || at < first || !strings.Contains(m[at:], "Added.") {
			t.Errorf("%s: read does not show the edit in the note's second paragraph:\n%s", mode, m)
		}
		if mode == "track" && !strings.Contains(m[at:], `<ins data-revision=`) {
			t.Errorf("track: the edit is not an insertion:\n%s", m)
		}
	}
}
