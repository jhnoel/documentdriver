package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// An address names one thing (docs/contract.md, section 6). A
// `revision:N` names the revision read --kind revisions lists with id N
// (the body's, then the headers' and footers'); when the list holds two
// or more with that id, the address is ambiguous and revision.accept,
// revision.reject and revision.convert_to_formatting all refuse it
// (`ambiguous` at ops[n].at) rather than settling one or every match.

// revisionActions are the three revision operations by name.
var revisionActions = []string{"accept", "reject", "convert_to_formatting"}

// atRevision is the plan of the revision operation action at revision:id.
func atRevision(action, id string) string {
	return `[{"op":"revision.` + action + `","at":"revision:` + id + `"}]`
}

// insertion is a tracked insertion of text by X with w:id id.
func insertion(id, text string) string {
	return `<w:ins w:id="` + id + `" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t>` + text + `</w:t></w:r></w:ins>`
}

// dupRevisionDoc writes a document of three paragraphs whose first two
// each end in an insertion with id 5 (alpha, beta) and whose third ends
// in one with id 6 (gamma).
func dupRevisionDoc(t *testing.T) string {
	t.Helper()
	para := func(id, text string) string {
		return `<w:p><w:r><w:t xml:space="preserve">Text </w:t></w:r>` + insertion(id, text) + `</w:p>`
	}
	return writeDocx(t, para("5", "alpha")+para("5", "beta")+para("6", "gamma"))
}

// wantAmbiguous fails unless err is the ambiguous refusal at ops[0].at
// and dst holds src's bytes.
func wantAmbiguous(t *testing.T, err error, src, dst string) {
	t.Helper()
	var r refusal
	if !errors.As(err, &r) {
		t.Errorf("got %v, want an ambiguous refusal", err)
		return
	}
	if r.d.Code != "ambiguous" || r.d.Path != "ops[0].at" {
		t.Errorf("refused %s at %s (%s), want ambiguous at ops[0].at", r.d.Code, r.d.Path, r.d.Message)
	}
	if err := laws.SameParts(src, dst, ""); err != nil {
		t.Errorf("a refused plan changed the document: %v", err)
	}
}

// TestDuplicateRevisionIDsInOneStory: revision:5, which the body holds
// twice, is refused by all three operations in both modes; revision:6
// settles or converts gamma alone; a paragraph list still reaches the
// first id-5 revision alone.
func TestDuplicateRevisionIDsInOneStory(t *testing.T) {
	in := dupRevisionDoc(t)
	for _, action := range revisionActions {
		for _, mode := range []string{laws.Direct, laws.Track} {
			out := filepath.Join(t.TempDir(), "out.docx")
			wantAmbiguous(t, runPlan(laws.Private(t, in), out, mode, atRevision(action, "5")), in, out)

			out = filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(laws.Private(t, in), out, mode, atRevision(action, "6")); err != nil {
				t.Fatalf("%s %s revision:6: %v", mode, action, err)
			}
			x := mainXML(t, out)
			if n := strings.Count(x, `<w:ins w:id="5"`); n != 2 {
				t.Errorf("%s %s revision:6 left %d of the two id-5 insertions", mode, action, n)
			}
			if strings.Contains(x, `<w:ins w:id="6"`) {
				t.Errorf("%s %s revision:6 left gamma's insertion", mode, action)
			}
			if want := action != "reject"; strings.Contains(x, "gamma") != want {
				t.Errorf("%s %s revision:6: gamma present %v, want %v", mode, action, !want, want)
			}
		}
	}
	first := bodyParagraphIDs(t, in)[0]
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(laws.Private(t, in), out, laws.Direct, `[{"op":"revision.accept","at":["`+first+`"]}]`); err != nil {
		t.Fatal(err)
	}
	if n := strings.Count(mainXML(t, out), `<w:ins w:id="5"`); n != 1 {
		t.Errorf("accepting the first paragraph's revisions left %d id-5 insertions, want 1", n)
	}
}

