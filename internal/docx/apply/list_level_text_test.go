package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// headerListDoc writes a document create made with one section, a header
// and two body paragraphs, and returns its path and the first
// paragraph's address.
func headerListDoc(t *testing.T) (string, string) {
	t.Helper()
	out, err := create.Build(`<section><header><p>h</p></header><p>a</p><p>b</p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "header.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path, markupIDs(t, path)[0]
}

// TestHeaderListLevelText (ruling B18): a list header.set makes takes its
// data-level-text as the level's text (read shows it back, the marker
// derived from it); data-marker is ignored; a data-list that is not a
// list number is refused at the attribute (ruling B19), as is a level
// text naming a level below the list's.
func TestHeaderListLevelText(t *testing.T) {
	in, _ := headerListDoc(t)
	setHeader := func(html string) string {
		return `[{"op":"header.set","at":"section:1","kind":"default","html":` + jsonString(html) + `}]`
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setHeader(`<ol data-level-text="(%1)"><li data-marker="9.">x</li><li>y</li></ol>`)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: refused: %+v", mode, r.Diagnostic)
		}
		numbering := string(zipEntries(t, r.Snapshot)["word/numbering.xml"])
		if !strings.Contains(numbering, `<w:lvlText w:val="(%1)"/>`) {
			t.Errorf("%s: the new list's level 0 text is not (%%1):\n%s", mode, numbering)
		}
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := os.WriteFile(out, r.Snapshot, 0o600); err != nil {
			t.Fatal(err)
		}
		m := readMarkup(t, out)
		if !strings.Contains(m, `data-level-text="(%1)"><li data-marker="(1)">`) || !strings.Contains(m, `<li data-marker="(2)">`) {
			t.Errorf("%s: read does not show the level text and its markers:\n%s", mode, m)
		}
	}
	for _, c := range []struct{ html, path, says string }{
		{`<ol data-list="07"><li>x</li></ol>`, "ops[0].html@data-list", "1 to 2147483647"},
		{`<ol data-list="a"><li>x</li></ol>`, "ops[0].html@data-list", "1 to 2147483647"},
		{`<ol data-level-text="%2."><li>x</li></ol>`, "ops[0].html@data-level-text", "%1 to %1"},
	} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, laws.Direct, setHeader(c.html)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != c.path || !strings.Contains(r.Diagnostic.Message, c.says) {
			t.Errorf("%s: %v %+v, want invalid_operation at %s saying %q", c.html, r.Outcome, r.Diagnostic, c.path, c.says)
		}
	}
}

// TestEmptyParagraphRunCSSOps (ruling B19 (ii)): run CSS on a paragraph
// with no content is refused in every op that takes paragraph html, at
// the field holding it, with the plan: paragraph.replace,
// paragraph.insert, a table.insert cell and header.set.
func TestEmptyParagraphRunCSSOps(t *testing.T) {
	in, id := headerListDoc(t)
	const empty = `<p style="font-weight:bold"></p>`
	for _, c := range []struct{ op, path string }{
		{`[{"op":"paragraph.replace","at":"` + id + `","html":` + jsonString(empty) + `}]`, "ops[0].html@style"},
		{`[{"op":"paragraph.insert","at":"` + id + `","position":"after","html":` + jsonString(empty) + `}]`, "ops[0].html@style"},
		{`[{"op":"table.insert","at":"` + id + `","position":"after","rows":1,"columns":2,"cells":[["a",` + jsonString(empty) + `]]}]`, "ops[0].cells[0][1]@style"},
		{`[{"op":"header.set","at":"section:1","kind":"default","html":` + jsonString(empty) + `}]`, "ops[0].html@style"},
	} {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, c.op), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != c.path || !strings.Contains(r.Diagnostic.Message, "font-weight") {
				t.Errorf("%s %s: %v %+v, want invalid_operation at %s naming font-weight", mode, c.op, r.Outcome, r.Diagnostic, c.path)
			}
		}
	}
}
