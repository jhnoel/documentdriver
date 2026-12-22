package revise

import (
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// nestedFields is a paragraph of n fields, each in the code of the one
// before, whose ends lie in a deletion.
func nestedFields(n int) string {
	return `<w:p>` + strings.Repeat(`<w:r><w:fldChar w:fldCharType="begin"/><w:instrText>IF</w:instrText></w:r>`, n) +
		`<w:del w:id="1"><w:r>` + strings.Repeat(`<w:fldChar w:fldCharType="end"/>`, n) + `</w:r></w:del></w:p>`
}

// TestBrokenFieldPartsScale: the parts of n nested fields that one deletion
// cuts are each listed once, at a cost linear in n.
func TestBrokenFieldPartsScale(t *testing.T) {
	laws.Scales(t, "cut nested fields", func(n int) (func() error, error) {
		x, err := model.ParseXML([]byte(head + nestedFields(n) + `</w:body></w:document>`))
		if err != nil {
			return nil, err
		}
		del := model.Descendants(x.Body(), func(d *tree.Node) bool { return model.IsW(d, "del") })[0]
		return func() error {
			if got := len(brokenFieldParts(del)); got != 2*n {
				return fmt.Errorf("%d parts, want %d", got, 2*n)
			}
			return nil
		}, nil
	})
}

// TestRejectNestedDeletion: rejecting a deletion leaves another author's
// deletion in it pending, its text still deleted text.
func TestRejectNestedDeletion(t *testing.T) {
	x := parse(t, `<w:p><w:del w:id="1" w:author="Ann"><w:r><w:delText>a</w:delText></w:r><w:del w:id="2" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del><w:ins w:id="3" w:author="Bob"><w:r><w:t>c</w:t></w:r><w:del w:id="4" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del></w:ins></w:del></w:p>`)
	ann := func(n *tree.Node) bool { return model.AttrOr(n, "author") == "Ann" }
	if _, err := Settle(private(x), Scope(x), Options{Select: ann}); err != nil {
		t.Fatal(err)
	}
	const want = `<w:p><w:r><w:t>a</w:t></w:r><w:del w:id="2" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del><w:ins w:id="3" w:author="Bob"><w:r><w:t>c</w:t></w:r><w:del w:id="4" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del></w:ins></w:p>`
	if got := bodyOf(x); got != want {
		t.Errorf("got  %s\nwant %s", got, want)
	}
}

// TestDeleteOwnMarksScales: deleting the marks of n paragraphs the author
// inserted joins each without a walk over the story around it.
func TestDeleteOwnMarksScales(t *testing.T) {
	laws.Scales(t, "own paragraph marks", func(n int) (func() error, error) {
		body := strings.Repeat(`<w:p><w:pPr><w:rPr><w:ins w:id="1" w:author="Ann"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>`, n)
		return func() error {
			x, err := model.ParseXML([]byte(head + body + `</w:body></w:document>`))
			if err != nil {
				return err
			}
			r, h := New("Ann", clock, Track), private(x)
			for _, p := range model.ParagraphsIn(x.Body()) {
				if model.ParagraphMarkIns(p.Node) == nil {
					continue
				}
				if _, err := r.MarkParagraph(h, p.Node, "del"); err != nil {
					return err
				}
			}
			if left := len(model.ParagraphsIn(x.Body())); left != n {
				return fmt.Errorf("%d paragraphs left, want %d", left, n)
			}
			return nil
		}, nil
	})
}
