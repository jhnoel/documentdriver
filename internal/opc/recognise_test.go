package opc_test

import (
	"bytes"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

const (
	relsOpen  = `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`
	typesOpen = `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">`
)

// rel is one package relationship of a fixture.
func rel(id, typ, target, rest string) string {
	return `<Relationship Id="` + id + `" Type="` + typ + `" Target="` + target + `"` + rest + `/>`
}

// override is one content types Override of a fixture.
func override(part, typ string) string {
	return `<Override PartName="` + part + `" ContentType="` + typ + `"/>`
}

// recogniseFile writes a zip of members under name and returns its path.
func recogniseFile(t testing.TB, name string, members ...opc.ZipMember) string {
	t.Helper()
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), name)
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// pkgFile writes a package called name whose package relationships are
// rels, whose content types are types, and which holds the part
// /main/part.xml, which is deliberately not XML: recognition reads no
// document part.
func pkgFile(t testing.TB, name, rels, types string) string {
	t.Helper()
	return recogniseFile(t, name,
		opc.ZipMember{Name: "[Content_Types].xml", Body: typesOpen + types + `</Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: relsOpen + rels + `</Relationships>`},
		opc.ZipMember{Name: "main/part.xml", Body: "never read"})
}

const (
	strictMain = "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument"
	docmType   = "application/vnd.ms-word.document.macroEnabled.main+xml"
)

// TestRecogniseTable: every main content type of the generated table
// gives its format, through either relationship type, whatever the file
// is called, and by a Default as by an Override (design section 2.2).
func TestRecogniseTable(t *testing.T) {
	want := map[string]string{
		ctypes.CTWordprocessingmlDocumentMain:    "docx",
		ctypes.CTPresentationmlPresentationMain:  "pptx",
		ctypes.CTPresentationmlTemplateMain:      "pptx",
		ctypes.CTSpreadsheetmlSheetMain:          "xlsx",
		ctypes.CTSpreadsheetmlTemplateMain:       "xlsx",
		ctypes.CTMsExcelSheetMacroEnabledMain:    "xlsx",
		ctypes.CTMsExcelTemplateMacroEnabledMain: "xlsx",
		ctypes.CTMsVisioDrawingMain:              "vsdx",
		ctypes.CTMsVisioDrawingMacroEnabledMain:  "vsdx",
	}
	if got := len(ctypes.MainFormats()); got != len(want) {
		t.Errorf("the table has %d rows, want %d", got, len(want))
	}
	for ct, format := range want {
		r := ctypes.RelOfficeDocument
		if format == "vsdx" {
			r = ctypes.RelDocument
		}
		for what, path := range map[string]string{
			"override": pkgFile(t, "named.docx", rel("rId1", r, "main/part.xml", ""), override("/main/part.xml", ct)),
			"default":  pkgFile(t, "named.txt", rel("rId1", r, "/main/part.xml", ""), `<Default Extension="xml" ContentType="`+ct+`"/>`),
		} {
			if got, err := opc.Recognise(path); err != nil || got != format {
				t.Errorf("%s by %s: %q, %v, want %s", ct, what, got, err, format)
			}
		}
	}
	strict := pkgFile(t, "s.docx", rel("rId1", strictMain, "main/part.xml", ""), override("/main/part.xml", ctypes.CTWordprocessingmlDocumentMain))
	if got, err := opc.Recognise(strict); err != nil || got != "docx" {
		t.Errorf("Strict relationship: %q, %v, want docx", got, err)
	}
}

// TestRecogniseRefusals: the rows of design section 2.2 that state no
// format. A file that is not a usable package is opc's error; a usable
// one whose format cannot be stated is an UnrecognisedError, whose words
// end in the remedy.
func TestRecogniseRefusals(t *testing.T) {
	doc := ctypes.CTWordprocessingmlDocumentMain
	office := rel("rId1", ctypes.RelOfficeDocument, "main/part.xml", "")
	typed := override("/main/part.xml", doc)
	noTypes := recogniseFile(t, "in.docx",
		opc.ZipMember{Name: "_rels/.rels", Body: relsOpen + office + `</Relationships>`},
		opc.ZipMember{Name: "main/part.xml", Body: "<a/>"})
	cases := []struct {
		name, in, want string
		unrecognised   bool
	}{
		{"main type not in the table", pkgFile(t, "in.docm", office, override("/main/part.xml", docmType)), "the main part's content type is `" + docmType + "`, which is not one this tool knows; name the format", true},
		{"no relationships", recogniseFile(t, "in.docx", opc.ZipMember{Name: "word/document.xml", Body: "<a/>"}), "the package names no main document", false},
		{"none of a main type", pkgFile(t, "in.docx", rel("rId1", ctypes.RelStyles, "main/part.xml", ""), typed), "the package names no main document", false},
		{"only an external one", pkgFile(t, "in.docx", rel("rId1", ctypes.RelOfficeDocument, "http://example.com/a", ` TargetMode="External"`), typed), "the package names no main document", false},
		{"two of one type", pkgFile(t, "in.docx", office+rel("rId2", ctypes.RelOfficeDocument, "main/part.xml", ""), typed), "the package has 2 main-document relationships; it may have one", false},
		{"one of each type", pkgFile(t, "in.docx", office+rel("rId2", ctypes.RelDocument, "main/part.xml", ""), typed), "the package has 2 main-document relationships; it may have one", false},
		{"part not in the package", pkgFile(t, "in.docx", rel("rId1", ctypes.RelOfficeDocument, "main/gone.xml", ""), typed), "the package has no main document part: its relationship names main/gone.xml, which is not in the package", false},
		{"no content types", noTypes, "the package has no content types stream [Content_Types].xml; name the format", true},
		{"content types not well formed", laws.WithParts(t, noTypes, map[string]string{"[Content_Types].xml": "<Types"}), "the content types stream [Content_Types].xml is not well-formed XML (line 1: ", true},
		{"content types under another root", laws.WithParts(t, noTypes, map[string]string{"[Content_Types].xml": `<x xmlns="y"/>`}), "the content types stream [Content_Types].xml has the root <x>, not Types; name the format", true},
		{"main part given no type", pkgFile(t, "in.docx", office, ""), "the content types stream [Content_Types].xml gives the main part main/part.xml no type; name the format", true},
	}
	for _, c := range laws.PackageCases(t, ".docx") {
		cases = append(cases, struct {
			name, in, want string
			unrecognised   bool
		}{c.Name, c.In, c.Message, false})
	}
	for _, c := range cases {
		got, err := opc.Recognise(c.in)
		x, ok := errors.AsType[interface {
			error
			Explain() string
		}](err)
		if got != "" || !ok {
			t.Errorf("%s: %q, %v, want an explained error and no format", c.name, got, err)
			continue
		}
		u, is := errors.AsType[*opc.UnrecognisedError](err)
		want := c.want
		if c.unrecognised {
			want = "cannot recognise the format of " + c.in + ": " + c.want
		}
		if is != c.unrecognised || !strings.HasPrefix(x.Explain(), want) {
			t.Errorf("%s: unrecognised %v, %q, want %v, %q", c.name, is, x.Explain(), c.unrecognised, want)
		}
		if is && !strings.HasSuffix(u.Explain(), "; name the format") {
			t.Errorf("%s: %q does not give the remedy", c.name, u.Explain())
		}
	}
	for _, path := range []string{filepath.Join(t.TempDir(), "absent.docx"), t.TempDir()} {
		_, err := opc.Recognise(path)
		if _, ok := errors.AsType[*fs.PathError](err); !ok {
			t.Errorf("%s: %v (%T), want the file system's error", path, err, err)
		}
	}
}

// TestRecogniseLongType: a content type is the document's text, so a
// message shows only the start of a very long one.
func TestRecogniseLongType(t *testing.T) {
	in := pkgFile(t, "in.docx", rel("rId1", ctypes.RelOfficeDocument, "main/part.xml", ""), override("/main/part.xml", strings.Repeat("é", 1<<16)))
	_, err := opc.Recognise(in)
	u, ok := errors.AsType[*opc.UnrecognisedError](err)
	if !ok || len(u.Explain()) > 1000+len(in) || strings.ContainsRune(u.Explain(), '�') {
		t.Errorf("a 128 KB content type gives %d bytes of message (%T)", len(err.Error()), err)
	}
}

// TestRecogniseAgreesWithStates: StatesOther names the format the
// package states when it is not the one asked for, and is empty when it
// is, or when the package states none (design section 2.2, a named
// format that disagrees with the file).
func TestRecogniseAgreesWithStates(t *testing.T) {
	for _, c := range []struct{ ct, kind, want string }{
		{ctypes.CTSpreadsheetmlSheetMain, "document", "the package states its main part is a spreadsheet workbook (xlsx)"},
		{ctypes.CTSpreadsheetmlSheetMain, "workbook", ""},
		{ctypes.CTPresentationmlPresentationMain, "workbook", "the package states its main part is a presentation (pptx)"},
		{ctypes.CTWordprocessingmlDocumentMain, "presentation", "the package states its main part is a word-processing document (docx)"},
		{docmType, "workbook", ""},
	} {
		p, err := opc.Open(pkgFile(t, "in.docx", rel("rId1", ctypes.RelOfficeDocument, "main/part.xml", ""), override("/main/part.xml", c.ct)))
		if err != nil {
			t.Fatal(err)
		}
		if got := p.StatesOther(c.kind); got != c.want {
			t.Errorf("%s for a %s: %q, want %q", c.ct, c.kind, got, c.want)
		}
		if err := p.Close(); err != nil {
			t.Fatal(err)
		}
	}
}

// scalingPackage is a package whose main part holds n units.
func scalingPackage(t testing.TB, n int) string {
	t.Helper()
	return recogniseFile(t, "in.docx",
		opc.ZipMember{Name: "[Content_Types].xml", Body: typesOpen + override("/main/part.xml", ctypes.CTWordprocessingmlDocumentMain) + `</Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: relsOpen + rel("rId1", ctypes.RelOfficeDocument, "main/part.xml", "") + `</Relationships>`},
		opc.ZipMember{Name: "main/part.xml", Body: "<a>" + strings.Repeat("<p>a paragraph of text</p>", n) + "</a>"})
}

