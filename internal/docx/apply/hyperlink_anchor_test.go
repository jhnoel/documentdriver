package apply

import (
	"encoding/json"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// anchorDocx writes a package whose paragraph 0000000A holds two
// external links to one page with different fragments (w:anchor), as
// Word stores them, and a link whose relationship target itself holds a
// fragment (no w:anchor).
func anchorDocx(t *testing.T) string {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`
	ext := func(id, target string) string {
		return `<Relationship Id="` + id + `" Type="` + ctypes.RelHyperlink + `" Target="` + target + `" TargetMode="External"/>`
	}
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			ext("rId3", "http://a.example/x") + ext("rId4", "http://a.example/x") + ext("rId5", "http://b.example/y#frag") + `</Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + nsDecl + ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>` +
			`<w:p w14:paraId="0000000A"><w:r><w:t xml:space="preserve">See </w:t></w:r>` +
			`<w:hyperlink r:id="rId3" w:anchor="sec1"><w:r><w:t>one</w:t></w:r></w:hyperlink>` +
			`<w:hyperlink r:id="rId4" w:anchor="sec2"><w:r><w:t>two</w:t></w:r></w:hyperlink></w:p>` +
			`<w:p w14:paraId="0000000B"><w:hyperlink r:id="rId5"><w:r><w:t>three</w:t></w:r></w:hyperlink></w:p>` +
			`<w:p w14:paraId="0000000C"><w:hyperlink w:anchor="bm"><w:r><w:t>four</w:t></w:r></w:hyperlink></w:p>` +
			`<w:sectPr/></w:body></w:document>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "doc.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// anchorPara returns the <p> element of read's markup with id.
func anchorPara(t *testing.T, markup, id string) string {
	t.Helper()
	m := regexp.MustCompile(`<p id="` + id + `"[^>]*>.*?</p>`).FindString(markup)
	if m == "" {
		t.Fatalf("no paragraph %s in %s", id, markup)
	}
	return m
}

// after0 is read's markup of paragraph 0000000A of the anchor fixture
// at path.
func after0(t *testing.T, path string) string {
	t.Helper()
	return anchorPara(t, readMarkup(t, path), "0000000A")
}

// TestHyperlinkAnchorRoundTrip: read shows an external link's w:anchor
// as the href's fragment; read's own paragraph sent back through
// paragraph.replace writes nothing, in both modes; an edited paragraph
// keeps the links separate, each with its anchor on the page's
// relationship; and a link whose relationship target holds the fragment
// keeps that relationship.
func TestHyperlinkAnchorRoundTrip(t *testing.T) {
	path := anchorDocx(t)
	markup := readMarkup(t, path)
	a := anchorPara(t, markup, "0000000A")
	for _, want := range []string{
		`<a href="http://a.example/x#sec1">one</a>`,
		`<a href="http://a.example/x#sec2">two</a>`,
	} {
		if !strings.Contains(a, want) {
			t.Errorf("read: no %s in %s", want, a)
		}
	}
	bp := anchorPara(t, markup, "0000000B")
	if !strings.Contains(bp, `<a href="http://b.example/y#frag">three</a>`) {
		t.Errorf("read: %s", bp)
	}
	replace := func(id, html string) string {
		h, err := json.Marshal(html)
		if err != nil {
			t.Fatal(err)
		}
		return `{"op":"paragraph.replace","at":"` + id + `","html":` + string(h) + `}`
	}
	cp := anchorPara(t, markup, "0000000C")
	if !strings.Contains(cp, `<a href="#bm">four</a>`) {
		t.Errorf("read: %s", cp)
	}
	// Direct mode only: a tracked identity replace records the paragraph
	// as deleted and inserted whatever it holds (a separate finding).
	path = anchorDocx(t)
	c := commit(t, path, opsText(t, path, "direct", `[`+replace("0000000A", a)+`,`+replace("0000000B", bp)+`,`+replace("0000000C", cp)+`]`))
	if c.Outcome != Committed || len(c.Parts) != 0 {
		t.Errorf("identity send-back: %s %v %+v\n%s", c.Outcome, c.Parts, c.Diagnostic, mainXML(t, path))
	}
	edited := strings.Replace(a, "See ", "Look at ", 1)
	for _, mode := range []string{"direct", "track"} {
		path := anchorDocx(t)
		c := commit(t, path, opsText(t, path, mode, `[`+replace("0000000A", edited)+`]`))
		if c.Outcome != Committed {
			t.Fatalf("%s: %+v", mode, c.Diagnostic)
		}
		got := mainXML(t, path)
		for _, want := range []string{`w:anchor="sec1"`, `w:anchor="sec2"`} {
			if !strings.Contains(got, want) {
				t.Errorf("%s: no %s in %s", mode, want, got)
			}
		}
		// Track mode records only the words that change: the links,
		// unchanged, stay as they are (wt/docx-hunt-fixes-f), after
		// the deletion of "See" and the insertion of "Look at";
		// paragraphs B and C hold one link each.
		links, ins := 4, ""
		if mode == "track" && !strings.Contains(after0(t, path), `<del data-revision="1" data-author="Ann">See</del><ins data-revision="2" data-author="Ann">Look at</ins> <a`) {
			t.Errorf("track: not only the changed words revised: %s", after0(t, path))
		}
		if n := strings.Count(got, "<w:hyperlink "); n != links {
			t.Errorf("%s: %d hyperlinks in %s", mode, n, got)
		}
		after := anchorPara(t, readMarkup(t, path), "0000000A")
		for _, want := range []string{
			`<a href="http://a.example/x#sec1">` + ins + `one`,
			`<a href="http://a.example/x#sec2">` + ins + `two`,
		} {
			if !regexp.MustCompile(want).MatchString(after) {
				t.Errorf("%s: read after write: no %s in %s", mode, want, after)
			}
		}
		if rels := partXML(t, path, "word/_rels/document.xml.rels"); strings.Contains(rels, `x#sec`) {
			t.Errorf("%s: the fragment went into a relationship target: %s", mode, rels)
		}
	}
	// New links: a fragment goes into w:anchor on the page's
	// relationship, and "#name" is an internal link with no relationship.
	path = anchorDocx(t)
	c = commit(t, path, opsText(t, path, "direct", `[{"op":"paragraph.insert","at":"0000000C","position":"after","html":["<a href=\"http://c.example/z#q\">five</a>","<a href=\"#bm\">six</a>"]}]`))
	if c.Outcome != Committed {
		t.Fatalf("%+v", c.Diagnostic)
	}
	got := mainXML(t, path)
	for _, want := range []string{`w:anchor="q"><w:r><w:t>five</w:t>`, `<w:hyperlink w:anchor="bm"><w:r><w:t>six</w:t>`} {
		if !strings.Contains(got, want) {
			t.Errorf("insert: no %s in %s", want, got)
		}
	}
	if rels := partXML(t, path, "word/_rels/document.xml.rels"); !strings.Contains(rels, `Target="http://c.example/z"`) || strings.Contains(rels, "#bm") {
		t.Errorf("insert: relationships %s", rels)
	}
}
