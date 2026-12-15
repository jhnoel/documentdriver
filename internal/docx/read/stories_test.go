package read

import (
	"regexp"
	"slices"
	"strings"
	"testing"
)

// storyIDPattern matches a paragraph id in read's markup.
var storyIDPattern = regexp.MustCompile(`<p id="([0-9A-F]{8}(?:~[0-9]+)?)"`)

// storyRegionPattern matches the markup of the stories other than the body.
var storyRegionPattern = regexp.MustCompile(`(?s)<header[ >].*?</header>|<footer[ >].*?</footer>|<aside data-notes=.*?</aside>`)

// shownStoryIDs returns the ids of the paragraphs read's markup of b in
// view shows in headers, footers and notes, in markup order, each once.
func shownStoryIDs(t testing.TB, b []byte, view string) []string {
	t.Helper()
	r, err := Read(b, "document", view, Options{Equation: latexStub})
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, region := range storyRegionPattern.FindAllString(r.Value["markup"].(string), -1) {
		for _, m := range storyIDPattern.FindAllStringSubmatch(region, -1) {
			if !slices.Contains(out, m[1]) {
				out = append(out, m[1])
			}
		}
	}
	return out
}

// foundStoryIDs returns the ids of find's story matches (those with a
// story) for query in view, in match order.
func foundStoryIDs(t testing.TB, b []byte, query, view string) []string {
	t.Helper()
	r, err := Find(b, query, false, view, Options{Equation: latexStub})
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, m := range r.Value["matches"].([]any) {
		o := m.(Object)
		if _, ok := o["story"]; !ok {
			continue
		}
		id, _ := o["id"].(string)
		out = append(out, id)
	}
	return out
}

// TestFindStoryReferences: find searches a note only when read shows
// it: the final view leaves out a footnote whose only reference is
// deleted, the original view an endnote whose only reference is
// inserted, and a note no reference names is never searched; a
// separator's paragraph is not either. In every view the empty query
// finds exactly the story paragraphs read shows with ids.
func TestFindStoryReferences(t *testing.T) {
	note := func(tag, id, para, text string) string {
		return `<w:` + tag + ` w:id="` + id + `"><w:p w14:paraId="` + para + `"><w:r><w:t>` + text + `</w:t></w:r></w:p></w:` + tag + `>`
	}
	sep := func(tag string) string {
		return `<w:` + tag + ` w:type="separator" w:id="-1"><w:p w14:paraId="0000AAAA"><w:r><w:separator/></w:r></w:p></w:` + tag + `>`
	}
	head := `<w:footnotes xmlns:w="` + nsW + `" xmlns:w14="` + nsW14 + `">`
	body := `<w:p w14:paraId="00000001"><w:r><w:t>Body</w:t></w:r>` +
		`<w:del w:id="1" w:author="A"><w:r><w:footnoteReference w:id="1"/></w:r></w:del>` +
		`<w:ins w:id="2" w:author="A"><w:r><w:endnoteReference w:id="1"/></w:r></w:ins>` +
		`<w:r><w:footnoteReference w:id="2"/></w:r></w:p>`
	rel := func(id, kind, target string) string {
		return `<Relationship Id="` + id + `" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/` + kind + `" Target="` + target + `"/>`
	}
	b := buildDocx(t,
		part{"word/document.xml", docHead + body + docTail},
		part{"word/_rels/document.xml.rels", `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("r1", "footnotes", "footnotes.xml") + rel("r2", "endnotes", "endnotes.xml") + `</Relationships>`},
		part{"word/footnotes.xml", head + sep("footnote") + note("footnote", "1", "0000F001", "deleted ref") +
			note("footnote", "2", "0000F002", "kept ref") + note("footnote", "3", "0000F003", "no ref") + `</w:footnotes>`},
		part{"word/endnotes.xml", strings.ReplaceAll(head, "footnotes", "endnotes") + sep("endnote") +
			note("endnote", "1", "0000E001", "inserted ref") + `</w:endnotes>`},
	)
	for _, c := range []struct {
		view string
		want []string
	}{
		{"markup", []string{"0000F001", "0000F002", "0000E001"}},
		{"final", []string{"0000F002", "0000E001"}},
		{"original", []string{"0000F001", "0000F002"}},
	} {
		got := foundStoryIDs(t, b, "", c.view)
		if !slices.Equal(got, c.want) {
			t.Errorf("%s: find gives story ids %q, want %q", c.view, got, c.want)
		}
		if shown := shownStoryIDs(t, b, c.view); !slices.Equal(got, shown) {
			t.Errorf("%s: find gives story ids %q, read shows %q", c.view, got, shown)
		}
	}
}
