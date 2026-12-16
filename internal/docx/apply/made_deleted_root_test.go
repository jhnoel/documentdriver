package apply

import (
	"bytes"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// bareNS declares only the main namespace on the root, as LibreOffice
// and older Word documents may: no w14, no mc:Ignorable, no r.
const bareNS = ` xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"`

// w14NS declares w14 without listing it in an mc:Ignorable, which the
// root lacks: a paragraph id the plan writes adds the list, and takes it
// back when the paragraph goes.
const w14NS = ` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"`

// bareBody is madeBody without stored paragraph ids, which a root
// without w14 cannot hold.
const bareBody = `<w:p><w:r><w:t>Alpha one</w:t></w:r></w:p>` +
	`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/><w:gridCol w:w="100"/></w:tblGrid>` +
	`<w:tr><w:tc><w:p><w:r><w:t>c1</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:p><w:r><w:t>c2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
	`<w:p><w:r><w:t>Gamma</w:t></w:r></w:p>`

// paraIDOf returns the address the read model gives the main document
// paragraph whose text is text.
func paraIDOf(t *testing.T, path, text string) string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	for p, id := range d.ParaIDs().IDs {
		var s strings.Builder
		for _, e := range p.FindAll(model.NSW, "t") {
			s.WriteString(e.Text())
		}
		if s.String() == text {
			return id.ID
		}
	}
	t.Fatalf("no paragraph %q", text)
	return ""
}

// TestMadeAndDeletedBareRoot: in a document whose root declares neither
// w14 nor r, or w14 without an mc:Ignorable list, a plan that makes something needing a root declaration (a
// paragraph's w14:paraId and the mc:Ignorable entry with it, a header
// reference's r:id) and deletes it again is a no-op (docs/contract.md
// §4; docs/design.md R2(a)): the declarations go with what needed them.
func TestMadeAndDeletedBareRoot(t *testing.T) {
	final := new(ops.SectionAddress("section:final"))
	kind := func(k string) *ops.ChromeKind { return new(ops.ChromeKind(k)) }
	both, direct := []string{"track", "direct"}, []string{"direct"}
	for _, c := range []struct {
		name  string
		modes []string
		specs func(id string) []ops.Spec
	}{
		{"paragraph", both, func(id string) []ops.Spec {
			return []ops.Spec{
				&ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "before", HTML: ops.ParagraphContent{Items: []string{"new"}}, Alias: new("n")},
				&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}
		}},
		{"equation", direct, func(id string) []ops.Spec {
			return []ops.Spec{
				&ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "before", HTML: ops.ParagraphContent{Items: []string{`<equation display="inline">x^2</equation>`}}, Alias: new("n")},
				&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}
		}},
		{"table", both, func(id string) []ops.Spec {
			return []ops.Spec{
				&ops.InsertTable{At: ops.ParagraphAddress(id), Position: "before", Rows: 2, Columns: 2, Alias: new("t")},
				&ops.DeleteTable{At: "$t"}}
		}},
		{"comment", both, func(id string) []ops.Spec {
			return []ops.Spec{
				&ops.CommentAdd{At: ops.ParagraphAddress(id), Text: "note"},
				&ops.CommentDelete{At: "comment:0"}}
		}},
		{"header", both, func(string) []ops.Spec {
			return []ops.Spec{&ops.SetHeader{At: *final, HTML: "<p>head</p>"}, &ops.ClearHeader{At: *final}}
		}},
		{"first page footer", both, func(string) []ops.Spec {
			return []ops.Spec{
				&ops.SetFooter{At: *final, Kind: kind("first"), HTML: "<p>foot</p>"},
				&ops.ClearFooter{At: *final, Kind: kind("first")}}
		}},
		{"hyperlink", direct, func(id string) []ops.Spec {
			return []ops.Spec{
				&ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "before", HTML: ops.ParagraphContent{Items: []string{`<a href="https://example.com/x">link</a>`}}, Alias: new("n")},
				&ops.ReplaceParagraph{At: "$n", HTML: "plain"},
				&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}
		}},
	} {
		for _, root := range []struct{ ns, body string }{{bareNS, bareBody}, {bareNS + w14NS, madeBody}} {
			for _, mode := range c.modes {
				path := writeDocxNS(t, root.ns, root.body)
				before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
				if err != nil {
					t.Fatal(err)
				}
				r := commit(t, path, planOf(t, path, mode, c.specs(paraIDOf(t, path, "Alpha one"))...))
				if r.Outcome != Committed {
					t.Errorf("%s %s %q: %s %+v", c.name, mode, root.ns, r.Outcome, r.Diagnostic)
					continue
				}
				if len(r.Parts) != 0 || len(r.Changed) != 0 || len(r.Deleted) != 0 {
					t.Errorf("%s %s %q: not a no-op: parts %v changed %v deleted %v", c.name, mode, root.ns, r.Parts, r.Changed, r.Deleted)
				}
				after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
				if err != nil {
					t.Fatal(err)
				}
				if !bytes.Equal(before, after) {
					t.Errorf("%s %s %q: the file was written", c.name, mode, root.ns)
				}
			}
		}
	}
}

// TestMadeAndKeptBareRoot: what the plan made and keeps still has the
// declarations it needs, and a document that already declares w14 keeps
// its declaration, made and deleted or not.
func TestMadeAndKeptBareRoot(t *testing.T) {
	path := writeDocxNS(t, bareNS, bareBody)
	id := paraIDOf(t, path, "Alpha one")
	r := commit(t, path, planOf(t, path, "direct",
		&ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "before", HTML: ops.ParagraphContent{Items: []string{"new"}}, Alias: new("n")},
		&ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "before", HTML: ops.ParagraphContent{Items: []string{"kept"}}, Alias: new("k")},
		&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	got := documentXML(t, path)
	for _, want := range []string{`xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"`, `mc:Ignorable="w14"`, `>kept<`} {
		if !strings.Contains(got, want) {
			t.Errorf("the document lacks %s:\n%s", want, got)
		}
	}

	path = writeDocxNS(t, nsDecl, madeBody)
	before := documentXML(t, path)
	root := before[:strings.Index(before, "<w:body>")]
	r = commit(t, path, planOf(t, path, "direct",
		&ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{"kept"}}},
		&ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{"new"}}, Alias: new("n")},
		&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	if got := documentXML(t, path); !strings.HasPrefix(got, root) {
		t.Errorf("the root changed:\n got %s\nwant %s", got[:strings.Index(got, "<w:body>")], root)
	}
}
