package sml

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestWorkbookPart: the workbook part is the target of the package's one
// internal officeDocument relationship; none, several, or a target the
// package lacks is a MainPartError with one message each.
func TestWorkbookPart(t *testing.T) {
	rel := func(id, typ, target, mode string) string {
		s := `<Relationship Id="` + id + `" Type="` + typ + `" Target="` + target + `"`
		if mode != "" {
			s += ` TargetMode="` + mode + `"`
		}
		return s + `/>`
	}
	office := ctypes.RelOfficeDocument
	strict := "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument"
	const none = "\x00"
	for _, c := range []struct {
		name, rels      string
		want, msg, miss string
	}{
		{"one", rel("rId1", office, "xl/workbook.xml", ""), "/xl/workbook.xml", "", ""},
		{"absolute target", rel("rId1", office, "/xl/workbook.xml", ""), "/xl/workbook.xml", "", ""},
		{"strict type", rel("rId1", strict, "xl/workbook.xml", ""), "/xl/workbook.xml", "", ""},
		{"case differs", rel("rId1", office, "XL/Workbook.XML", ""), "/XL/Workbook.XML", "", ""},
		{"external not counted", rel("rId9", office, "http://example.com/x.xlsx", "External") + rel("rId1", office, "xl/workbook.xml", ""), "/xl/workbook.xml", "", ""},
		{"other types ignored", rel("rId2", ctypes.RelCoreProperties, "docProps/core.xml", "") + rel("rId1", office, "xl/workbook.xml", ""), "/xl/workbook.xml", "", ""},
		{"two, first missing", rel("rId1", office, "xl/gone.xml", "") + rel("rId2", office, "xl/workbook.xml", ""), "", "package has 2 officeDocument relationships", ""},
		{"two, both present", rel("rId1", office, "xl/workbook.xml", "") + rel("rId2", office, "xl/workbook.xml", ""), "", "package has 2 officeDocument relationships", ""},
		{"target missing", rel("rId1", office, "xl/gone.xml", ""), "", "package has no xl/gone.xml", "/xl/gone.xml"},
		{"no relationship", "", "", "package has no officeDocument relationship", ""},
		{"no package relationships", none, "", "package has no officeDocument relationship", ""},
		{"external only", rel("rId1", office, "http://example.com/x.xlsx", "External"), "", "package has no officeDocument relationship", ""},
	} {
		t.Run(c.name, func(t *testing.T) {
			members := []opc.ZipMember{
				{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>`},
				{Name: "xl/workbook.xml", Body: `<workbook xmlns="` + NSMain + `"/>`},
			}
			if c.rels != none {
				members = append(members, opc.ZipMember{Name: "_rels/.rels", Body: `<Relationships xmlns="` + NSPackageRel + `">` + c.rels + `</Relationships>`})
			}
			data, err := opc.BuildZip(members...)
			if err != nil {
				t.Fatal(err)
			}
			pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
			if err != nil {
				t.Fatal(err)
			}
			got, err := WorkbookPart(pkg)
			if c.msg == "" {
				if err != nil || got != c.want {
					t.Errorf("got %q, %v; want %q", got, err, c.want)
				}
				return
			}
			var mp *MainPartError
			if !errors.As(err, &mp) || got != "" || mp.Message != c.msg || mp.Missing != c.miss || mp.Cause != nil {
				t.Errorf("got %q, %#v; want %q missing %q", got, err, c.msg, c.miss)
			}
		})
	}
}

// TestWorkbookPartRelsUnreadable: package relationships that are not well
// formed are a MainPartError with the parse error as its cause.
func TestWorkbookPartRelsUnreadable(t *testing.T) {
	data, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`},
		opc.ZipMember{Name: "_rels/.rels", Body: `<Relationships`},
	)
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	_, err = WorkbookPart(pkg)
	var mp *MainPartError
	if !errors.As(err, &mp) || mp.Message != "package relationships cannot be read" || mp.Cause == nil {
		t.Errorf("got %#v", err)
	}
}
