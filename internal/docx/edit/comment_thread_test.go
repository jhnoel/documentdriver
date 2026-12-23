package edit

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// TestSharedCommentParaID checks that deleting a comment leaves another
// one whose last paragraph has the same paragraph id, with its records,
// and still takes the replies.
func TestSharedCommentParaID(t *testing.T) {
	comment := func(id, para string) string {
		return `<w:comment w:id="` + id + `"><w:p w14:paraId="` + para + `"/></w:comment>`
	}
	w, _ := openIDs(t, idDoc, map[string]string{
		"word/comments.xml": `<w:comments` + nsDecl + w14Decl + `>` + comment("0", "0000000A") + comment("1", "0000000a") + comment("2", "0000000B") + `</w:comments>`,
		"word/commentsExtended.xml": `<w15:commentsEx xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml">` +
			`<w15:commentEx w15:paraId="0000000A" w15:done="0"/><w15:commentEx w15:paraId="0000000B" w15:paraIdParent="0000000A" w15:done="0"/></w15:commentsEx>`,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelComments + `" Target="comments.xml"/>` +
			`<Relationship Id="rId2" Type="` + ctypes.RelCommentsExtended + `" Target="commentsExtended.xml"/></Relationships>`,
	})
	thread, err := w.CommentThread(Comment{ID: "0", ParaID: "0000000A"})
	if err != nil {
		t.Fatal(err)
	}
	var ids []string
	for _, c := range thread {
		ids = append(ids, c.ID)
	}
	if got := strings.Join(ids, " "); got != "0 2" {
		t.Fatalf("thread of comment 0: %s, want 0 2", got)
	}
	if err := w.RemoveComments(thread); err != nil {
		t.Fatal(err)
	}
	for part, want := range map[string]string{"/word/comments.xml": "1", "/word/commentsExtended.xml": "0000000A"} {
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
}

// TestCommentParaIDsScanOnce checks that paragraph ids for comments come
// from one scan of the package, and after DropParaIDs from a new one.
func TestCommentParaIDsScanOnce(t *testing.T) {
	w, _ := openIDs(t, idDoc, map[string]string{
		"word/comments.xml": `<w:comments` + nsDecl + w14Decl + `><w:comment w:id="0"><w:p w14:paraId="7FFFFF10"/></w:comment></w:comments>`,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelComments + `" Target="comments.xml"/></Relationships>`,
	})
	next := func(want string) {
		t.Helper()
		if id, err := w.CommentParaID(); err != nil || id != want {
			t.Errorf("CommentParaID: %s, %v, want %s", id, err, want)
		}
	}
	next("7FFFFF11")
	next("7FFFFF12")
	if err := w.RemoveComments([]Comment{{ID: "0", ParaID: "7FFFFF10"}}); err != nil {
		t.Fatal(err)
	}
	next("7FFFFF13")
	w.DropParaIDs()
	if id, err := w.CommentParaID(); err != nil || id >= "7FFFFF00" {
		t.Errorf("after DropParaIDs: %s, %v, want an id from the ids left", id, err)
	}
}
