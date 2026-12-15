package apply

import (
	"fmt"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestScalingRootNamespaces: a paragraph inserted into a large document
// whose root declares w14 without an mc:Ignorable list makes the edit
// core record the list it adds, and DropUnusedRootNamespaces walks the
// whole part once to decide whether it stays: the cost stays linear in
// the document.
func TestScalingRootNamespaces(t *testing.T) {
	for _, c := range []struct {
		name  string
		specs func(mid string) []ops.Spec
	}{
		{"kept", func(mid string) []ops.Spec {
			return []ops.Spec{&ops.InsertParagraph{At: ops.InsertAnchor(mid), Position: "after", HTML: ops.ParagraphContent{Items: []string{"new text"}}}}
		}},
		{"made and deleted", func(mid string) []ops.Spec {
			return []ops.Spec{
				&ops.InsertParagraph{At: ops.InsertAnchor(mid), Position: "after", HTML: ops.ParagraphContent{Items: []string{"new text"}}, Alias: new("n")},
				&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}
		}},
	} {
		laws.Scales(t, "docx apply paragraph.insert, root without mc:Ignorable, "+c.name, func(n int) (func() error, error) {
			path := writeDocxNS(t, bareNS+w14NS, largeBody(n))
			p, d := ops.ParsePlanJSON(planOf(t, path, "direct", c.specs(fmt.Sprintf("%08X", n/2))...))
			if d != nil {
				return nil, fmt.Errorf("%s", d.Message)
			}
			opt := Options{Commit: p.PreviewKey(), Out: filepath.Join(t.TempDir(), "out.docx"), Now: "2026-01-01T00:00:00Z", View: viewOpt}
			return func() error {
				r, err := Run(path, p, opt)
				if err == nil && r.Outcome != Committed {
					err = fmt.Errorf("%s: %+v", r.Outcome, r.Diagnostic)
				}
				return err
			}, nil
		})
	}
}
