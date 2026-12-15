package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// pageField is a PAGE field, a placeholder read shows as a span.
const pageField = `<w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple>`

// storyDeleteHeader is a header whose first paragraph, without a stored
// id, holds two fields (read shows opaque:1 and opaque:2) and whose
// second, with the stored id 2B3C4D5E, holds one (read shows
// 2B3C4D5E/opaque:1, story-wide opaque:3).
const storyDeleteHeader = `<w:p><w:r><w:t xml:space="preserve">Page </w:t></w:r>` + pageField + pageField + `</w:p>` +
	`<w:p w14:paraId="2B3C4D5E"><w:r><w:t xml:space="preserve">Sheet </w:t></w:r>` + pageField + `</w:p>`

// TestStoryDeleteReadForm (ruling B42): header.set's delete takes each
// placeholder's address exactly as read shows it, in both modes:
// 2B3C4D5E/opaque:1 in the addressed paragraph and the story-wide
// opaque:1 and opaque:2 in the paragraph without an id are removed and
// listed in deleted as sent; the addressed placeholder's story-wide
// number (opaque:3) is not_found at its delete index, the message
// giving read's form; an address of another story's paragraph (the
// body's image, 1A2B3C4D/opaque:1) is not_found.
func TestStoryDeleteReadForm(t *testing.T) {
	in := imageDocx(t, storyDeleteHeader)
	header := storyMarkups(t, in)[1]["header default"]
	for _, ref := range []string{`data-ref="opaque:1"`, `data-ref="opaque:2"`, `data-ref="2B3C4D5E/opaque:1"`} {
		if !strings.Contains(header, ref) {
			t.Fatalf("read does not show %s:\n%s", ref, header)
		}
	}
	html := `<p>Page</p><p>Sheet</p><p>end</p>`
	run := func(mode string, del ...string) *Result {
		t.Helper()
		path := laws.Private(t, in)
		op := `[{"op":"header.set","at":"section:1","html":` + jsonString(html) + `,"delete":["` + strings.Join(del, `","`) + `"]}]`
		r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		return r
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		want := []string{"opaque:1", "opaque:2", "2B3C4D5E/opaque:1"}
		r := run(mode, want...)
		if r.Outcome == Rejected {
			t.Errorf("%s: read's forms refused: %+v", mode, r.Diagnostic)
		} else {
			for _, w := range want {
				if !slices.Contains(r.Deleted, w) {
					t.Errorf("%s: deleted %v, want %s", mode, r.Deleted, w)
				}
			}
			if out := string(zipEntries(t, r.Snapshot)["word/header1.xml"]); mode == laws.Direct && strings.Contains(out, "PAGE") {
				t.Errorf("%s: a field stayed:\n%s", mode, out)
			}
		}
		for _, row := range []struct{ name, bad, msg string }{
			{"story-wide number of an addressed placeholder", "opaque:3", "2B3C4D5E/opaque:1"},
			{"another story's paragraph", "1A2B3C4D/opaque:1", ""},
		} {
			r := run(mode, "opaque:1", "opaque:2", row.bad)
			d := r.Diagnostic
			if r.Outcome != Rejected || d.Code != "not_found" || d.Path != "ops[0].delete[2]" || !strings.Contains(d.Message, row.msg) {
				t.Errorf("%s, %s: %v %+v; want not_found at ops[0].delete[2] naming %q", mode, row.name, r.Outcome, d, row.msg)
			}
		}
	}
}

// TestStoryDeleteTabled (T38 chunk 1's open question 3): a placeholder
// inside a table the html sends back as read shows it, listed in
// delete, is refused invalid_operation at its delete index, in both
// modes, with a message saying the table is kept as sent, its content
// included, not that the placeholder was "both sent back in html and
// listed in delete".
func TestStoryDeleteTabled(t *testing.T) {
	in := imageDocx(t, storyTableStart+imageTable)
	header := storyMarkups(t, in)[1]["header default"]
	if !strings.Contains(header, `data-ref="opaque:1"`) || !strings.Contains(header, "<table") {
		t.Fatalf("read shows no placeholder in a table:\n%s", header)
	}
	want := "delete lists opaque:1, which is inside a table the html sends back: header.set keeps a table as read shows it, its content included, and does not change it; leave opaque:1 out of delete"
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		op := `[{"op":"header.set","at":"section:1","html":` + jsonString(header) + `,"delete":["opaque:1"]}]`
		r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		d := r.Diagnostic
		if r.Outcome != Rejected || d.Code != "invalid_operation" || d.Path != "ops[0].delete[0]" || d.Message != want {
			t.Errorf("%s: %v %+v; want invalid_operation at ops[0].delete[0]: %s", mode, r.Outcome, d, want)
		}
	}
}