// TestScalingRecognise: recognition reads the zip directory and two
// small parts, so what it allocates does not grow with the document
// (design section 2.5): the large input costs what the small one does,
// a tenth more allowed for a path or a buffer rounding.
func TestScalingRecognise(t *testing.T) {
	var costs [2]laws.Cost
	laws.Scales(t, "recognise", func(n int) (func() error, error) {
		path := scalingPackage(t, n)
		run := func() error { _, err := opc.Recognise(path); return err }
		i := 0
		if n == laws.Large {
			i = 1
		}
		var err error
		costs[i], err = laws.Measure(2, run)
		return run, err
	})
	if s, l := costs[0], costs[1]; l.Bytes*10 > s.Bytes*11 || l.Mallocs*10 > s.Mallocs*11 {
		t.Errorf("recognition grows with the document: %d bytes, %d allocations at %d units, %d bytes, %d allocations at %d", s.Bytes, s.Mallocs, laws.Small, l.Bytes, l.Mallocs, laws.Large)
	}
}

// FuzzRecognise gives recognition arbitrary package relationships and
// content types, and arbitrary bytes as a whole file (design section
// 2.5): it never panics, and it names a format only when the main-part
// resolver finds one part and the table knows that part's type.
func FuzzRecognise(f *testing.F) {
	rels := relsOpen + rel("rId1", ctypes.RelOfficeDocument, "main/part.xml", "") + `</Relationships>`
	types := typesOpen + override("/main/part.xml", ctypes.CTSpreadsheetmlSheetMain) + `</Types>`
	f.Add([]byte(rels), []byte(types))
	f.Add([]byte(strings.Replace(rels, `"main/part.xml"`, `"../../main/PART.xml#x"`, 1)), []byte(types))
	f.Add([]byte(strings.Replace(rels, "</Relationships>", rel("rId2", ctypes.RelDocument, "", "")+"</Relationships>", 1)), []byte(types))
	f.Add([]byte(rels), []byte(`<x/>`))
	f.Add([]byte("PK\x05\x06"), []byte(nil))
	path := filepath.Join(f.TempDir(), "in.docx")
	f.Fuzz(func(t *testing.T, rels, types []byte) {
		zip, err := opc.BuildZip(opc.ZipMember{Name: "[Content_Types].xml", Body: string(types)},
			opc.ZipMember{Name: "_rels/.rels", Body: string(rels)}, opc.ZipMember{Name: "main/part.xml", Body: "x"})
		if err != nil {
			t.Fatal(err)
		}
		for _, b := range [][]byte{zip, rels} {
			if err := os.WriteFile(path, b, 0o600); err != nil {
				t.Fatal(err)
			}
			format, err := opc.Recognise(path)
			if (format == "") == (err == nil) {
				t.Fatalf("format %q with error %v", format, err)
			}
			if err != nil {
				continue
			}
			p, err := opc.OpenBytes(bytes.Clone(b), opc.Limits{})
			if err != nil {
				t.Fatalf("recognised as %s, does not open: %v", format, err)
			}
			name, err := p.MainPart(opc.MainDocument, ctypes.RelOfficeDocument, ctypes.RelDocument)
			if err != nil || !p.Has(name) {
				t.Fatalf("recognised as %s, has no main part: %q, %v", format, name, err)
			}
		}
	})
}
