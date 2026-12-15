package revise

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestDeleteDropsEmptiedLinks: a hyperlink whose content an operation
// deletes is removed when the operation leaves it without content, its
// range markers kept in its place (rulings B8): in direct mode once the
// deletion is accepted, in track mode when the content was the author's
// own pending insertion (removed outright). A tracked deletion keeps the
// link (it holds the deleted text), and so does content left beside it.
func TestDeleteDropsEmptiedLinks(t *testing.T) {
	const link = `<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="x"><w:bookmarkStart w:id="0" w:name="b"/>%s<w:bookmarkEnd w:id="0"/></w:hyperlink></w:p>`
	for _, c := range []struct {
		name, content string
		mode          Mode
		want          string
	}{
		{"direct", `<w:r><w:t>h</w:t></w:r>`, Direct,
			`<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:p>`},
		{"track keeps the deletion's link", `<w:r><w:t>h</w:t></w:r>`, Track,
			`<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="x"><w:bookmarkStart w:id="0" w:name="b"/><w:del w:id="1"` + ann + `><w:r><w:delText>h</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:hyperlink></w:p>`},
		{"track, the author's own insertion", `<w:ins w:id="4" w:author="Ann"><w:r><w:t>h</w:t></w:r></w:ins>`, Track,
			`<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:p>`},
		{"direct, content beside it stays", `<w:r><w:t>h</w:t></w:r><w:r><w:t>i</w:t></w:r>`, Direct,
			`<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="x"><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:t>i</w:t></w:r><w:bookmarkEnd w:id="0"/></w:hyperlink></w:p>`},
	} {
		x := parse(t, strings.Replace(link, "%s", c.content, 1))
		r := New("Ann", clock, c.mode)
		hl := model.Descendants(x.Body(), func(n *tree.Node) bool { return model.IsW(n, "hyperlink") })[0]
		target := model.Descendants(hl, func(n *tree.Node) bool { return model.IsW(n, "r") })[0]
		if err := r.Delete(private(x), []*tree.Node{target}); err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if _, err := r.Finish(); err != nil {
			t.Fatalf("%s: finish: %v", c.name, err)
		}
		if got := bodyOf(x); got != c.want {
			t.Errorf("%s:\ngot  %s\nwant %s", c.name, got, c.want)
		}
	}
}
