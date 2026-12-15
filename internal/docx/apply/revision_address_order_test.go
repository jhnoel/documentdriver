package apply

import (
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// One resolver (revisionAt) over read's list in story order: the body,
// the headers and footers, then the notes read shows. A note revision
// whose id an earlier story already holds has no number (ruling Q1 (c)),
// so a body revision and a numbered note revision never share a number,
// and the only way one address names two revisions is two in the same
// story (ambiguous).

// sameIDMarks are the words of sameIDDocx that can be tracked
// insertions: BODYA in the body, NOTEA and NOTEB in footnote 1, NOTEC in
// footnote 2.
var sameIDMarks = map[string]string{"BODYA": "word/document.xml", "NOTEA": "word/footnotes.xml", "NOTEB": "word/footnotes.xml", "NOTEC": "word/footnotes.xml"}

// sameIDDocx writes a document create makes with one body paragraph
// referencing footnotes 1 and 2, in which each word of ids
// (sameIDMarks) is a tracked insertion by X with that w:id, and returns
// its path.
func sameIDDocx(t *testing.T, ids map[string]string) string {
	t.Helper()
	mark := `<opaque data-ref="opaque:1" data-kind="note-mark"></opaque>`
	b, err := create.Build(`<p>Body BODYA and<sup data-note="footnote" data-note-id="1"><a>1</a></sup> more<sup data-note="footnote" data-note-id="2"><a>2</a></sup>.</p>` +
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p data-style="FootnoteText">` + mark + ` One NOTEA and NOTEB.</p></div>` +
		`<div data-note-body="footnote" data-note-id="2"><p data-style="FootnoteText">` + mark + ` Two NOTEC.</p></div></aside>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "made.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	var members []opc.ZipMember
	for _, name := range slices.Sorted(maps.Keys(parts)) {
		body := string(parts[name])
		for word, id := range ids {
			if "/"+sameIDMarks[word] == name {
				ins := `</w:t></w:r><w:ins w:id="` + id + `" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t>` + word + `</w:t></w:r></w:ins><w:r><w:t xml:space="preserve">`
				if strings.Count(body, word) != 1 {
					t.Fatalf("%s holds %s %d times", name, word, strings.Count(body, word))
				}
				body = strings.Replace(body, word, ins, 1)
			}
		}
		members = append(members, opc.ZipMember{Name: strings.TrimPrefix(name, "/"), Body: body})
	}
	out, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// stillTracked reports whether word is still inside its tracked
// insertion in the document at path.
func stillTracked(t *testing.T, path, word string) bool {
	t.Helper()
	return strings.Contains(partXML(t, path, sameIDMarks[word]), `<w:t>`+word+`</w:t></w:r></w:ins>`)
}

// TestRevisionAddressStoryOrder pins the order read numbers and the
// resolver searches: a body revision and a footnote revision with the
// same id show the number on the body's (the footnote's has none, and is
// not listed), and revision:N settles the body's; two footnotes with the
// same id show it on the first footnote's; two revisions with one id in
// the same note are both listed, so the address is ambiguous; an id only
// a shown note holds resolves there.
func TestRevisionAddressStoryOrder(t *testing.T) {
	for _, c := range []struct {
		name    string
		ids     map[string]string
		number  string
		listed  []string // the parts of the list entries with that number ("" the body)
		markup  []string // substrings of read's markup
		settled string   // the word accept revision:number settles; "" ambiguous
	}{
		{"body then note", map[string]string{"BODYA": "5", "NOTEA": "5"}, "5", []string{""},
			[]string{`<ins data-revision="5" data-author="X">BODYA</ins>`, `<ins data-author="X">NOTEA</ins>`}, "BODYA"},
		{"note then later note", map[string]string{"NOTEA": "5", "NOTEC": "5"}, "5", []string{"word/footnotes.xml"},
			[]string{`<ins data-revision="5" data-author="X">NOTEA</ins>`, `<ins data-author="X">NOTEC</ins>`}, "NOTEA"},
		{"one note twice", map[string]string{"NOTEA": "5", "NOTEB": "5"}, "5", []string{"word/footnotes.xml", "word/footnotes.xml"},
			[]string{`<ins data-revision="5" data-author="X">NOTEA</ins>`, `<ins data-revision="5" data-author="X">NOTEB</ins>`}, ""},
		{"note only", map[string]string{"BODYA": "5", "NOTEA": "6"}, "6", []string{"word/footnotes.xml"},
			[]string{`<ins data-revision="5" data-author="X">BODYA</ins>`, `<ins data-revision="6" data-author="X">NOTEA</ins>`}, "NOTEA"},
	} {
		t.Run(c.name, func(t *testing.T) {
			src := sameIDDocx(t, c.ids)
			markup := readMarkup(t, src)
			for _, m := range c.markup {
				if !strings.Contains(markup, m) {
					t.Errorf("markup lacks %s:\n%s", m, markup)
				}
			}
			_, list, ok := readRevisionLaws(t, mustRead(t, src))
			if !ok {
				t.Fatal("read refuses the document")
			}
			var listed []string
			for _, e := range list {
				if e.number == c.number {
					listed = append(listed, e.part)
				}
			}
			if !slices.Equal(listed, c.listed) {
				t.Errorf("revision:%s listed in %q, want %q", c.number, listed, c.listed)
			}
			if c.settled == "" {
				for _, op := range []string{"accept", "reject", "convert_to_formatting"} {
					if d := refusedAt(t, src, "direct", atRevision(op, c.number)); d.Code != "ambiguous" || d.Path != "ops[0].at" {
						t.Errorf("%s revision:%s: %s at %s (%s), want ambiguous at ops[0].at", op, c.number, d.Code, d.Path, d.Message)
					}
				}
				return
			}
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, "direct", atRevision("accept", c.number)))
			if r.Outcome != Committed {
				t.Fatalf("accept revision:%s: %s %+v", c.number, r.Outcome, r.Diagnostic)
			}
			if want := "/" + sameIDMarks[c.settled]; !slices.Equal(r.Parts, []string{want}) {
				t.Errorf("accept revision:%s: parts %v, want [%s]", c.number, r.Parts, want)
			}
			for word := range c.ids {
				if got, want := stillTracked(t, path, word), word != c.settled; got != want {
					t.Errorf("accept revision:%s: %s still tracked %v, want %v", c.number, word, got, want)
				}
			}
		})
	}
}
