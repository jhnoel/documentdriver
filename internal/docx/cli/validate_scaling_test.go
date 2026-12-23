package docxcli

import (
	"fmt"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestScalingValidate: validate places the fault of every part that does
// not parse at a cost in proportion to their number.
func TestScalingValidate(t *testing.T) {
	laws.Scales(t, "validate malformed parts", func(n int) (func() error, error) {
		members := []opc.ZipMember{
			{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/>` +
				`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/></Types>`},
			{Name: "_rels/.rels", Body: `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
			{Name: "word/document.xml", Body: `<w:document xmlns:w="` + model.NSW + `"><w:body><w:p/></w:body></w:document>`},
		}
		for i := range n {
			members = append(members, opc.ZipMember{Name: fmt.Sprintf("word/x%d.xml", i), Body: `<a><b`})
		}
		b, err := opc.BuildZip(members...)
		if err != nil {
			return nil, err
		}
		path := filepath.Join(t.TempDir(), "in.docx")
		if err := os.WriteFile(path, b, 0o600); err != nil {
			return nil, err
		}
		return func() error { return runQuiet("validate", path) }, nil
	})
}
