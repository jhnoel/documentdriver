package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// nestedFields is one paragraph of n fields, each the whole result of the
// one around it, with the innermost result "res" and a text after them.
func nestedFields(n int) string {
	mark := func(kind string) string { return `<w:r><w:fldChar w:fldCharType="` + kind + `"/></w:r>` }
	return `<w:p w14:paraId="00000001">` + strings.Repeat(mark("begin")+mark("separate"), n) +
		`<w:r><w:t>res</w:t></w:r>` + strings.Repeat(mark("end"), n) + `<w:r><w:t>tail</w:t></w:r></w:p>`
}

// TestScalingNestedFields is the scaling gate for what goes beside a
// field: the edges of n fields that end together are found in one walk
// of the paragraph, not one for each field or each pair of edges.
func TestScalingNestedFields(t *testing.T) {
	siblingCase(t, "docx apply text.insert after n nested fields", nestedFields, func(int) ops.Spec {
		return &ops.InsertText{At: "00000001", Select: new("res"), Position: "after", With: new("Z")}
	})
	siblingCase(t, "docx apply comment.add on n nested fields", nestedFields, func(int) ops.Spec {
		return &ops.CommentAdd{At: "00000001", Select: new("res"), Text: "c"}
	})
}
