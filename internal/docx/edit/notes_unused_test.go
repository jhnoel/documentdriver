package edit

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// TestRemovedNoteTakesItsComments checks that a note whose last
// reference goes takes the comments anchored in it, with their replies,
// and leaves one the main document references too.
func TestRemovedNoteTakesItsComments(t *testing.T) {
	ref := func(id string) string { return `<w:r><w:commentReference w:id="` + id + `"/></w:r>` }
	comment := func(id, para string) string {
		return `<w:comment w:id="` + id + `"><w:p w14:paraId="` + para + `"/></w:comment>`
	}
	doc := `<w:document` + nsDecl + `><w:body><w:p><w:r><w:footnoteReference w:id="1"/></w:r></w:p><w:p>` + ref("1") + `</w:p></w:body></w:document>`
	w, _ := openIDs(t, doc, map[string]string{
		"word/footnotes.xml": `<w:footnotes` + nsDecl + `><w:footnote w:id="1"><w:p>` + ref("0") + ref("1") + `</w:p></w:footnote></w:footnotes>`,
		"word/comments.xml":  `<w:comments` + nsDecl + w14Decl + `>` + comment("0", "0000000A") + comment("1", "0000000B") + comment("2", "0000000C") + comment("3", "0000000D") + `</w:comments>`,
		"word/commentsExtended.xml": `<w15:commentsEx xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml">` +
			`<w15:commentEx w15:paraId="0000000A"/><w15:commentEx w15:paraId="0000000C" w15:paraIdParent="0000000A"/></w15:commentsEx>`,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelFootnotes + `" Target="footnotes.xml"/>` +
			`<Relationship Id="rId2" Type="` + ctypes.RelComments + `" Target="comments.xml"/>` +
			`<Relationship Id="rId3" Type="` + ctypes.RelCommentsExtended + `" Target="commentsExtended.xml"/></Relationships>`,
	})
	p := find(t, w, docPart, "p")[0]
	if err := w.Target(docPart, "p", p).RemoveNode(p.Elements()[0]); err != nil {
		t.Fatal(err)
	}
	if err := w.DropUnreferencedNotes(); err != nil {
		t.Fatal(err)
	}
	for part, want := range map[string]string{
		"/word/footnotes.xml": "", "/word/comments.xml": "1 3", "/word/commentsExtended.xml": "",
	} {
		doc, err := w.Tree(part)
		if err != nil {
			t.Fatal(err)
		}
		var left []string
		for _, e := range doc.Root().Elements() {
			left = append(left, model.AttrOr(e, "id")+model.AttrOr(e, "paraId"))
		}
		if got := strings.Join(left, " "); got != want {
			t.Errorf("%s keeps %q, want %q", part, got, want)
		}
	}
	if err := w.Verify(); err != nil {
		t.Fatal(err)
	}
}
