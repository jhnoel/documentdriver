package apply

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"math/rand/v2"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Operations on footnote and endnote paragraphs beyond the text ones:
// paragraph.format, revision.accept and revision.reject with all, and
// what changed reports for a note paragraph.

// noteParagraph is one paragraph of a regular footnote or endnote, with
// its notes part, stored id and node.
type noteParagraph struct {
	part, id string
	p        *tree.Node
}

// noteParagraphs lists every paragraph with a stored id of the regular
// notes (positive ids) of the document at path, footnotes then endnotes,
// each in document order.
func noteParagraphs(path string) ([]noteParagraph, error) {
	parts, err := laws.Parts(path)
	if err != nil {
		return nil, err
	}
	var out []noteParagraph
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
			n.Walk(func(p *tree.Node) bool {
				if model.IsW(p, "p") {
					if id, ok := model.Attr(p, "paraId"); ok {
						out = append(out, noteParagraph{part: part, id: strings.ToUpper(id), p: p})
					}
				}
				return true
			})
		}
	}
	return out, nil
}

// jcOf is paragraph p's stored alignment (w:pPr/w:jc), or "".
func jcOf(p *tree.Node) string {
	ppr := model.ChildW(p, "pPr")
	if ppr == nil {
		return ""
	}
	return model.AttrOr(model.ChildW(ppr, "jc"), "val")
}

// TestNoteParagraphFormat: paragraph.format centres every paragraph of a
// footnote and an endnote of several paragraphs, the first (holding the
// note mark) included, by the ids read shows, in both modes; a list of
// note paragraphs works too, and track mode records a w:pPrChange.
func TestNoteParagraphFormat(t *testing.T) {
	src := multiParagraphNotes(t)
	ps, err := noteParagraphs(src)
	if err != nil {
		t.Fatal(err)
	}
	if len(ps) != 5 {
		t.Fatalf("%d note paragraphs, want 5", len(ps))
	}
	for _, mode := range []string{"direct", "track"} {
		for _, list := range []bool{false, true} {
			path := laws.Private(t, src)
			var ops []string
			if list {
				var ids []string
				for _, p := range ps {
					ids = append(ids, `"`+p.id+`"`)
				}
				ops = append(ops, `{"op":"paragraph.format","at":[`+strings.Join(ids, ",")+`],"alignment":"center"}`)
			} else {
				for _, p := range ps {
					ops = append(ops, `{"op":"paragraph.format","at":"`+p.id+`","alignment":"center"}`)
				}
			}
			r := commit(t, path, opsText(t, path, mode, "["+strings.Join(ops, ",")+"]"))
			if r.Outcome != Committed {
				t.Fatalf("%s list=%v: %s %+v", mode, list, r.Outcome, r.Diagnostic)
			}
			got, err := noteParagraphs(path)
			if err != nil {
				t.Fatal(err)
			}
			for i, p := range got {
				if jcOf(p.p) != "center" {
					t.Errorf("%s list=%v: note paragraph %s jc %q", mode, list, p.id, jcOf(p.p))
				}
				change := model.ChildW(model.ChildW(p.p, "pPr"), "pPrChange") != nil
				if change != (mode == "track") {
					t.Errorf("%s list=%v: note paragraph %s pPrChange %v", mode, list, p.id, change)
				}
				if model.ParagraphText(p.p, model.Current) != model.ParagraphText(ps[i].p, model.Current) {
					t.Errorf("%s list=%v: note paragraph %s text changed", mode, list, p.id)
				}
			}
			m := readMarkup(t, path)
			for _, p := range ps {
				at := strings.Index(m, `<p id="`+p.id+`"`)
				if at < 0 || !strings.Contains(m[at:at+strings.Index(m[at:], ">")], "text-align:center") {
					t.Errorf("%s list=%v: read does not show %s centred:\n%s", mode, list, p.id, m)
				}
			}
		}
	}
}

