package apply

import (
	"bytes"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// madeBody is a document with two body paragraphs and a one-row,
// two-column table, and no comment, header, footer or settings part.
const madeBody = `<w:p w14:paraId="0000000A"><w:r><w:t>Alpha one</w:t></w:r></w:p>` +
	`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/><w:gridCol w:w="100"/></w:tblGrid>` +
	`<w:tr><w:tc><w:p w14:paraId="0000000B"><w:r><w:t>c1</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:p w14:paraId="0000000D"><w:r><w:t>c2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
	`<w:p w14:paraId="0000000C"><w:r><w:t>Gamma</w:t></w:r></w:p>`

// madeNS declares the relationships namespace on the root, as Word
// does: a plan that has to declare a namespace on the root for content
// it then deletes leaves the declaration (docs/design.md, Made and
// deleted).
const madeNS = ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"`

// TestMadeAndDeleted: a plan that makes something and removes it again
// is a no-op (docs/contract.md §4): no parts, changed or deleted, the
// file not written. One row per pair of operations, in each mode the
// first operation takes (track refuses some; those rows are direct only).
func TestMadeAndDeleted(t *testing.T) {
	final := new(ops.SectionAddress("section:final"))
	kind := func(k string) *ops.ChromeKind { return new(ops.ChromeKind(k)) }
	both, direct := []string{"track", "direct"}, []string{"direct"}
	for _, c := range []struct {
		name  string
		modes []string
		specs []ops.Spec
	}{
		{"section boundary", direct, []ops.Spec{
			&ops.SetSectionBoundary{At: "0000000A"},
			&ops.SetSectionBoundary{At: "0000000A", Remove: true}}},
		{"comment", both, []ops.Spec{
			&ops.CommentAdd{At: "0000000A", Text: "note"},
			&ops.CommentDelete{At: "comment:0"}}},
		{"comment with reply", both, []ops.Spec{
			&ops.CommentAdd{At: "0000000A", Text: "note"},
			&ops.CommentReply{At: "comment:0", Text: "reply"},
			&ops.CommentDelete{At: "comment:0"}}},
		{"header", both, []ops.Spec{
			&ops.SetHeader{At: *final, HTML: "<p>head</p>"},
			&ops.ClearHeader{At: *final}}},
		{"first page header", both, []ops.Spec{
			&ops.SetHeader{At: *final, Kind: kind("first"), HTML: "<p>head</p>"},
			&ops.ClearHeader{At: *final, Kind: kind("first")}}},
		{"footer", both, []ops.Spec{
			&ops.SetFooter{At: *final, HTML: "<p>foot</p>"},
			&ops.ClearFooter{At: *final}}},
		{"even page header", direct, []ops.Spec{
			&ops.SetHeader{At: *final, Kind: kind("even"), HTML: "<p>head</p>"},
			&ops.ClearHeader{At: *final, Kind: kind("even")}}},
		{"first page footer", both, []ops.Spec{
			&ops.SetFooter{At: *final, Kind: kind("first"), HTML: "<p>foot</p>"},
			&ops.ClearFooter{At: *final, Kind: kind("first")}}},
		{"first page", both, []ops.Spec{
			&ops.SetFirstPageMode{Enabled: true},
			&ops.SetFirstPageMode{Enabled: false}}},
		{"even and odd headers", direct, []ops.Spec{
			&ops.SetEvenAndOddHeaders{EvenAndOdd: true},
			&ops.SetEvenAndOddHeaders{EvenAndOdd: false}}},
		{"hyperlink", direct, []ops.Spec{
			&ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{`<a href="https://example.com/x">link</a>`}}, Alias: new("n")},
			&ops.ReplaceParagraph{At: "$n", HTML: "plain"},
			&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}},
		{"header with a hyperlink", both, []ops.Spec{
			&ops.SetHeader{At: *final, HTML: `<p><a href="https://example.com/x">link</a></p>`},
			&ops.ClearHeader{At: *final}}},
		{"paragraph", both, []ops.Spec{
			&ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{"new"}}, Alias: new("n")},
			&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}},
		{"equation", direct, []ops.Spec{
			&ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{`<equation display="inline">x^2</equation>`}}, Alias: new("n")},
			&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}}},
		{"table", both, []ops.Spec{
			&ops.InsertTable{At: "0000000A", Position: "after", Rows: 2, Columns: 2, Alias: new("t")},
			&ops.DeleteTable{At: "$t"}}},
		{"row", both, []ops.Spec{
			&ops.InsertRows{At: "table:1/row:1", Position: "after", Count: 1},
			&ops.DeleteRows{At: "table:1/row:2", Count: 1}}},
		{"column", direct, []ops.Spec{
			&ops.InsertColumns{At: "table:1/column:1", Position: "after", Count: 1},
			&ops.DeleteColumns{At: "table:1/column:2", Count: 1}}},
		{"bookmark", both, []ops.Spec{
			&ops.BookmarkAdd{At: "0000000A", Name: "Mark"},
			&ops.BookmarkDelete{At: "bookmark:Mark"}}},
		{"text", both, []ops.Spec{
			&ops.InsertText{At: "0000000A", Position: "after", With: new("zz")},
			&ops.ReplaceText{At: "0000000A", Select: "zz", With: ""}}},
	} {
		for _, mode := range c.modes {
			path := writeDocxNS(t, nsDecl+madeNS, madeBody)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			r := commit(t, path, planOf(t, path, mode, c.specs...))
			if r.Outcome != Committed {
				t.Errorf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
				continue
			}
			if len(r.Parts) != 0 || len(r.Changed) != 0 || len(r.Deleted) != 0 || r.Snapshot != nil {
				t.Errorf("%s %s: not a no-op: parts %v changed %v deleted %v", c.name, mode, r.Parts, r.Changed, r.Deleted)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(before, after) {
				t.Errorf("%s %s: the file was written", c.name, mode)
			}
		}
	}
}

