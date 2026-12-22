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