// TestNoteParagraphChanged: an edit to one paragraph of a note reports
// that paragraph in changed, as read shows it inside the note, never the
// whole notes aside: text.replace on a later paragraph, paragraph.format
// on the first (holding the note mark), in both modes.
func TestNoteParagraphChanged(t *testing.T) {
	src := multiParagraphNotes(t)
	ps, err := noteParagraphs(src)
	if err != nil {
		t.Fatal(err)
	}
	first, second := ps[0].id, ps[1].id
	for _, mode := range []string{"direct", "track"} {
		path := laws.Private(t, src)
		ops := `[{"op":"text.replace","at":"` + second + `","select":"here","with":"there"},{"op":"paragraph.format","at":"` + first + `","alignment":"right"}]`
		r := commit(t, path, opsText(t, path, mode, ops))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		read := readMarkup(t, path)
		for _, id := range []string{first, second} {
			if !strings.Contains(strings.Join(r.Changed, " "), id) {
				t.Errorf("%s: %s not in changed %v", mode, id, r.Changed)
			}
			m := r.Markup[id]
			if !strings.HasPrefix(m, `<p id="`+id+`"`) || !strings.HasSuffix(m, "</p>") || strings.Count(m, "<p ") != 1 {
				t.Errorf("%s: changed markup of %s is not its paragraph:\n%s", mode, id, m)
			}
			if !strings.Contains(read, m) {
				t.Errorf("%s: changed markup of %s is not what read shows:\n%s\nread:\n%s", mode, id, m, read)
			}
		}
		if !strings.Contains(r.Markup[second], "there") || !strings.Contains(r.Markup[first], "text-align:right") {
			t.Errorf("%s: changed does not show the edits: %v", mode, r.Markup)
		}
	}
}

// noteRevisions counts the revision marks (insertions, deletions, moves
// and property change records) in the notes parts of the document at
// path.
func noteRevisions(t *testing.T, path string) int {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	n := 0
	for name, b := range parts {
		if !strings.HasSuffix(name, "footnotes.xml") && !strings.HasSuffix(name, "endnotes.xml") {
			continue
		}
		doc, err := tree.Parse(b)
		if err != nil {
			t.Fatal(err)
		}
		doc.Root().Walk(func(e *tree.Node) bool {
			for _, k := range []string{"ins", "del", "moveFrom", "moveTo", "pPrChange", "rPrChange"} {
				if model.IsW(e, k) {
					n++
				}
			}
			return true
		})
	}
	return n
}

// noteTexts are the current texts of the note paragraphs of the document
// at path, by id.
func noteTexts(t *testing.T, path string) map[string]string {
	t.Helper()
	ps, err := noteParagraphs(path)
	if err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	for _, p := range ps {
		out[p.id] = model.ParagraphText(p.p, model.Current) + "|" + jcOf(p.p)
	}
	return out
}

// TestNoteRevisionsSettleAll: revision.accept and revision.reject with
// all settle the revisions of the footnotes and endnotes too, as Word's
// Accept All and Reject All do: after a tracked text.insert and
// paragraph.format in notes, accept all leaves no revision in the notes
// parts and the notes read as the edits made them; reject all leaves none
// and the notes read as before the edits.
func TestNoteRevisionsSettleAll(t *testing.T) {
	src := multiParagraphNotes(t)
	ps, err := noteParagraphs(src)
	if err != nil {
		t.Fatal(err)
	}
	tracked := laws.Private(t, src)
	var ops []string
	for _, p := range ps {
		ops = append(ops, `{"op":"text.insert","at":"`+p.id+`","position":"after","with":" Added."}`,
			`{"op":"paragraph.format","at":"`+p.id+`","alignment":"center"}`)
	}
	plan := "[" + strings.Join(ops, ",") + "]"
	if r := commit(t, tracked, opsText(t, tracked, "track", plan)); r.Outcome != Committed {
		t.Fatalf("track: %s %+v", r.Outcome, r.Diagnostic)
	}
	if noteRevisions(t, tracked) == 0 {
		t.Fatal("the tracked edits wrote no revision in the notes")
	}
	direct := laws.Private(t, src)
	if r := commit(t, direct, opsText(t, direct, "direct", plan)); r.Outcome != Committed {
		t.Fatalf("direct: %s %+v", r.Outcome, r.Diagnostic)
	}
	for _, action := range []string{"accept", "reject"} {
		path := laws.Private(t, tracked)
		r := commit(t, path, opsText(t, path, "direct", `[{"op":"revision.`+action+`","all":true}]`))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", action, r.Outcome, r.Diagnostic)
		}
		if n := noteRevisions(t, path); n != 0 {
			t.Errorf("%s all left %d revisions in the notes", action, n)
		}
		want := noteTexts(t, src)
		if action == "accept" {
			want = noteTexts(t, direct)
		}
		got := noteTexts(t, path)
		for id, w := range want {
			if got[id] != w {
				t.Errorf("%s all: note paragraph %s reads %q, want %q", action, id, got[id], w)
			}
		}
	}
}

