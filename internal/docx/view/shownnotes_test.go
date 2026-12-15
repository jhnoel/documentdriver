package view

import (
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// shownNoteNames lists s's notes as "part#kind:id" in Order.
func shownNoteNames(s *ShownNotes) []string {
	var out []string
	for _, n := range s.Order {
		out = append(out, n.Part+"#"+n.Note.Local()+":"+model.AttrOr(n.Note, "id"))
	}
	return out
}

// corpusDocument opens the corpus document at rel under DOCX_CORPUS,
// skipping when the variable is unset and failing when the file is
// missing.
func corpusDocument(t *testing.T, rel string) *model.Document {
	t.Helper()
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	b, err := os.ReadFile(filepath.Join(dir, rel)) //nolint:gosec // G304: a corpus file the test names
	if err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatalf("%s: %v", rel, err)
	}
	return d
}

// findElement returns the first element in part x of d that is w:local
// and for which match is true, failing when there is none.
func findElement(t *testing.T, d *model.Document, part, local string, match func(*tree.Node) bool) *tree.Node {
	t.Helper()
	x, ok := d.Pkg.Part(part)
	if !ok || x.Root() == nil {
		t.Fatalf("no part %s", part)
	}
	var found *tree.Node
	x.Root().Walk(func(n *tree.Node) bool {
		if found == nil && model.IsW(n, local) && match(n) {
			found = n
		}
		return found == nil
	})
	if found == nil {
		t.Fatalf("no w:%s in %s", local, part)
	}
	return found
}

// TestNotesShownCorpus (T37 C1 rows): the notes read's asides show in
// the three corpus documents whose notes hold revisions, in the markup's
// order, and which elements Holds places in them.
func TestNotesShownCorpus(t *testing.T) {
	opt := Options{Equation: math.OMMLToLaTeX}
	for _, row := range []struct {
		file string
		want []string
	}{
		{"ooxmlexport/tdf141660.docx", []string{
			"word/footnotes.xml#footnote:2", "word/footnotes.xml#footnote:3", "word/footnotes.xml#footnote:4",
		}},
		{"ooxmlexport/tdf121784.docx", []string{"word/footnotes.xml#footnote:2", "word/endnotes.xml#endnote:2"}},
		{"ooxmlexport/tdf107969.docx", []string{"word/footnotes.xml#footnote:1"}},
	} {
		t.Run(row.file, func(t *testing.T) {
			d := corpusDocument(t, row.file)
			s, err := NotesShownOf(d, opt)
			if err != nil {
				t.Fatal(err)
			}
			if got := shownNoteNames(s); !slices.Equal(got, row.want) {
				t.Errorf("Order %q, want %q", got, row.want)
			}
		})
	}
	t.Run("holds", func(t *testing.T) {
		d := corpusDocument(t, "ooxmlexport/tdf141660.docx")
		s, err := NotesShownOf(d, opt)
		if err != nil {
			t.Fatal(err)
		}
		del := findElement(t, d, "word/footnotes.xml", "del", func(n *tree.Node) bool { return model.AttrOr(n, "id") == "5" })
		if !s.Holds(del) {
			t.Error("Holds(w:del w:id=5) is false, want true")
		}
		sep := findElement(t, d, "word/footnotes.xml", "footnote", func(n *tree.Node) bool { return model.AttrOr(n, "type") == "separator" })
		if s.Holds(sep) {
			t.Error("Holds(separator note) is true")
		}
		if c := sep.FirstChild(); c == nil || s.Holds(c) {
			t.Errorf("Holds(separator's child %v) is true or the child is missing", c)
		}
		body := findElement(t, d, d.Pkg.DocumentPartName(), "p", func(*tree.Node) bool { return true })
		if s.Holds(body) {
			t.Error("Holds(body paragraph) is true")
		}
		var none *ShownNotes
		if none.Holds(del) {
			t.Error("a nil ShownNotes holds w:del w:id=5")
		}
	})
}

// unreferencedNoteDocument is a document whose body references
// footnote 1 and not footnote 2, a regular note (no w:type) holding a
// tracked insertion: B38's unreferenced note.
func unreferencedNoteDocument(t *testing.T) *model.Document {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	const ns = ` xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"` +
		` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"`
	const relsNS = `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`
	rel := func(id, typ, target string) string {
		return `<Relationship Id="` + id + `" Type="` + typ + `" Target="` + target + `"/>`
	}
	over := func(part, ct string) string { return `<Override PartName="` + part + `" ContentType="` + ct + `"/>` }
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			over("/word/document.xml", ctypes.CTWordprocessingmlDocumentMain) +
			over("/word/footnotes.xml", ctypes.CTWordprocessingmlFootnotes) + `</Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + relsNS + rel("rId1", ctypes.RelOfficeDocument, "word/document.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + relsNS + rel("rId1", ctypes.RelFootnotes, "footnotes.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + ns + `><w:body>` +
			`<w:p><w:r><w:t>Body</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>` +
			`<w:sectPr/></w:body></w:document>`},
		opc.ZipMember{Name: "word/footnotes.xml", Body: decl + `<w:footnotes` + ns + `>` +
			`<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>` +
			`<w:footnote w:id="1"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Shown.</w:t></w:r></w:p></w:footnote>` +
			`<w:footnote w:id="2"><w:p><w:r><w:footnoteRef/></w:r><w:ins w:id="7" w:author="A" w:date="2020-01-01T00:00:00Z">` +
			`<w:r><w:t xml:space="preserve"> Unreferenced.</w:t></w:r></w:ins></w:p></w:footnote></w:footnotes>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	return d
}

// TestNotesShownUnreferenced (T37 C1, B38's unreferenced note): a
// regular footnote nothing references is not in Order and Holds nothing
// inside it, while the referenced one is.
func TestNotesShownUnreferenced(t *testing.T) {
	d := unreferencedNoteDocument(t)
	s, err := NotesShownOf(d, Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	if got, want := shownNoteNames(s), []string{"word/footnotes.xml#footnote:1"}; !slices.Equal(got, want) {
		t.Errorf("Order %q, want %q", got, want)
	}
	ins := findElement(t, d, "word/footnotes.xml", "ins", func(n *tree.Node) bool { return model.AttrOr(n, "id") == "7" })
	if s.Holds(ins) {
		t.Error("Holds(w:ins in the unreferenced footnote) is true")
	}
	shown := findElement(t, d, "word/footnotes.xml", "t", func(n *tree.Node) bool { return n.Text() == " Shown." })
	if !s.Holds(shown) {
		t.Error("Holds(text of the referenced footnote) is false")
	}
}
