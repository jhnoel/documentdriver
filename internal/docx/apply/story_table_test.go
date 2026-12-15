package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// storyTableStart is the first paragraph of the headers
// TestStoryTableKept writes: this paragraph, a table, then
// storyKeepEnd.
const storyTableStart = `<w:p><w:r><w:t>start line</w:t></w:r></w:p>`

// storyTableField is a header table with a page number field in its
// cell: a placeholder read shows inside the table.
const storyTableField = `<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>` +
	`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">cell </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:tc></w:tr></w:tbl>`

// storyTableMessage is header.set's refusal of a table changed, added,
// moved or left out (ruling B40).
const storyTableMessage = "header.set does not change a table: send the table back as read shows it, with the same paragraphs before it"

// readTable matches a top-level table of read's markup.
var readTable = regexp.MustCompile(`(?s)<table[ >].*?</table>`)

// TestStoryTableKept (ruling B40): a header of a paragraph, a table and
// a paragraph is paired block by block, for a plain table and one whose
// cell holds a placeholder. A word changed in the first paragraph is
// applied in both modes, the table's bytes unchanged, the parts and
// changed as the same edit gives in a header without the table; a
// cell's text changed, the table left out (which direct mode used to
// apply, deleting the table), a second table added, the table moved
// after the last paragraph, or a paragraph added before it is refused
// operation_failed at ops[0].html with the table message; read's own
// markup writes nothing.
func TestStoryTableKept(t *testing.T) {
	// The same edit in a header without a table: what changed and parts
	// the edit gives by the existing rules.
	plain := storyKeepDocx(t, storyTableStart)
	plainEdit := strings.Replace(storyMarkups(t, plain)[1]["header default"], "start line", "start row", 1)
	want := map[string]*Result{}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, plain)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", plainEdit)), Options{View: viewOpt})
		if err != nil || r.Outcome == Rejected {
			t.Fatalf("%s: the edit without a table: %v %+v", mode, err, r.Diagnostic)
		}
		want[mode] = r
	}
	for _, table := range []string{storyTable, storyTableField} {
		in := storyKeepDocx(t, storyTableStart+table)
		header := storyMarkups(t, in)[1]["header default"]
		shown := readTable.FindString(header)
		if shown == "" || !strings.Contains(header, "start line") {
			t.Fatalf("read shows no table after the first paragraph:\n%s", header)
		}
		refusals := []struct{ name, html string }{
			{"a cell's text changed", strings.Replace(header, ">cell", ">cells", 1)},
			{"the table left out", strings.Replace(header, shown, "", 1)},
			{"a second table added", strings.Replace(header, shown, shown+shown, 1)},
			{"the table moved after the last paragraph", strings.Replace(header, shown, "", 1) + shown},
			{"a paragraph added before the table", strings.Replace(header, shown, "<p>new</p>"+shown, 1)},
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

			edited := strings.Replace(header, "start line", "start row", 1)
			path = laws.Private(t, in)
			r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", edited)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome == Rejected {
				t.Errorf("%s: a word beside the table refused: %+v", mode, r.Diagnostic)
			} else {
				out := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
				if !strings.Contains(out, table+storyKeepEnd+`</w:hdr>`) || strings.Contains(out, "start line") {
					t.Errorf("%s: want the first paragraph edited, the table and the last paragraph as they were:\n%s", mode, out)
				}
				if !slices.Equal(r.Parts, want[mode].Parts) || !slices.Equal(r.Changed, want[mode].Changed) {
					t.Errorf("%s: wrote %v, changed %v; want %v, %v as without the table", mode, r.Parts, r.Changed, want[mode].Parts, want[mode].Changed)
				}
				if mode == laws.Direct {
					after := filepath.Join(t.TempDir(), "out.docx")
					if err := os.WriteFile(after, r.Snapshot, 0o600); err != nil {
						t.Fatal(err)
					}
					if got := storyMarkups(t, after)[1]["header default"]; got != edited {
						t.Errorf("direct: read after shows\n%s\nwant\n%s", got, edited)
					}
				}
			}
			for _, row := range refusals {
				path = laws.Private(t, in)
				r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", row.html)), Options{View: viewOpt})
				if err != nil {
					t.Fatal(err)
				}
				if r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].html" || r.Diagnostic.Message != storyTableMessage {
					t.Errorf("%s, %s: %v %+v; want operation_failed at ops[0].html: %s", mode, row.name, r.Outcome, r.Diagnostic, storyTableMessage)
				}
			}
		}
	}
}

// TestStoryTableUnpaired (ruling B40): a header holding a table whose
// first paragraph's placeholder is sent back in its last paragraph
// cannot be edited paragraph by paragraph, and a rebuild would lose the
// table: direct, it is refused operation_failed at ops[0].html; tracked,
// the placeholder guard refuses it first (refused_in_mode).
func TestStoryTableUnpaired(t *testing.T) {
	in := storyKeepDocx(t, `<w:p><w:r><w:t xml:space="preserve">start </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>`+storyTable)
	header := storyMarkups(t, in)[1]["header default"]
	ph := regexp.MustCompile(`<span[^>]*data-ref="opaque:1"[^>]*>[^<]*</span>`).FindString(header)
	edited := strings.Replace(strings.Replace(header, ph, "", 1), ">end<", ">end "+ph+"<", 1)
	if ph == "" || edited == header || !strings.Contains(header, "<table") {
		t.Fatalf("read shows no table and last paragraph:\n%s", header)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", edited)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if mode == laws.Track {
			if r.Outcome != Rejected || r.Diagnostic.Code != "refused_in_mode" {
				t.Errorf("track: %v %+v, want refused_in_mode", r.Outcome, r.Diagnostic)
			}
			continue
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].html" ||
			!strings.HasPrefix(r.Diagnostic.Message, "header.set keeps a story's table only while") {
			t.Errorf("%s: %v %+v, want the unpaired table refusal at ops[0].html", mode, r.Outcome, r.Diagnostic)
		}
	}
}
