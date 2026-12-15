package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Revision ids are unique across the package (hunt 4, finding 1): one
// track plan over the body, footnotes and endnotes numbers its revisions
// from one counter, and revision:n resolves the revision read shows with
// that id, in a note too; an id several revisions share is refused.

// revisionLocals are the revision elements whose w:id is a revision id
// (move range markers left out).
var revisionLocals = []string{
	"ins", "del", "cellIns", "cellDel", "cellMerge", "moveFrom", "moveTo", "rPrChange",
	"pPrChange", "tblPrChange", "trPrChange", "tcPrChange", "sectPrChange", "tblGridChange",
	"numberingChange", "tblPrExChange",
}

// revisionIDsByPart returns the revision ids of the document, footnotes
// and endnotes parts of the docx at path, each part's in document order.
func revisionIDsByPart(t *testing.T, path string) map[string][]string {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	out := map[string][]string{}
	for _, name := range []string{"word/document.xml", "word/footnotes.xml", "word/endnotes.xml"} {
		b, ok := parts[name]
		if !ok {
			b, ok = parts["/"+name]
		}
		if !ok {
			continue
		}
		doc, err := tree.Parse(b)
		if err != nil {
			t.Fatal(err)
		}
		doc.Node().Walk(func(n *tree.Node) bool {
			if model.IsElement(n) && slices.ContainsFunc(revisionLocals, func(l string) bool { return model.IsW(n, l) }) {
				out[name] = append(out[name], model.AttrOr(n, "id"))
			}
			return true
		})
	}
	return out
}

// notesTrackDoc returns a document with two footnotes and an endnote
// (create from the hunt's n1.html) after a track plan that revises the
// body, a footnote twice around a paragraph.format of the body and that
// footnote, and the endnote.
func notesTrackDoc(t *testing.T) string {
	t.Helper()
	out, err := create.Build(`<p>Alpha<footnote>first note <b>bold</b></footnote> beta<endnote>end one</endnote> gamma.</p>` +
		`<p>Second<footnote>two</footnote></p>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "n1.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	ids := map[string]string{}
	for _, m := range findIn(t, path, "", "markup") {
		switch {
		case m.story == "" && strings.HasPrefix(m.text, "Alpha"):
			ids["body"] = m.id
		case m.story == "footnote" && strings.Contains(m.text, "first note"):
			ids["foot"] = m.id
		case m.story == "endnote":
			ids["end"] = m.id
		}
	}
	if len(ids) != 3 {
		t.Fatalf("paragraph ids %v", ids)
	}
	at := func(k string) ops.ParagraphAddress { return ops.ParagraphAddress(ids[k]) }
	r := commit(t, path, planOf(t, path, "track",
		&ops.ReplaceText{At: at("foot"), Select: "first", With: "FIRST"},
		&ops.FormatParagraph{At: ops.ParagraphTargets{Items: []ops.ParagraphAddress{at("body"), at("foot")}, List: true}, Alignment: new("center")},
		&ops.ReplaceText{At: at("end"), Select: "end", With: "END"},
		&ops.ReplaceText{At: at("foot"), Select: "bold", With: "BOLD"},
	))
	if r.Outcome != Committed {
		t.Fatalf("track plan: %s %+v", r.Outcome, r.Diagnostic)
	}
	return path
}

// TestRevisionIDsUniqueAcrossParts: every revision the track plan wrote,
// in the body, the footnotes and the endnotes, has an id no other
// revision of the package has; so has one a later plan writes in the
// body alone, above the notes' existing ids.
func TestRevisionIDsUniqueAcrossParts(t *testing.T) {
	path := notesTrackDoc(t)
	second := ""
	for _, m := range findIn(t, path, "Second", "markup") {
		if m.story == "" {
			second = m.id
		}
	}
	if r := commit(t, path, planOf(t, path, "track",
		&ops.ReplaceText{At: ops.ParagraphAddress(second), Select: "Second", With: "SECOND"})); r.Outcome != Committed {
		t.Fatalf("body plan: %s %+v", r.Outcome, r.Diagnostic)
	}
	seen := map[string]string{}
	n := 0
	for part, ids := range revisionIDsByPart(t, path) {
		for _, id := range ids {
			n++
			if other, ok := seen[id]; ok {
				t.Errorf("revision id %s is in %s and %s", id, other, part)
			}
			seen[id] = part
		}
	}
	if n < 10 {
		t.Errorf("%d revisions, want at least 10: %v", n, revisionIDsByPart(t, path))
	}
}

// dataRevision matches a revision id the markup shows.
var dataRevision = regexp.MustCompile(`data-revision="([^"]+)"`)

