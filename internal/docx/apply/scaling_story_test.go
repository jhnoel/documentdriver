package apply

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// storyScalingDocx writes a package whose default header holds n
// paragraphs, each of its own paragraph style (one of n the styles part
// defines) and holding a hyperlink of its own relationship (one of n
// the header's relationships hold), and returns its path: a header whose
// styles and relationships grow with its paragraphs, so a read of either
// per paragraph costs quadratically.
func storyScalingDocx(t *testing.T, n int) string {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`
	const relsNS = `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`
	var header, rels, styles strings.Builder
	for i := range n {
		s := strconv.Itoa(i)
		header.WriteString(`<w:p><w:pPr><w:pStyle w:val="S` + s + `"/></w:pPr><w:hyperlink r:id="rId` + s + `"><w:r><w:t>link ` + s + `</w:t></w:r></w:hyperlink></w:p>`)
		rels.WriteString(`<Relationship Id="rId` + s + `" Type="` + ctypes.RelHyperlink + `" Target="http://example.com/` + s + `" TargetMode="External"/>`)
		styles.WriteString(`<w:style w:type="paragraph" w:styleId="S` + s + `"><w:name w:val="S` + s + `"/><w:pPr><w:jc w:val="center"/></w:pPr></w:style>`)
	}
	const r = ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"`
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/styles.xml" ContentType="` + ctypes.CTWordprocessingmlStyles + `"/>` +
			`<Override PartName="/word/header1.xml" ContentType="` + ctypes.CTWordprocessingmlHeader + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + relsNS +
			`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + relsNS +
			`<Relationship Id="rId1" Type="` + ctypes.RelHeader + `" Target="header1.xml"/>` +
			`<Relationship Id="rId2" Type="` + ctypes.RelStyles + `" Target="styles.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + nsDecl + r + `><w:body>` +
			`<w:p><w:r><w:t>body</w:t></w:r></w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rId1"/></w:sectPr></w:body></w:document>`},
		opc.ZipMember{Name: "word/styles.xml", Body: decl + `<w:styles` + nsDecl + `>` + styles.String() + `</w:styles>`},
		opc.ZipMember{Name: "word/_rels/header1.xml.rels", Body: decl + relsNS + rels.String() + `</Relationships>`},
		opc.ZipMember{Name: "word/header1.xml", Body: decl + `<w:hdr` + nsDecl + r + `>` + header.String() + `</w:hdr>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "story.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestScalingStoryKeep is the scaling gate of header.set paired with
// the story paragraph by paragraph (keepStory, laws.Scales): read's own
// markup of a header of n paragraphs with the first paragraph's word
// changed, direct, so every paragraph is paired and compared, costs at
// most linearly more on four times the paragraphs, its styles and its
// relationships (each read once per operation, not per paragraph).
func TestScalingStoryKeep(t *testing.T) {
	laws.Scales(t, "docx apply header.set (kept paragraphs)", func(n int) (func() error, error) {
		path := storyScalingDocx(t, n)
		markup := storyMarkups(t, path)[1]["header default"]
		edited := strings.Replace(markup, ">link 0<", ">linked 0<", 1)
		if edited == markup {
			return nil, fmt.Errorf("read's markup has no first link text:\n%.400s", markup)
		}
		p, d := ops.ParsePlanJSON(opsText(t, path, laws.Direct, setStoryOp("header", "1", "default", edited)))
		if d != nil {
			return nil, fmt.Errorf("%s", d.Message)
		}
		opt := Options{Commit: p.PreviewKey(), Out: filepath.Join(t.TempDir(), "out.docx"), Now: "2026-01-01T00:00:00Z", View: viewOpt}
		return func() error {
			r, err := Run(path, p, opt)
			if err == nil && r.Outcome != Committed {
				err = fmt.Errorf("%s: %+v", r.Outcome, r.Diagnostic)
			}
			if err == nil && !slices.Contains(r.Parts, "/word/header1.xml") {
				err = fmt.Errorf("wrote %v, want the header", r.Parts)
			}
			return err
		}, nil
	})
}
