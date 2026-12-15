package apply

import (
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Ruling B32: revision.convert_to_formatting's all (and all with author)
// covers the footnotes and endnotes as revision.accept and reject do,
// and a note paragraph whose revisions an operation settles or converts
// is listed in changed.

// revisionOps are the three revision operations with all, by name.
var revisionOps = map[string]string{
	"accept":  `[{"op":"revision.accept","all":true}]`,
	"reject":  `[{"op":"revision.reject","all":true}]`,
	"convert": `[{"op":"revision.convert_to_formatting","all":true}]`,
}

// trackAs commits opsJSON on path in track mode as author.
func trackAs(t *testing.T, path, author, opsJSON string) {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	sum := sha256.Sum256(b)
	text := []byte(`{"base":"sha256:` + hex.EncodeToString(sum[:]) + `","author":"` + author + `","change_mode":"track","ops":` + opsJSON + `}`)
	if r := commit(t, path, text); r.Outcome != Committed {
		t.Fatalf("track as %s: %s %+v", author, r.Outcome, r.Diagnostic)
	}
}

// storyRevisionAuthors counts the revision marks of every part under
// word/ of the document at path whose name ends in suffix (all of them
// for ""), by author.
func storyRevisionAuthors(t *testing.T, path, suffix string) map[string]int {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	out := map[string]int{}
	for name, b := range parts {
		if !strings.HasSuffix(name, ".xml") || !strings.Contains(name, "word/") || !strings.HasSuffix(name, suffix) {
			continue
		}
		doc, err := tree.Parse(b)
		if err != nil || doc.Root() == nil {
			continue
		}
		doc.Root().Walk(func(e *tree.Node) bool {
			if model.IsElement(e) && model.IsW(e, e.Local()) && revisionMark[e.Local()] {
				out[model.AttrOr(e, "author")]++
			}
			return true
		})
	}
	return out
}

// revisionMark are the local names of WordprocessingML revision marks.
var revisionMark = map[string]bool{
	"ins": true, "del": true, "moveFrom": true, "moveTo": true, "rPrChange": true, "pPrChange": true,
	"sectPrChange": true, "tblPrChange": true, "trPrChange": true, "tcPrChange": true, "tblGridChange": true,
	"numberingChange": true, "cellIns": true, "cellDel": true, "cellMerge": true,
}

// total sums a count by author.
func total(m map[string]int) int {
	n := 0
	for _, v := range m {
		n += v
	}
	return n
}

// TestNoteRevisionsChangedAndParts (B32): on a document whose only
// revisions are in one footnote paragraph, accept, reject and convert
// with all each write the footnotes part, list that paragraph's address
// in changed with its markup as read shows it, leave no revision in the
// notes, and agree with read (resultMismatches); in both modes.
func TestNoteRevisionsChangedAndParts(t *testing.T) {
	in, second := trackedNoteEdits(t)
	if n := total(storyRevisionAuthors(t, in, "document.xml")); n != 0 {
		t.Fatalf("the body holds %d revisions", n)
	}
	for _, action := range slices.Sorted(maps.Keys(revisionOps)) {
		for _, mode := range []string{"direct", "track"} {
			path := laws.Private(t, in)
			full, _, bad := changedOf(t, path, mode, revisionOps[action])
			for _, b := range bad {
				t.Errorf("%s %s: %s", mode, action, b)
			}
			if got := entryKeys(full); !slices.Contains(got, second+"+html") {
				t.Errorf("%s %s: changed %v leaves out the note paragraph %s", mode, action, got, second)
			}
			r := commit(t, path, opsText(t, path, mode, revisionOps[action]))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", mode, action, r.Outcome, r.Diagnostic)
			}
			if !slices.ContainsFunc(r.Parts, func(p string) bool { return strings.HasSuffix(p, "word/footnotes.xml") }) {
				t.Errorf("%s %s: parts %v leave out the footnotes", mode, action, r.Parts)
			}
			if n := noteRevisions(t, path); n != 0 {
				t.Errorf("%s %s all left %d revisions in the notes", mode, action, n)
			}
		}
	}
}

// TestNoteConvertThenAccept (B32): converting everything leaves nothing
// for revision.accept all to settle, so it writes nothing.
func TestNoteConvertThenAccept(t *testing.T) {
	in, _ := trackedNoteEdits(t)
	dir := t.TempDir()
	once, twice := filepath.Join(dir, "once.docx"), filepath.Join(dir, "twice.docx")
	if err := runPlan(in, once, laws.Direct, revisionOps["convert"]); err != nil {
		t.Fatal(err)
	}
	if err := runPlan(once, twice, laws.Direct, revisionOps["accept"]); err != nil {
		t.Fatal(err)
	}
	if err := laws.SameParts(once, twice, ""); err != nil {
		t.Errorf("accept all after convert all wrote changes: %v", err)
	}
}

// TestNoteConvertAuthor (B32): convert with all and an author converts
// that author's revisions in a note and leaves another author's in the
// same note paragraph.
func TestNoteConvertAuthor(t *testing.T) {
	in, second := trackedNoteEdits(t)
	trackAs(t, in, "Other", `[{"op":"text.insert","at":"`+second+`","position":"after","with":" More."}]`)
	before := storyRevisionAuthors(t, in, "footnotes.xml")
	if before["Reviewer"] == 0 || before["Other"] == 0 {
		t.Fatalf("the note does not hold both authors' revisions: %v", before)
	}
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(in, out, laws.Direct, `[{"op":"revision.convert_to_formatting","all":true,"author":"Reviewer"}]`); err != nil {
		t.Fatal(err)
	}
	after := storyRevisionAuthors(t, out, "footnotes.xml")
	if after["Reviewer"] != 0 {
		t.Errorf("Reviewer's note revisions left: %v", after)
	}
	if after["Other"] != before["Other"] {
		t.Errorf("Other's note revisions changed from %d to %d", before["Other"], after["Other"])
	}
}

