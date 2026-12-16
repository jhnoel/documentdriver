package sml

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestWorkbookPart: the workbook part is the target of the package's one
// internal officeDocument relationship; none, several, or a target the
// package lacks is an opc.MainPartError with one message each, worded as
// opc.MainPartError words it for every tool (ruling C-batch3-8, rule
// R7, superseding d09c490's "package has no ..." strings); several is
// "the package has N officeDocument relationships; it may have one".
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
		{"two, first missing", rel("rId1", office, "xl/gone.xml", "") + rel("rId2", office, "xl/workbook.xml", ""), "", "the package has 2 officeDocument relationships; it may have one", ""},
		{"two, both present", rel("rId1", office, "xl/workbook.xml", "") + rel("rId2", office, "xl/workbook.xml", ""), "", "the package has 2 officeDocument relationships; it may have one", ""},
		{"target missing", rel("rId1", office, "xl/gone.xml", ""), "", "the package has no workbook part: its relationship names xl/gone.xml, which is not in the package", "/xl/gone.xml"},
		{"no relationship", "", "", "the package has no workbook part", ""},
		{"no package relationships", none, "", "the package has no workbook part", ""},
		{"external only", rel("rId1", office, "http://example.com/x.xlsx", "External"), "", "the package has no workbook part", ""},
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
			mp, ok := errors.AsType[*opc.MainPartError](err)
			miss := ""
			if ok && errors.Is(err, opc.ErrNoPart) {
				miss = mp.Name
			}
			if !ok || got != "" || mp.Explain() != c.msg || miss != c.miss || miss == "" && mp.Err != nil {
				t.Errorf("got %q, %#v; want %q missing %q", got, err, c.msg, c.miss)
			}
		})
	}
}

// TestWorkbookPartRelsUnreadable: package relationships that are not well
// formed are opc's part error, worded as opc words it for every tool
// (ruling C-batch3-8, superseding the MainPartError "package
// relationships cannot be read").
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
	if _, wrapped := errors.AsType[*opc.MainPartError](err); wrapped {
		t.Errorf("got %#v, want opc's part error itself, not a MainPartError", err)
	}
	pe, ok := errors.AsType[*opc.PartError](err)
	if !ok || !strings.HasPrefix(pe.Explain(), "_rels/.rels is not well-formed XML (line ") {
		t.Errorf("got %#v, want opc's part error: _rels/.rels is not well-formed XML (line ...", err)
	}
}
