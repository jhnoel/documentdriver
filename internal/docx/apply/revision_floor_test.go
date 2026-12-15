package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Ruling B56 (T54): a revision id a plan writes is above every revision
// id and every revision range marker id (w:moveFromRangeStart/End,
// w:moveToRangeStart/End and the w:customXml…Range revision markers) of
// every story, not only of the story the operation edits. Bookmark ids
// do not raise the floor.

// floorMarkerDate is the w:date of the markers floorDoc writes.
const floorMarkerDate = `w:author="X" w:date="2020-01-01T00:00:00Z"`

// floorDoc writes a document create made with a header ("Head one"), a
// body paragraph "Body text here." followed by a tracked insertion by X
// with id 5, and a footnote ("Note text."), puts header (when not "")
// before the header's run and footnote (when not "") before the
// footnote's text run, and returns its path and the body paragraph's
// address.
func floorDoc(t *testing.T, header, footnote string) (path, body string) {
	t.Helper()
	b, err := create.Build(`<section data-section="1"><header><p>Head one</p></header><p>Body text here.<footnote>Note text.</footnote></p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	path = filepath.Join(t.TempDir(), "floor.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, b)
	doc := mustReplace(t, string(entries["word/document.xml"]),
		`<w:r><w:t>Body text here.</w:t></w:r>`,
		`<w:r><w:t>Body text here.</w:t></w:r><w:ins w:id="5" `+floorMarkerDate+`><w:r><w:t> More.</w:t></w:r></w:ins>`)
	path = withPart(t, path, t.TempDir(), "word/document.xml", doc)
	if header != "" {
		hdr := mustReplace(t, string(entries["word/header1.xml"]), `<w:r><w:t>Head one</w:t></w:r>`,
			header+`<w:r><w:t>Head one</w:t></w:r>`)
		path = withPart(t, path, t.TempDir(), "word/header1.xml", hdr)
	}
	if footnote != "" {
		fn := mustReplace(t, string(entries["word/footnotes.xml"]), `<w:r><w:t>Note text.</w:t></w:r>`,
			footnote+`<w:r><w:t>Note text.</w:t></w:r>`)
		path = withPart(t, path, t.TempDir(), "word/footnotes.xml", fn)
	}
	return path, bodyParagraphIDs(t, path)[0]
}

// TestRevisionIDFloorMarkers (B56 rows): a tracked text.replace in the
// body (a deletion and an insertion) takes its ids above the range
// markers of the other stories; with no markers, or markers whose id is
// not a number, or a bookmark, the ids are what they were before B56
// (above the body's 5).
func TestRevisionIDFloorMarkers(t *testing.T) {
	moveFrom := `<w:moveFromRangeStart w:id="40" ` + floorMarkerDate + ` w:name="move1"/><w:moveFromRangeEnd w:id="40"/>`
	for _, c := range []struct {
		name, header, footnote string
		want                   []string
	}{
		// B56 row 1: a move range marker 40 in a header.
		{name: "header move range", header: moveFrom, want: []string{"41", "42"}},
		// B56 row 2: the same marker in a footnote.
		{name: "footnote move range", footnote: `<w:moveToRangeStart w:id="40" ` + floorMarkerDate + ` w:name="move1"/><w:moveToRangeEnd w:id="40"/>`, want: []string{"41", "42"}},
		// A range end alone counts.
		{name: "header range end", header: `<w:moveToRangeEnd w:id="40"/>`, want: []string{"41", "42"}},
		// The customXml revision range markers are on the list too.
		{name: "header customXml insertion range", header: `<w:customXmlInsRangeStart w:id="40" ` + floorMarkerDate + `/><w:customXmlInsRangeEnd w:id="40"/>`, want: []string{"41", "42"}},
		{name: "footnote customXml move range end", footnote: `<w:customXmlMoveToRangeEnd w:id="40"/>`, want: []string{"41", "42"}},
		// B56 row 3: no markers anywhere: as before, above the body's 5.
		{name: "no markers", want: []string{"6", "7"}},
		// B56 row 4: a marker id that is not a number is ignored.
		{name: "non-numeric marker", header: `<w:moveFromRangeStart w:id="x40" ` + floorMarkerDate + ` w:name="move1"/><w:moveFromRangeEnd w:id="x40"/>`, want: []string{"6", "7"}},
		// Bookmark ids are not part of the floor (B56).
		{name: "bookmark", header: `<w:bookmarkStart w:id="40" w:name="b"/><w:bookmarkEnd w:id="40"/>`, want: []string{"6", "7"}},
		// A comment range marker is not a revision marker.
		{name: "comment range", header: `<w:commentRangeStart w:id="40"/><w:commentRangeEnd w:id="40"/>`, want: []string{"6", "7"}},
	} {
		t.Run(c.name, func(t *testing.T) {
			in, body := floorDoc(t, c.header, c.footnote)
			out := filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(in, out, laws.Track, `[{"op":"text.replace","at":"`+body+`","select":"Body","with":"Main"}]`); err != nil {
				t.Fatal(err)
			}
			if got := authoredIDs(storyRevisions(t, out), "word/document.xml"); !slices.Equal(got, c.want) {
				t.Errorf("new body revision ids %v, want %v", got, c.want)
			}
		})
	}
}

// TestRevisionIDFloorDeterministic (B56 row 5): the same plan on the same
// document with a header marker gives byte-identical output twice.
func TestRevisionIDFloorDeterministic(t *testing.T) {
	in, body := floorDoc(t, `<w:moveFromRangeStart w:id="40" `+floorMarkerDate+` w:name="move1"/><w:moveFromRangeEnd w:id="40"/>`, "")
	plan := `[{"op":"text.replace","at":"` + body + `","select":"Body","with":"Main"},{"op":"text.replace","at":"` + body + `","select":"here","with":"there"}]`
	var outs []string
	for range 2 {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(in, out, laws.Track, plan); err != nil {
			t.Fatal(err)
		}
		outs = append(outs, out)
	}
	if !bytes.Equal(mustRead(t, outs[0]), mustRead(t, outs[1])) {
		t.Error("two runs of one plan differ")
	}
	if got, want := authoredIDs(storyRevisions(t, outs[0]), "word/document.xml"), []string{"41", "42", "43", "44"}; !slices.Equal(got, want) {
		t.Errorf("new body revision ids %v, want %v", got, want)
	}
}
