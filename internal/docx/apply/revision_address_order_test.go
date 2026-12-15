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
// the headers and footers, then the notes read shows. A revision whose id
// an earlier listed revision holds is numbered N~k (ruling B46), in the
// markup, in the list and for the resolver alike, so no address names
// two revisions.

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
// resolver counts (ruling B46): a body revision and a footnote revision
// with the same id are revision:5 (the body's) and revision:5~2 (the
// footnote's); two footnotes with one id are numbered in note order; two
// revisions with one id in the same note in their order there; an id
// only a shown note holds resolves there. Each number settles its own
// word alone.
func TestRevisionAddressStoryOrder(t *testing.T) {
	for _, c := range []struct {
		name    string
		ids     map[string]string
		numbers []string // listed numbers, in list order
		words   []string // the word each number is shown on and settles
	}{
		{"body then note", map[string]string{"BODYA": "5", "NOTEA": "5"}, []string{"5", "5~2"}, []string{"BODYA", "NOTEA"}},
		{"note then later note", map[string]string{"NOTEA": "5", "NOTEC": "5"}, []string{"5", "5~2"}, []string{"NOTEA", "NOTEC"}},
		{"one note twice", map[string]string{"NOTEA": "5", "NOTEB": "5"}, []string{"5", "5~2"}, []string{"NOTEA", "NOTEB"}},
		{"body and two notes", map[string]string{"BODYA": "5", "NOTEB": "5", "NOTEC": "5"}, []string{"5", "5~2", "5~3"}, []string{"BODYA", "NOTEB", "NOTEC"}},
		{"note only", map[string]string{"BODYA": "5", "NOTEA": "6"}, []string{"5", "6"}, []string{"BODYA", "NOTEA"}},
	} {
		t.Run(c.name, func(t *testing.T) {
			src := sameIDDocx(t, c.ids)
			markup := readMarkup(t, src)
			for i, n := range c.numbers {
				if m := `<ins data-revision="` + n + `" data-author="X">` + c.words[i] + `</ins>`; !strings.Contains(markup, m) {
					t.Errorf("markup lacks %s:\n%s", m, markup)
				}
			}
			if got := listedRevisionIDs(t, src); !slices.Equal(got, c.numbers) {
				t.Errorf("list %v, want %v", got, c.numbers)
			}
			for i, n := range c.numbers {
				path := laws.Private(t, src)
				r := commit(t, path, opsText(t, path, "direct", atRevision("accept", n)))
				if r.Outcome != Committed {
					t.Fatalf("accept revision:%s: %s %+v", n, r.Outcome, r.Diagnostic)
				}
				if want := "/" + sameIDMarks[c.words[i]]; !slices.Equal(r.Parts, []string{want}) {
					t.Errorf("accept revision:%s: parts %v, want [%s]", n, r.Parts, want)
				}
				for word := range c.ids {
					if got, want := stillTracked(t, path, word), word != c.words[i]; got != want {
						t.Errorf("accept revision:%s: %s still tracked %v, want %v", n, word, got, want)
					}
				}
			}
		})
	}
}