// noteAlignments are the alignments paragraph.format writes, as stored
// (w:jc), and the plan value of each.
var noteAlignments = map[string]string{"left": "left", "center": "center", "right": "right", "both": "justify"}

// noteFormatSuite is paragraph.format's value suite on note paragraphs:
// the stored alignment of every paragraph of the regular footnotes and
// endnotes ("" for none, written back by clearing it), set by its id.
func noteFormatSuite() *laws.Suite[string] {
	return storyFormatSuite("paragraph.format note alignment", noteParagraphs)
}

// storyFormatSuite is paragraph.format's alignment suite over the
// paragraphs list gives (each with its part, stored id and node).
func storyFormatSuite(name string, list func(path string) ([]noteParagraph, error)) *laws.Suite[string] {
	readJC := func(path string) ([]laws.Value[string], error) {
		ps, err := list(path)
		if err != nil {
			return nil, err
		}
		var out []laws.Value[string]
		for _, p := range ps {
			jc := jcOf(p.p)
			if _, ok := noteAlignments[jc]; ok || jc == "" {
				out = append(out, laws.Value[string]{Target: laws.Target{Part: p.part, Addr: p.id}, V: jc})
			}
		}
		return out, nil
	}
	return &laws.Suite[string]{
		Name: name,
		Read: readJC,
		Show: func(v string) string { return v },
		Set: func(t laws.Target, v string) laws.Op {
			if v == "" {
				return `{"op":"paragraph.format","at":"` + t.Addr + `","clear":["alignment"]}`
			}
			return `{"op":"paragraph.format","at":"` + t.Addr + `","alignment":"` + noteAlignments[v] + `"}`
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			vals := []string{"", "left", "center", "right", "both"}
			for {
				if v := vals[rng.IntN(len(vals))]; v != cur {
					return v
				}
			}
		},
		Apply: func(src, dst string, ops []laws.Op) error {
			var list []string
			for _, o := range ops {
				list = append(list, o.(string))
			}
			return applyInPlace(src, dst, laws.Direct, list)
		},
		Refused: isRefusal,
		Units:   noteUnits{},
		Owns: func(t laws.Target, e *tree.Node) bool {
			v, ok := model.Attr(e, "paraId")
			return model.IsW(e, "p") && ok && strings.EqualFold(v, t.Addr)
		},
		Fail: func() laws.Op {
			return `{"op":"paragraph.format","at":"0FFFFFF0","alignment":"center"}`
		},
	}
}

// TestNoteParagraphFormatLaws runs paragraph.format's value laws
// (identity no-op, read after write, untargeted bytes unchanged,
// atomicity, sequencing) on every paragraph of a footnote and an endnote
// of several paragraphs, and its change-mode law (direct equals track
// with the authored revisions accepted) on each of them.
func TestNoteParagraphFormatLaws(t *testing.T) {
	in := multiParagraphNotes(t)
	var rep laws.Report
	noteFormatSuite().Check(t, in, 1, &rep)
	if rep.Targets != 5 || rep.IdentityPlans != 1 || rep.InverseOK != 5 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("the laws did not exercise every note paragraph: %s", rep)
	}
	t.Logf("%s", rep)
	ps, err := noteParagraphs(in)
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range ps {
		op := `[{"op":"paragraph.format","at":"` + p.id + `","alignment":"right","space_after":6,"first_line_indent":-18}]`
		s := settleSuite("all", "accept")
		s.Name = "paragraph.format " + p.part + " " + p.id
		s.Class = laws.AcceptAuthored
		s.Apply = func(src, dst, mode string) error { return runPlan(src, dst, mode, op) }
		s.Check(t, in)
	}
}

