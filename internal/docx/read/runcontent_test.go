package read

import (
	"slices"
	"strings"
	"testing"
)

// carriageReturn is a paragraph whose run holds a w:cr between two
// words.
const carriageReturn = `<w:p w14:paraId="00000001"><w:r><w:t>one</w:t><w:cr/><w:t>two</w:t></w:r></w:p>`

// TestCarriageReturnIsABreak: read shows a w:cr as a line break, <br>, in
// every view, and find's text of the paragraph is the text read shows,
// "\n" for the break (ruling B76 (a)).
func TestCarriageReturnIsABreak(t *testing.T) {
	in := docOnly(t, carriageReturn)
	for _, v := range []string{"markup", "final", "original"} {
		r, err := Read(in, "document", v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		markup := r.Value["markup"].(string)
		if !strings.Contains(markup, `<p id="00000001">one<br>two</p>`) {
			t.Errorf("read --view %s: want one<br>two in\n%s", v, markup)
		}
		f, err := Find(in, "one\ntwo", false, v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		if got := len(f.Value["matches"].([]any)); got != 1 {
			t.Errorf("find %q --view %s: %d matches, want 1", "one\ntwo", v, got)
		}
	}
}

// outsideRun is a body whose paragraph 01 has a page break and a w:t
// directly under w:p, outside any run, and whose paragraph 02 has a w:t
// directly under a hyperlink; paragraph 03 has none.
const outsideRun = `<w:p w14:paraId="00000001"><w:br w:type="page"/><w:r><w:t>kept</w:t></w:r><w:t>bare</w:t></w:p>` +
	`<w:p w14:paraId="00000002"><w:hyperlink w:anchor="x"><w:t>loose</w:t><w:r><w:t>linked</w:t></w:r></w:hyperlink></w:p>` +
	`<w:p w14:paraId="00000003"><w:r><w:t>clean</w:t></w:r></w:p>`

// TestContentOutsideRunNoted: run content outside a run is not shown by
// read, and read says so with one note at each paragraph holding some,
// in every view; a paragraph without any gets no note (ruling B76 (d),
// contract §10).
func TestContentOutsideRunNoted(t *testing.T) {
	in := buildDocx(t, docTypes, part{"word/document.xml", docHead + outsideRun + docTail})
	want := []string{"00000001|" + outsideRunNote, "00000002|" + outsideRunNote}
	for _, v := range []string{"markup", "final", "original"} {
		r, err := Read(in, "document", v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		var notes []string
		for _, n := range r.Notes {
			notes = append(notes, n.At+"|"+n.Reason)
		}
		if !slices.Equal(notes, want) {
			t.Errorf("read --view %s notes %q, want %q", v, notes, want)
		}
		texts, err := markupTexts(r.Value["markup"].(string))
		if err != nil {
			t.Fatal(err)
		}
		if texts["00000001"] != "kept" || texts["00000002"] != "linked" {
			t.Errorf("read --view %s shows %q and %q, want kept and linked", v, texts["00000001"], texts["00000002"])
		}
	}
}