// TestRevisionAddressInNotesAllParts: read --kind revisions lists every revision
// id the markup shows, the notes' included, each once, and accepting one
// of them by its address settles that revision alone: its id is gone,
// every other id is still in the package.
func TestRevisionAddressInNotesAllParts(t *testing.T) {
	src := notesTrackDoc(t)
	opt := read.Options{Equation: math.OMMLToLaTeX}
	doc, err := read.Read(mustRead(t, src), "document", "", opt)
	if err != nil {
		t.Fatal(err)
	}
	markup, _ := doc.Value["markup"].(string)
	list, err := read.Read(mustRead(t, src), "revisions", "", opt)
	if err != nil {
		t.Fatal(err)
	}
	listed := map[string]int{}
	for _, e := range list.Value["revisions"].([]any) {
		listed[strings.TrimPrefix(e.(read.Object)["id"].(string), "revision:")]++
	}
	shown := dataRevision.FindAllStringSubmatch(markup, -1)
	if len(shown) == 0 {
		t.Fatal("the markup shows no revision")
	}
	for _, m := range shown {
		if listed[m[1]] != 1 {
			t.Errorf("markup shows data-revision %s; the listing has it %d times", m[1], listed[m[1]])
		}
	}
	before := revisionIDsByPart(t, src)
	for id := range listed {
		path := laws.Private(t, src)
		r := commit(t, path, planOf(t, path, "direct", settle(id, "accept")))
		if r.Outcome != Committed {
			t.Errorf("accept revision:%s: %s %+v", id, r.Outcome, r.Diagnostic)
			continue
		}
		after := revisionIDsByPart(t, path)
		for part, ids := range before {
			for _, v := range ids {
				if has := slices.Contains(after[part], v); has == (v == id) {
					t.Errorf("accept revision:%s: revision %s of %s present %v afterwards", id, v, part, has)
				}
			}
		}
	}
}

// TestRevisionAddressDuplicateRefused: when the input already gives a
// body revision and a footnote revision the same id, revision:n names
// neither: it is refused with unreadable_target at the operation and
// nothing is written; a unique id beside it still settles.
func TestRevisionAddressDuplicateRefused(t *testing.T) {
	src := notesTrackDoc(t)
	ids := revisionIDsByPart(t, src)
	body, foot := ids["word/document.xml"], ids["word/footnotes.xml"]
	if len(body) == 0 || len(foot) == 0 {
		t.Fatalf("revisions %v", ids)
	}
	parts, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	notes := strings.Replace(string(parts["/word/footnotes.xml"]), `w:id="`+foot[0]+`"`, `w:id="`+body[0]+`"`, 1)
	dup := withPart(t, src, t.TempDir(), "word/footnotes.xml", notes)
	before := mustRead(t, dup)
	r, err := runText(dup, planOf(t, dup, "direct", settle(body[0], "accept")), Options{})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome != Rejected || r.Diagnostic.Code != "unreadable_target" || r.Diagnostic.Path != "ops[0].at" ||
		!strings.Contains(r.Diagnostic.Message, "revision:"+body[0]) {
		t.Errorf("shared id: %s %+v", r.Outcome, r.Diagnostic)
	}
	if string(mustRead(t, dup)) != string(before) {
		t.Error("a refused plan wrote the document")
	}
	if c := commit(t, dup, planOf(t, dup, "direct", settle(foot[1], "accept"))); c.Outcome != Committed {
		t.Errorf("unique id beside it: %s %+v", c.Outcome, c.Diagnostic)
	}
}