// trackedNoteEdits writes a copy of the multi-paragraph notes document
// with tracked edits by another author in the second paragraph of its
// footnote only (an insertion, a deletion and a format change), and
// returns its path and that paragraph's id.
func trackedNoteEdits(t *testing.T) (string, string) {
	t.Helper()
	src := multiParagraphNotes(t)
	ps, err := noteParagraphs(src)
	if err != nil {
		t.Fatal(err)
	}
	second := ps[1].id
	path := laws.Private(t, src)
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	sum := sha256.Sum256(b)
	ops := `[{"op":"text.replace","at":"` + second + `","select":"here","with":"there"},{"op":"paragraph.format","at":"` + second + `","alignment":"center"}]`
	text := []byte(`{"base":"sha256:` + hex.EncodeToString(sum[:]) + `","author":"Reviewer","change_mode":"track","ops":` + ops + `}`)
	if r := commit(t, path, text); r.Outcome != Committed {
		t.Fatalf("track: %s %+v", r.Outcome, r.Diagnostic)
	}
	return path, second
}

// TestNoteSettleAllLaws runs revision.accept and revision.reject with
// all on a document whose only revisions are in one footnote paragraph:
// the change-mode law (track equals direct); settling again writes
// nothing; only the footnotes part changes, and in it only that
// paragraph (untargeted); a plan that fails after settling leaves the
// file unchanged (atomicity); and settling then editing another note
// paragraph in one plan equals the two plans in turn (sequencing).
func TestNoteSettleAllLaws(t *testing.T) {
	in, second := trackedNoteEdits(t)
	ps, err := noteParagraphs(in)
	if err != nil {
		t.Fatal(err)
	}
	third := ps[2].id
	for _, action := range []string{"accept", "reject"} {
		settleSuite("all", action).Check(t, in)
		dir := t.TempDir()
		once, twice := filepath.Join(dir, "once.docx"), filepath.Join(dir, "twice.docx")
		if err := settleFile(laws.Private(t, in), once, action == "accept"); err != nil {
			t.Fatal(err)
		}
		if n := noteRevisions(t, once); n != 0 {
			t.Errorf("%s all left %d revisions in the notes", action, n)
		}
		if err := settleFile(once, twice, action == "accept"); err != nil {
			t.Fatal(err)
		}
		if err := laws.SameParts(once, twice, ""); err != nil {
			t.Errorf("%s all again wrote changes: %v", action, err)
		}
		if err := laws.Kept(in, once, "word/footnotes.xml", noteUnits{}, func(e *tree.Node) bool {
			v, ok := model.Attr(e, "paraId")
			return model.IsW(e, "p") && ok && strings.EqualFold(v, second)
		}); err != nil {
			t.Errorf("%s all: untargeted footnote content changed: %v", action, err)
		}
		if err := laws.SameParts(in, once, "word/footnotes.xml"); err != nil {
			t.Errorf("%s all: a part other than the footnotes changed: %v", action, err)
		}
		settle := `{"op":"revision.` + action + `","all":true}`
		edit := `{"op":"text.replace","at":"` + third + `","select":"quoted","with":"cited"}`
		path := laws.Private(t, in)
		before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		if err := applyInPlace(path, path, laws.Direct, []string{settle, `{"op":"paragraph.format","at":"0FFFFFF0","alignment":"center"}`}); !isRefusal(err) {
			t.Errorf("%s all then a failing op: %v, want a refusal", action, err)
		}
		if after, err := os.ReadFile(path); err != nil || !bytes.Equal(before, after) { //nolint:gosec // G304: the test's own copy
			t.Errorf("%s all then a failing op changed the file (%v)", action, err)
		}
		joint, split := filepath.Join(dir, "joint.docx"), filepath.Join(dir, "split.docx")
		if err := applyInPlace(in, joint, laws.Direct, []string{settle, edit}); err != nil {
			t.Fatal(err)
		}
		if err := applyInPlace(in, split, laws.Direct, []string{settle}); err != nil {
			t.Fatal(err)
		}
		if err := applyInPlace(split, split, laws.Direct, []string{edit}); err != nil {
			t.Fatal(err)
		}
		if err := laws.SameParts(joint, split, ""); err != nil {
			t.Errorf("%s all then an edit: one plan differs from two: %v", action, err)
		}
	}
}
