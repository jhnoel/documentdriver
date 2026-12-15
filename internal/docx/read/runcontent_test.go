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
		if m := r.Value["markup"].(string); !strings.Contains(m, `>linked</a>`) {
			t.Errorf("read --view %s: want the run's text alone in the link:\n%s", v, m)
		}
	}
}

// TestBookmarkTextLeavesOutStray: a bookmark's text is the text read
// shows between its ends (ruling B89 (3)): around a run "kept", a w:t
// "bare" outside a run and a run "more", it is "keptmore".
func TestBookmarkTextLeavesOutStray(t *testing.T) {
	in := docOnly(t, `<w:p w14:paraId="00000001"><w:bookmarkStart w:id="0" w:name="bm"/><w:r><w:t>kept</w:t></w:r><w:t>bare</w:t><w:r><w:t>more</w:t></w:r><w:bookmarkEnd w:id="0"/></w:p>`)
	r, err := Read(in, "bookmarks", "", Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got := encodeResult(t, r); !strings.Contains(got, `"text":"keptmore"`) {
		t.Errorf("bookmarks: want text keptmore in\n%s", got)
	}
}

// TestBookmarkInAlternateTextBox: a bookmark inside a text box that an
// mc:AlternateContent run holds in both its branches is listed once, with
// the text box's text once, and ends where it did before ruling B89 (the
// outer paragraph): only the effective branch is walked.
func TestBookmarkInAlternateTextBox(t *testing.T) {
	box := `<w:txbxContent><w:p w14:paraId="00000002"><w:bookmarkStart w:id="0" w:name="bm"/><w:r><w:t>inbox</w:t></w:r></w:p><w:bookmarkEnd w:id="0"/></w:txbxContent>`
	in := docOnly(t, `<w:p w14:paraId="00000001"><w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">`+
		`<mc:Choice Requires="wps" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:drawing><wps:wsp><wps:txbx>`+box+`</wps:txbx></wps:wsp></w:drawing></mc:Choice>`+
		`<mc:Fallback><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox>`+box+`</v:textbox></v:shape></w:pict></mc:Fallback>`+
		`</mc:AlternateContent></w:r></w:p>`)
	r, err := Read(in, "bookmarks", "", Options{})
	if err != nil {
		t.Fatal(err)
	}
	got := encodeResult(t, r)
	if n := strings.Count(got, `"name":"bm"`); n != 1 {
		t.Errorf("bookmarks: want bm once, got %d in\n%s", n, got)
	}
	if n := strings.Count(got, "inbox"); n != 1 {
		t.Errorf("bookmarks: want the text box text once, got %d in\n%s", n, got)
	}
	if !strings.Contains(got, `"end":"00000001"`) {
		t.Errorf("bookmarks: want end at the outer paragraph in\n%s", got)
	}
}