// TestMadeAndDeletedKeeps: what the input had, and what an operation
// asked for itself, stays when a later operation deletes what needed it:
// an input w:pPr left empty by removing its section break, a first-page
// setting or even-page headers turned on by their own operation, and
// the input's w:titlePg once its first-page header goes.
func TestMadeAndDeletedKeeps(t *testing.T) {
	final := new(ops.SectionAddress("section:final"))
	kind := func(k string) *ops.ChromeKind { return new(ops.ChromeKind(k)) }
	boundary := `<w:p w14:paraId="0000000A"><w:pPr><w:sectPr><w:pgSz w:w="100" w:h="200"/></w:sectPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000C"><w:r><w:t>c</w:t></w:r></w:p>`
	for _, c := range []struct {
		name, body, mode string
		specs            []ops.Spec
		part, want       string
	}{
		{"input pPr", boundary, "direct", []ops.Spec{&ops.SetSectionBoundary{At: "0000000A", Remove: true}},
			"word/document.xml", `<w:p w14:paraId="0000000A"><w:pPr></w:pPr>`},
		{"first page asked for", madeBody, "direct", []ops.Spec{
			&ops.SetFirstPageMode{Enabled: true},
			&ops.SetHeader{At: *final, Kind: kind("first"), HTML: "<p>head</p>"},
			&ops.ClearHeader{At: *final, Kind: kind("first")}},
			"word/document.xml", `<w:titlePg w:val="1"/>`},
		{"first page asked for, tracked", madeBody, "track", []ops.Spec{
			&ops.SetFirstPageMode{Enabled: true},
			&ops.SetHeader{At: *final, Kind: kind("first"), HTML: "<p>head</p>"},
			&ops.ClearHeader{At: *final, Kind: kind("first")}},
			"word/document.xml", `<w:titlePg w:val="1"/>`},
		{"even pages asked for", madeBody, "direct", []ops.Spec{
			&ops.SetEvenAndOddHeaders{EvenAndOdd: true},
			&ops.SetHeader{At: *final, Kind: kind("even"), HTML: "<p>head</p>"},
			&ops.ClearHeader{At: *final, Kind: kind("even")}},
			"word/settings.xml", `<w:evenAndOddHeaders/>`},
		{"first page asked for later", madeBody, "direct", []ops.Spec{
			&ops.SetHeader{At: *final, Kind: kind("first"), HTML: "<p>head</p>"},
			&ops.SetFirstPageMode{Enabled: true},
			&ops.ClearHeader{At: *final, Kind: kind("first")}},
			"word/document.xml", `<w:titlePg/>`},
		{"even pages asked for later", madeBody, "direct", []ops.Spec{
			&ops.SetHeader{At: *final, Kind: kind("even"), HTML: "<p>head</p>"},
			&ops.SetEvenAndOddHeaders{EvenAndOdd: true},
			&ops.ClearHeader{At: *final, Kind: kind("even")}},
			"word/settings.xml", `<w:evenAndOddHeaders/>`},
		{"first page footer left", madeBody, "direct", []ops.Spec{
			&ops.SetHeader{At: *final, Kind: kind("first"), HTML: "<p>head</p>"},
			&ops.SetFooter{At: *final, Kind: kind("first"), HTML: "<p>foot</p>"},
			&ops.ClearHeader{At: *final, Kind: kind("first")}},
			"word/document.xml", `<w:titlePg/>`},
	} {
		path := writeDocx(t, c.body)
		r := commit(t, path, planOf(t, path, c.mode, c.specs...))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		if got := string(zipEntries(t, b)[c.part]); !strings.Contains(got, c.want) {
			t.Errorf("%s: %s lacks %s:\n%s", c.name, c.part, c.want, got)
		}
	}
}

// TestUnusedInputRelationshipStays: a relationship the input already
// had stays though nothing names it (a header part whose reference an
// earlier plan removed), when a plan changes the relationships part it
// is in; only what the plan added is dropped.
func TestUnusedInputRelationshipStays(t *testing.T) {
	final := new(ops.SectionAddress("section:final"))
	path := writeDocxNS(t, nsDecl+madeNS, madeBody)
	for _, specs := range [][]ops.Spec{
		{&ops.SetHeader{At: *final, HTML: "<p>head</p>"}},
		{&ops.ClearHeader{At: *final}},
		{&ops.CommentAdd{At: "0000000A", Text: "note"}},
	} {
		if r := commit(t, path, planOf(t, path, "direct", specs...)); r.Outcome != Committed {
			t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
		}
	}
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	z := zipEntries(t, b)
	if rels := string(z["word/_rels/document.xml.rels"]); !strings.Contains(rels, "header1.xml") || z["word/header1.xml"] == nil {
		t.Errorf("the input's header relationship or part went:\n%s", rels)
	}
}
