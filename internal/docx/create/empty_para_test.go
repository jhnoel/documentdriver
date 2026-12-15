package create

import (
	"archive/zip"
	"bytes"
	"errors"
	"io"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestCreateEmptyParagraphRunCSS (ruling B12): run CSS on a paragraph
// with no content is refused at html@style, its message naming the
// property, since an empty paragraph has no text to carry it; paragraph
// CSS on an empty paragraph, the unset declarations read wrote on one,
// and run CSS on a paragraph whose content is a line break, a space, an
// equation, a note or a link are accepted.
func TestCreateEmptyParagraphRunCSS(t *testing.T) {
	for _, c := range []struct{ in, prop string }{
		{`<p style="font-size:14pt"></p>`, "font-size"},
		{`<p style="text-align:center;font-weight:bold"></p>`, "font-weight"},
		{`<h2 style="color:#FF0000"></h2>`, "color"},
		{`<p style="font-style:italic"><span style="color:#00FF00"></span></p>`, "font-style"},
		{`<p>a</p><ol><li><p style="font-family:Arial"></p></li></ol>`, "font-family"},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != "html@style" ||
			!strings.Contains(e.Msg, c.prop) || !strings.Contains(e.Msg, "empty paragraph") {
			t.Errorf("%s: %v (%+v), want invalid_operation at html@style naming %s", c.in, err, e, c.prop)
		}
	}
	for _, in := range []string{
		`<p style="text-align:center"></p>`,
		`<p style="font-size:unset;font-family:unset;color:unset"></p>`,
		`<p style="font-weight:bold"><br></p>`,
		`<p style="font-size:14pt"> </p>`,
		`<p style="font-weight:bold"><equation display="inline">x</equation></p>`,
		`<p style="font-weight:bold"><footnote>n</footnote></p>`,
		`<p style="font-weight:bold"><a href="https://e.com/">l</a></p>`,
	} {
		created(t, in)
	}
}

// TestCreateReadEmptyParagraph (ruling B12): read's markup of a document
// with empty paragraphs, one of them with run properties on its
// paragraph mark (bold, 14pt), is accepted by create.
func TestCreateReadEmptyParagraph(t *testing.T) {
	doc := created(t, `<p>a</p><p></p><p style="text-align:center"></p>`)
	const mark = `<w:pPr><w:rPr><w:b/><w:sz w:val="28"/></w:rPr></w:pPr>`
	doc = withDocumentXML(t, doc, func(s string) string {
		empty := regexp.MustCompile(`<w:p [^>]*/>`).FindStringIndex(s)
		if empty == nil {
			t.Fatalf("no empty paragraph: %s", s)
		}
		open := s[empty[0]:empty[1]-2] + ">"
		return s[:empty[0]] + open + mark + "</w:p>" + s[empty[1]:]
	})
	m := markupOf(t, doc)
	if strings.Count(m, "<p id=") != 3 {
		t.Fatalf("read shows no three paragraphs:\n%s", m)
	}
	created(t, m)
}

// withDocumentXML is the package doc with its main part rewritten by edit.
func withDocumentXML(t *testing.T, doc []byte, edit func(string) string) []byte {
	t.Helper()
	return withPart(t, doc, "word/document.xml", edit)
}

// withPart is the package doc with its zip member name rewritten by edit.
func withPart(t *testing.T, doc []byte, name string, edit func(string) string) []byte {
	t.Helper()
	zr, err := zip.NewReader(bytes.NewReader(doc), int64(len(doc)))
	if err != nil {
		t.Fatal(err)
	}
	var members []opc.ZipMember
	for _, f := range zr.File {
		r, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		b, err := io.ReadAll(r)
		if err != nil {
			t.Fatal(err)
		}
		if err := r.Close(); err != nil {
			t.Fatal(err)
		}
		body := string(b)
		if f.Name == name {
			body = edit(body)
		}
		members = append(members, opc.ZipMember{Name: f.Name, Body: body})
	}
	out, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	return out
}
