package apply

import (
	"fmt"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// noteCommentsDoc writes a document whose first paragraph (00000001)
// refers to a footnote with n comments, and returns its path.
func noteCommentsDoc(t *testing.T, n int) string {
	t.Helper()
	var refs, comments strings.Builder
	for i := range n {
		fmt.Fprintf(&refs, `<w:r><w:commentReference w:id="%d"/></w:r>`, i)
		fmt.Fprintf(&comments, `<w:comment w:id="%d" w:author="Bob"><w:p w14:paraId="%08X"><w:r><w:t>c</w:t></w:r></w:p></w:comment>`, i, i+16)
	}
	rels := func(items string) []byte {
		return []byte(`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + items + `</Relationships>`)
	}
	return writeEntries(t, map[string][]byte{
		"[Content_Types].xml": []byte(`<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/footnotes.xml" ContentType="` + ctypes.CTWordprocessingmlFootnotes + `"/>` +
			`<Override PartName="/word/comments.xml" ContentType="` + ctypes.CTWordprocessingmlComments + `"/></Types>`),
		"_rels/.rels": rels(`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/>`),
		"word/_rels/document.xml.rels": rels(`<Relationship Id="rId1" Type="` + ctypes.RelFootnotes + `" Target="footnotes.xml"/>` +
			`<Relationship Id="rId2" Type="` + ctypes.RelComments + `" Target="comments.xml"/>`),
		"word/document.xml": []byte(`<w:document` + nsDecl + `><w:body><w:p w14:paraId="00000001"><w:r><w:footnoteReference w:id="1"/></w:r></w:p>` +
			`<w:p w14:paraId="00000002"><w:r><w:t>x</w:t></w:r></w:p></w:body></w:document>`),
		"word/footnotes.xml": []byte(`<w:footnotes` + nsDecl + `><w:footnote w:id="1"><w:p w14:paraId="00000003">` + refs.String() + `</w:p></w:footnote></w:footnotes>`),
		"word/comments.xml":  []byte(`<w:comments` + nsDecl + `>` + comments.String() + `</w:comments>`),
	})
}

// TestScalingNoteComments is the scaling gate for a note that goes with
// its last reference: the comments anchored in it are looked up in one
// reading of the comment parts, not one for each.
func TestScalingNoteComments(t *testing.T) {
	laws.Scales(t, "docx apply paragraph.delete with a note of n comments", func(n int) (func() error, error) {
		path := noteCommentsDoc(t, n)
		p, d := ops.ParsePlan(planOf(t, path, "direct", &ops.DeleteParagraphs{At: []ops.ParagraphAddress{"00000001"}}))
		if d != nil {
			return nil, fmt.Errorf("%s", d)
		}
		opt := Options{Commit: true, Out: filepath.Join(t.TempDir(), "out.docx"), Now: "2026-01-01T00:00:00Z", View: viewOpt}
		return func() error {
			r, err := Run(path, p, opt)
			if err == nil && r.Outcome != Committed {
				err = fmt.Errorf("%s: %+v", r.Outcome, r.Diagnostic)
			}
			return err
		}, nil
	})
}
