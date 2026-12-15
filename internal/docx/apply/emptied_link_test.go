package apply

import (
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// Rulings B8 (2026-12-15): a link an operation leaves without content
// is removed, in both modes (its relationship stays); text.replace's new
// text takes the place of the first selected character: its run
// formatting and, when that character is in a link, the link. Every row
// also holds R9 (directTrackAccept).

// builtDoc writes the document create builds from markup and returns
// its path.
func builtDoc(t *testing.T, markup string) string {
	t.Helper()
	out, err := create.Build(markup)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "built.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// b8Doc is the ruling's link.docx: "Go <a>click here now</a> please."
// and a second paragraph. It returns the path and the two addresses.
func b8Doc(t *testing.T) (path, first, second string) {
	t.Helper()
	path = builtDoc(t, `<p>Go <a href="http://x.example/">click here now</a> please.</p><p>Second</p>`)
	ids, els := paragraphElements(readMarkup(t, path))
	if len(ids) != 2 || els[ids[0]] != `<p id="`+ids[0]+`">Go <a href="http://x.example/">click here now</a> please.</p>` {
		t.Fatalf("the fixture reads as %v", els)
	}
	return path, ids[0], ids[1]
}

// anyLink matches a w:hyperlink element's start tag.
var anyLink = regexp.MustCompile(`<w:hyperlink[ />]`)

// TestTextReplaceLinkRows: the ruling's text.replace rows, in both modes
// (track then accept all reads and stores as direct): new text replacing
// a link's whole text goes into the link; an empty with removes the
// link; a selection starting before a link puts the new text before it;
// one starting in a link puts it in the link. No row leaves an empty
// w:hyperlink, and the link's relationship stays.
func TestTextReplaceLinkRows(t *testing.T) {
	src, id, _ := b8Doc(t)
	rels := partOf(t, src, "word/_rels/document.xml.rels")
	for _, c := range []struct{ sel, with, want string }{
		{"click here now", "x", `Go <a href="http://x.example/">x</a> please.`},
		{"click here now", "", `Go  please.`},
		{"Go click", "x", `x<a href="http://x.example/"> here now</a> please.`},
		{"now please", "x", `Go <a href="http://x.example/">click here x</a>.`},
		{"here", "there", `Go <a href="http://x.example/">click there now</a> please.`},
	} {
		name := strconv.Quote(c.sel) + " with " + strconv.Quote(c.with)
		direct, settled, err := directTrackAccept(t, name, src, &ops.ReplaceText{At: ops.ParagraphAddress(id), Select: c.sel, With: c.with})
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
			if _, els := paragraphElements(readMarkup(t, path)); els[id] != `<p id="`+id+`">`+c.want+`</p>` {
				t.Errorf("%s, %s: reads %s, want %s", name, mode, els[id], c.want)
			}
			doc := mainXML(t, path)
			if emptyLink.MatchString(doc) {
				t.Errorf("%s, %s: an empty hyperlink is left: %s", name, mode, bodyParagraph(doc, id))
			}
			if got := partOf(t, path, "word/_rels/document.xml.rels"); got != rels {
				t.Errorf("%s, %s: the relationships changed:\n%s", name, mode, got)
			}
		}
	}
}

// TestEmptyInputLinkStays: a link that was empty in the input is not
// the operation's residue: an edit beside it leaves it, in both modes.
func TestEmptyInputLinkStays(t *testing.T) {
	src := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>a b</w:t></w:r><w:hyperlink w:anchor="here"/><w:r><w:t>c</w:t></w:r></w:p>`)
	direct, settled, err := directTrackAccept(t, "edit beside an empty link", src, &ops.ReplaceText{At: "0000000A", Select: "b", With: "d"})
	if err != nil {
		t.Fatal(err)
	}
	for _, path := range []string{direct, settled} {
		if doc := mainXML(t, path); !strings.Contains(doc, `<w:hyperlink w:anchor="here"/>`) {
			t.Errorf("the empty input link went: %s", bodyParagraph(doc, "0000000A"))
		}
	}
}

// chromeLinkDoc writes a document whose default header holds two
// paragraphs, 1A000001 "Head" and a link, and 1A000002 "Two", with
// stored ids, and returns its path.
func chromeLinkDoc(t *testing.T) string {
	t.Helper()
	built := mustRead(t, builtDoc(t, `<section data-section="1"><header><p>Head <a href="http://h.example/">link</a></p><p>Two</p></header><p>Body</p></section>`))
	entries := zipEntries(t, built)
	hdr := strings.Replace(string(entries["word/header1.xml"]), "<w:hdr ", `<w:hdr xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" `, 1)
	for i := 1; strings.Contains(hdr, "<w:p>"); i++ {
		hdr = strings.Replace(hdr, "<w:p>", `<w:p w14:paraId="1A00000`+strconv.Itoa(i)+`">`, 1)
	}
	var members []opc.ZipMember
	members = append(members, opc.ZipMember{Name: "[Content_Types].xml", Body: string(entries["[Content_Types].xml"])})
	for _, name := range slices.Sorted(maps.Keys(entries)) {
		body := string(entries[name])
		if name == "word/header1.xml" {
			body = hdr
		}
		if name != "[Content_Types].xml" {
			members = append(members, opc.ZipMember{Name: name, Body: body})
		}
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "chromelink.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestDeleteHeaderLinkParagraphs: paragraph.delete of both paragraphs of
// a header whose first holds a link leaves no w:hyperlink, in both modes.
func TestDeleteHeaderLinkParagraphs(t *testing.T) {
	src := chromeLinkDoc(t)
	if h := partOf(t, src, "word/header1.xml"); !strings.Contains(h, `w14:paraId="1A000002"`) || !anyLink.MatchString(h) {
		t.Fatalf("the fixture's header: %s", h)
	}
	direct, settled, err := directTrackAccept(t, "paragraph.delete of a header", src, &ops.DeleteParagraphs{At: []ops.ParagraphAddress{"1A000001", "1A000002"}})
	if err != nil {
		t.Fatal(err)
	}
	for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
		if h := partOf(t, path, "word/header1.xml"); anyLink.MatchString(h) {
			t.Errorf("%s: a hyperlink is left in the header: %s", mode, h)
		}
	}
}

// TestDeleteBodyLinkParagraph: paragraph.delete of a paragraph holding a
// link joins nothing of the link into the next paragraph.
func TestDeleteBodyLinkParagraph(t *testing.T) {
	src, first, second := b8Doc(t)
	direct, settled, err := directTrackAccept(t, "paragraph.delete", src, &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(first)}})
	if err != nil {
		t.Fatal(err)
	}
	for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
		if doc := mainXML(t, path); anyLink.MatchString(doc) {
			t.Errorf("%s: a hyperlink is left: %s", mode, bodyParagraph(doc, second))
		}
	}
}

// TestInsertDeleteLinkParagraph: paragraph.insert of a paragraph that
// is only a link, then paragraph.delete of it, leaves the document part
// as it was in both modes: no empty w:hyperlink at the start of the next
// paragraph (R2). The relationship the plan made is removed by the
// made-and-deleted rule (edit.DropUnused, wt/docx-made-deleted), not here.
func TestInsertDeleteLinkParagraph(t *testing.T) {
	src, _, second := b8Doc(t)
	want := mainXML(t, src)
	for _, mode := range []string{laws.Direct, laws.Track} {
		out := filepath.Join(t.TempDir(), "out.docx")
		err := applySpecs(t, src, out, mode,
			&ops.InsertParagraph{At: ops.InsertAnchor(second), Position: "before", HTML: ops.ParagraphContent{Items: []string{`<p><a href="http://n.example/">new</a></p>`}}, Alias: new("n")},
			&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}})
		if err != nil {
			t.Fatalf("%s: %v", mode, err)
		}
		if got := mainXML(t, out); got != want {
			t.Errorf("%s: the document part changed: %s", mode, firstDifference(want, got))
		}
	}
}
