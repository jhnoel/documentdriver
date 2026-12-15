package apply

import (
	"maps"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestInsertAcceptBytes: a tracked paragraph.insert followed by
// revision.accept leaves the bytes direct mode writes (modulo rsids,
// paraIds, textIds and w:id; R9): accepting the inserted paragraph mark
// leaves no empty w:rPr or w:pPr behind it.
func TestInsertAcceptBytes(t *testing.T) {
	src := multiParagraphNotes(t)
	ids, _ := paragraphElements(readMarkup(t, src))
	body := ids[0]
	insert := func(html string) ops.Spec {
		return &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{html}}}
	}
	for _, r := range []struct {
		name string
		spec ops.Spec
	}{
		{"a plain paragraph", insert(`<p>x</p>`)},
		{"a heading", insert(`<h1>Head</h1>`)},
		{"a styled paragraph", insert(`<p data-style="Quote">Quoted</p>`)},
		{"a paragraph with a note", insert(`<p>New` + noteRefHTML("footnote", "n1") + `</p>` + noteAside("footnote", [2]string{"n1", `<p>` + noteMark + ` x</p>`}))},
	} {
		if _, _, err := directTrackAccept(t, r.name, src, r.spec); err != nil {
			t.Errorf("%s: refused: %v", r.name, err)
		}
	}
}

// TestRejectRestoresMarkBytes: rejecting every revision of a tracked
// plan gives the input's story parts back (modulo rsids, paraIds,
// textIds and w:id): rejecting a deleted paragraph mark the plan wrote
// into a paragraph without properties leaves no empty w:rPr or w:pPr.
func TestRejectRestoresMarkBytes(t *testing.T) {
	notes := multiParagraphNotes(t)
	first, _ := paragraphElements(readMarkup(t, notes))
	src := filepath.Join(t.TempDir(), "three.docx")
	if err := applySpecs(t, notes, src, laws.Direct,
		&ops.InsertParagraph{At: ops.InsertAnchor(first[0]), Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p>Third</p>`}}},
		&ops.InsertParagraph{At: ops.InsertAnchor(first[0]), Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p data-style="Quote">Second</p>`}}}); err != nil {
		t.Fatal(err)
	}
	ids, els := paragraphElements(readMarkup(t, src))
	var styled string
	for _, id := range ids {
		if strings.Contains(els[id], `data-style="Quote">Second<`) {
			styled = id
		}
	}
	if styled == "" || styled == ids[len(ids)-1] {
		t.Fatalf("no styled paragraph before the last one in %v", els)
	}
	for _, r := range []struct {
		name string
		spec ops.Spec
	}{
		{"paragraph.delete without properties", &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(ids[0])}}},
		{"paragraph.delete of a styled paragraph", &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(styled)}}},
		{"paragraph.insert", &ops.InsertParagraph{At: ops.InsertAnchor(ids[0]), Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p>x</p>`}}}},
	} {
		dir := t.TempDir()
		track, rejected := filepath.Join(dir, "track.docx"), filepath.Join(dir, "rejected.docx")
		if err := applySpecs(t, src, track, laws.Track, r.spec); err != nil {
			t.Fatalf("%s: %v", r.name, err)
		}
		if err := settleFile(track, rejected, false); err != nil {
			t.Fatalf("%s: rejecting: %v", r.name, err)
		}
		in, out := storyParts(t, src), storyParts(t, rejected)
		for _, part := range slices.Sorted(maps.Keys(in)) {
			if out[part] != in[part] {
				t.Errorf("%s: %s differs after reject: %s", r.name, part, firstDifference(out[part], in[part]))
			}
		}
	}
}

// TestAcceptKeepsInputEmptyMarkProperties: an empty w:rPr (and the
// w:pPr holding it) the input already had in a paragraph mark is
// untargeted content: accepting a tracked edit elsewhere keeps it.
func TestAcceptKeepsInputEmptyMarkProperties(t *testing.T) {
	src := multiParagraphNotes(t)
	const empty = `<w:pPr><w:rPr></w:rPr></w:pPr>`
	doc := string(zipEntries(t, mustRead(t, src))["word/document.xml"])
	i := strings.Index(doc, "<w:body><w:p ")
	if i < 0 {
		t.Fatal("no first body paragraph")
	}
	j := i + strings.Index(doc[i:], ">") + 1
	withEmpty := withPart(t, src, t.TempDir(), "word/document.xml", doc[:j]+empty+doc[j:])
	ids, _ := paragraphElements(readMarkup(t, withEmpty))
	dir := t.TempDir()
	track, settled := filepath.Join(dir, "track.docx"), filepath.Join(dir, "settled.docx")
	if err := applySpecs(t, withEmpty, track, laws.Track, &ops.InsertParagraph{At: ops.InsertAnchor(ids[0]), Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p>x</p>`}}}); err != nil {
		t.Fatal(err)
	}
	for _, accept := range []bool{true, false} {
		if err := settleFile(track, settled, accept); err != nil {
			t.Fatal(err)
		}
		if got := storyParts(t, settled)["word/document.xml"]; strings.Count(got, empty) != 1 {
			t.Errorf("accept %v: the input's empty mark properties are not kept once:\n%s", accept, got)
		}
	}
}
