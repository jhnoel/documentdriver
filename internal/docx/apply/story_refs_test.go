package apply

import (
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestStoryRefsDelete (R4): a header field in a paragraph read
// addresses shows as 1A2B3C4D/opaque:1; header.set's delete names it by
// that address (ruling B42; its story-wide address opaque:1 is
// not_found, TestStoryDeleteReadForm), the field goes, and the result's deleted lists it as read
// showed it. Sending it back by that story-wide address is refused: the
// html takes back what read shows.
func TestStoryRefsDelete(t *testing.T) {
	in := storyKeepDocx(t, `<w:p w14:paraId="1A2B3C4D"><w:r><w:t xml:space="preserve">Page </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>`)
	header := storyMarkups(t, in)[1]["header default"]
	if !strings.Contains(header, `data-ref="1A2B3C4D/opaque:1"`) {
		t.Fatalf("read does not address the field by its paragraph:\n%s", header)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		op := `[{"op":"header.set","at":"section:1","html":"<p>Page</p><p>end</p>","delete":["1A2B3C4D/opaque:1"]}]`
		r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: delete refused: %+v", mode, r.Diagnostic)
		}
		if !slices.Contains(r.Deleted, "1A2B3C4D/opaque:1") {
			t.Errorf("%s: deleted %v, want 1A2B3C4D/opaque:1", mode, r.Deleted)
		}
		out := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
		if mode == laws.Direct && strings.Contains(out, "PAGE") {
			t.Errorf("%s: the field stayed:\n%s", mode, out)
		}

		path = laws.Private(t, in)
		wide := strings.Replace(header, `data-ref="1A2B3C4D/opaque:1"`, `data-ref="opaque:1"`, 1)
		r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", wide)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected {
			t.Errorf("%s: the field sent back as opaque:1 %v, want refused", mode, r.Outcome)
		}
	}
}

// storyTable is a header table whose markup read gives a style
// attribute (its width).
const storyTable = `<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>` +
	`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>`

// TestStoryTableSentBack (R2, R4): read's own markup of a header holding
// a table (a <table style> header.set's html otherwise refuses) writes
// nothing, in both modes; the same markup with a word changed in the
// paragraph after the table is applied, the table kept as it was
// (ruling B40, which replaced the refusal of any edit to such a story).
func TestStoryTableSentBack(t *testing.T) {
	in := storyKeepDocx(t, storyTable)
	header := storyMarkups(t, in)[1]["header default"]
	if !strings.Contains(header, "<table style=") {
		t.Fatalf("read shows no table style:\n%s", header)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", header)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || len(r.Parts) != 0 {
			t.Errorf("%s: read's own markup %v %v %+v, want nothing written", mode, r.Outcome, r.Parts, r.Diagnostic)
		}
		path = laws.Private(t, in)
		edited := strings.Replace(header, ">end<", ">fin<", 1)
		r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", edited)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Errorf("%s: a word changed after the table refused: %+v", mode, r.Diagnostic)
			continue
		}
		if out := string(zipEntries(t, r.Snapshot)["word/header1.xml"]); !strings.Contains(out, storyTable+"<w:p>") || !strings.Contains(out, ">fin<") {
			t.Errorf("%s: a word changed after the table, want the table kept:\n%s", mode, out)
		}
	}
}

// TestStorySentBackFirstPage (R2): read's own markup of a section's first
// page header sent back while the section's title page is off is no
// no-op: header.set of kind first turns the title page on, so the main
// document is written (w:titlePg), in both modes.
func TestStorySentBackFirstPage(t *testing.T) {
	in := storyKeepDocx(t, `<w:p><w:r><w:t>first</w:t></w:r></w:p>`)
	b, err := os.ReadFile(in) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, b)
	var members []opc.ZipMember
	for _, name := range slices.Sorted(maps.Keys(entries)) {
		body := string(entries[name])
		if name == "word/document.xml" {
			body = strings.Replace(body, `w:type="default"`, `w:type="first"`, 1)
		}
		members = append(members, opc.ZipMember{Name: name, Body: body})
	}
	out, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	in = filepath.Join(t.TempDir(), "first.docx")
	if err := os.WriteFile(in, out, 0o600); err != nil {
		t.Fatal(err)
	}
	header := storyMarkups(t, in)[1]["header first"]
	if header == "" {
		t.Fatal("read shows no first page header")
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "first", header)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected || !slices.Contains(r.Parts, "/word/document.xml") ||
			!strings.Contains(string(zipEntries(t, r.Snapshot)["word/document.xml"]), "titlePg") {
			t.Errorf("%s: %v %v %+v, want the title page turned on", mode, r.Outcome, r.Parts, r.Diagnostic)
		}
	}
}