// TestDuplicateRevisionIDsBodyAndHeader: an id the body and a header
// both hold is listed twice by read, so revision:5 is ambiguous across
// the stories too; accept used to settle the body's and convert both.
func TestDuplicateRevisionIDsBodyAndHeader(t *testing.T) {
	in, _, _ := revisionIDsDoc(t, true, "5")
	for _, action := range revisionActions {
		out := filepath.Join(t.TempDir(), "out.docx")
		wantAmbiguous(t, runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, "5")), in, out)
	}
}

// TestDuplicateRevisionIDsBodyAndNote: a footnote revision has no
// revision:N address (read lists the body's, headers' and footers'), so
// an id the body and a footnote both hold names the body's revision
// alone: each operation settles or converts it and leaves the
// footnote's insertion as it was.
func TestDuplicateRevisionIDsBodyAndNote(t *testing.T) {
	src := multiParagraphNotes(t)
	entries := zipEntries(t, mustRead(t, src))
	notes := mustReplace(t, string(entries["word/footnotes.xml"]), `<w:t>Second footnote paragraph here.</w:t></w:r>`,
		`<w:t>Second footnote paragraph here.</w:t></w:r>`+insertion("5", " Noted."))
	in := withPart(t, src, t.TempDir(), "word/footnotes.xml", notes)
	doc := mustReplace(t, string(zipEntries(t, mustRead(t, in))["word/document.xml"]), `<w:t>Body text</w:t></w:r>`,
		`<w:t>Body text</w:t></w:r>`+insertion("5", " Added"))
	in = withPart(t, in, t.TempDir(), "word/document.xml", doc)
	for _, action := range revisionActions {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, "5")); err != nil {
			t.Fatalf("%s revision:5: %v", action, err)
		}
		if strings.Contains(mainXML(t, out), `<w:ins w:id="5"`) {
			t.Errorf("%s revision:5 left the body's insertion", action)
		}
		if got := string(zipEntries(t, mustRead(t, out))["word/footnotes.xml"]); got != notes {
			t.Errorf("%s revision:5 changed the footnotes", action)
		}
	}
}

// TestDuplicateRevisionIDsCorpus (DOCX_CORPUS): the two corpus documents
// whose body holds one revision id on two or more revisions
// (UnknownStyleInRedline: two pPrChange with id 0;
// tdf157011_ins_del_empty_cols: ids 0 and 1 on many) refuse revision:0
// in all three operations.
func TestDuplicateRevisionIDsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	for _, name := range []string{"ooxmlexport/UnknownStyleInRedline.docx", "ooxmlexport/tdf157011_ins_del_empty_cols.docx"} {
		in := filepath.Join(dir, name)
		for _, action := range revisionActions {
			out := filepath.Join(t.TempDir(), "out.docx")
			wantAmbiguous(t, runPlan(in, out, laws.Direct, atRevision(action, "0")), in, out)
		}
	}
}

// TestRevisionIDOnAnUnlistedRecord: a table property change read does
// not list (it lies outside every paragraph) shares id 7 with a listed
// insertion; revision:7 names the insertion alone, so each operation
// settles or converts it and leaves the table's record, as accept and
// reject did; convert used to accept the record too.
func TestRevisionIDOnAnUnlistedRecord(t *testing.T) {
	const record = `<w:tblPrChange w:id="7" w:author="X" w:date="2020-01-01T00:00:00Z"><w:tblPr/></w:tblPrChange>`
	in := writeDocx(t, `<w:p><w:r><w:t xml:space="preserve">Text </w:t></w:r>`+insertion("7", "alpha")+`</w:p>`+
		`<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>`+record+`</w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>`+
		`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>`)
	for _, action := range revisionActions {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, "7")); err != nil {
			t.Fatalf("%s revision:7: %v", action, err)
		}
		x := mainXML(t, out)
		if strings.Contains(x, `<w:ins w:id="7"`) {
			t.Errorf("%s revision:7 left the insertion", action)
		}
		if !strings.Contains(x, record) {
			t.Errorf("%s revision:7 changed the table's property record", action)
		}
	}
}