// TestNoteConvertNoNoteRevisions (B32): converting everything in a
// document whose revisions are all in the body leaves the bytes of its
// notes parts unchanged.
func TestNoteConvertNoNoteRevisions(t *testing.T) {
	src := multiParagraphNotes(t)
	in := laws.Private(t, src)
	trackAs(t, in, "Reviewer", `[{"op":"text.replace","at":"`+bodyParagraphIDs(t, in)[0]+`","select":"Body","with":"Main"}]`)
	if total(storyRevisionAuthors(t, in, "document.xml")) == 0 || noteRevisions(t, in) != 0 {
		t.Fatal("the input does not hold revisions in the body only")
	}
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(in, out, laws.Direct, revisionOps["convert"]); err != nil {
		t.Fatal(err)
	}
	a, b := partXML(t, in, "word/footnotes.xml")+partXML(t, in, "word/endnotes.xml"), partXML(t, out, "word/footnotes.xml")+partXML(t, out, "word/endnotes.xml")
	if a != b {
		t.Error("convert all changed a notes part of a document with no note revisions")
	}
	if total(storyRevisionAuthors(t, out, "document.xml")) != 0 {
		t.Error("convert all left a revision in the body")
	}
}

// TestConvertNotesCorpus (B32, DOCX_CORPUS): on tdf141660 and tdf121784,
// whose notes hold revisions, convert all leaves no revision in any
// story.
func TestConvertNotesCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	for _, name := range []string{"ooxmlexport/tdf141660.docx", "ooxmlexport/tdf121784.docx"} {
		in := filepath.Join(dir, name)
		if noteRevisions(t, in) == 0 {
			t.Fatalf("%s: no revision in its notes", name)
		}
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(in, out, laws.Direct, revisionOps["convert"]); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		if left := storyRevisionAuthors(t, out, ""); total(left) != 0 {
			t.Errorf("%s: convert all left revisions %v", name, left)
		}
	}
}

// firstMark returns the first w:<name> revision mark of the footnotes of
// the document at path.
func firstMark(t *testing.T, path, name string) *tree.Node {
	t.Helper()
	doc, err := tree.ParseString(partXML(t, path, "word/footnotes.xml"))
	if err != nil || doc.Root() == nil {
		t.Fatalf("footnotes: %v", err)
	}
	var found *tree.Node
	doc.Root().Walk(func(e *tree.Node) bool {
		if found == nil && model.IsW(e, name) {
			found = e
		}
		return found == nil
	})
	if found == nil {
		t.Fatalf("no w:%s in the footnotes", name)
	}
	return found
}

// TestNoteConvertByAddress (B32; T37 row X7, ruling B39): a revision
// address names a revision of any story read shows, so converting
// revision:N where only a shown footnote holds a revision with id N
// converts it: for its tracked deletion, changed is the note paragraph,
// parts the footnotes part, and no revision with that id is left.
func TestNoteConvertByAddress(t *testing.T) {
	in, second := trackedNoteEdits(t)
	// marks lists the ids of the footnotes' revision marks at path.
	marks := func(path string) []string {
		doc, err := tree.ParseString(partXML(t, path, "word/footnotes.xml"))
		if err != nil || doc.Root() == nil {
			t.Fatalf("footnotes: %v", err)
		}
		var ids []string
		doc.Root().Walk(func(e *tree.Node) bool {
			if model.IsElement(e) && model.IsW(e, e.Local()) && revisionMark[e.Local()] {
				ids = append(ids, model.AttrOr(e, "id"))
			}
			return true
		})
		return ids
	}
	ids := marks(in)
	// The tracked deletion read shows (the paragraph-format change, a
	// w:pPrChange, changes nothing read shows).
	id := model.AttrOr(firstMark(t, in, "del"), "id")
	if id == "" || !slices.Contains(ids, id) {
		t.Fatalf("the footnotes' w:del has no id among the marks %v", ids)
	}
	ops := `[{"op":"revision.convert_to_formatting","at":"revision:` + id + `"}]`
	path := laws.Private(t, in)
	if got := changedIDsOf(t, path, laws.Direct, ops); !slices.Equal(got, []string{second}) {
		t.Errorf("converting the note's revision:%s: changed %v, want [%s]", id, got, second)
	}
	r := commit(t, path, opsText(t, path, laws.Direct, ops))
	if r.Outcome != Committed {
		t.Fatalf("converting the note's revision:%s: %s %+v", id, r.Outcome, r.Diagnostic)
	}
	if !slices.Equal(r.Parts, []string{"/word/footnotes.xml"}) {
		t.Errorf("converting the note's revision:%s: parts %v, want [/word/footnotes.xml]", id, r.Parts)
	}
	if left := marks(path); slices.Contains(left, id) || len(left) != len(ids)-1 {
		t.Errorf("converting the note's revision:%s left the marks %v of %v", id, left, ids)
	}
}
