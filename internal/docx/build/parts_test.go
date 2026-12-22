package build

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// numberingWorkspace returns a workspace over a document that relates to
// word/numbering.xml, which holds part, or is not in the package when
// part is "".
func numberingWorkspace(t *testing.T, part string) *docxedit.Workspace {
	t.Helper()
	const ns = `xmlns="http://schemas.openxmlformats.org/package/2006/`
	rels := func(typ, target string) string {
		return `<Relationships ` + ns + `relationships"><Relationship Id="rId1" Type="` + typ + `" Target="` + target + `"/></Relationships>`
	}
	members := []opc.ZipMember{
		{Name: "[Content_Types].xml", Body: `<Types ` + ns + `content-types"><Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/></Types>`},
		{Name: "_rels/.rels", Body: rels(ctypes.RelOfficeDocument, "word/document.xml")},
		{Name: "word/_rels/document.xml.rels", Body: rels(ctypes.RelNumbering, "numbering.xml")},
		{Name: "word/document.xml", Body: `<w:document xmlns:w="` + model.NSW + `"><w:body><w:p/></w:body></w:document>`},
	}
	if part != "" {
		members = append(members, opc.ZipMember{Name: "word/numbering.xml", Body: part})
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "doc.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { pkg.Close() })
	ws, err := docxedit.New(pkg, docxedit.Options{})
	if err != nil {
		t.Fatal(err)
	}
	return ws
}

// TestUnreadableNumbering checks that a numbering part that is not one,
// and a relationship to one the package lacks, are named as unreadable.
func TestUnreadableNumbering(t *testing.T) {
	for part, want := range map[string]string{
		`<w:styles xmlns:w="` + model.NSW + `"/>`: "word/numbering.xml has no w:numbering root",
		"": "word/numbering.xml is missing, though the main document's relationships name it",
	} {
		_, _, _, err := Numbering(numberingWorkspace(t, part))
		var bad *docxedit.UnreadablePartError
		if !errors.As(err, &bad) || bad.Explain() != want {
			t.Errorf("Numbering: %v, want %s", err, want)
		}
	}
	if _, _, root, err := Numbering(numberingWorkspace(t, `<w:numbering xmlns:w="`+model.NSW+`"/>`)); err != nil || root == nil {
		t.Errorf("Numbering of an empty part: %v, %v", root, err)
	}
}
