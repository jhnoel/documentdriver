package apply

import (
	"fmt"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// insertItems is the scaling case of paragraph.insert of a quarter as
// many paragraphs as the document has, each the one item returns.
func insertItems(t *testing.T, name string, item func(i int) string) {
	t.Helper()
	siblingCase(t, name, largeBody, func(n int) ops.Spec {
		items := make([]string, n/4)
		for i := range items {
			items[i] = item(i)
		}
		return &ops.InsertParagraph{At: "00000001", Position: "after", HTML: ops.ParagraphContent{Items: items, List: true}}
	})
}

// TestScalingInsertedParagraphs: paragraph.insert of many paragraphs into
// a large document reads the paragraph ids in use once, not once for each
// new paragraph.
func TestScalingInsertedParagraphs(t *testing.T) {
	insertItems(t, "docx apply paragraph.insert of n/4 paragraphs", func(i int) string { return fmt.Sprintf("Item %d", i) })
}
