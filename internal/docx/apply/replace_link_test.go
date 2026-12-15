package apply

import (
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// linkParagraphs are the paragraphs of the link fixture, as create
// builds them and read shows them: text before a link, a link before
// text, a link between text with a second link, and a link alone.
var linkParagraphs = []string{
	`Head <a href="http://h.example/">link</a>`,
	`<a href="http://h.example/">link</a> tail`,
	`Before <a href="http://h.example/">one</a> mid <a href="http://o.example/">two</a> end`,
	`<a href="http://o.example/">alone</a>`,
}

// linkDoc writes the link fixture and returns its path with the address
// read shows for each of linkParagraphs, in order.
func linkDoc(t *testing.T) (string, []string) {
	t.Helper()
	out, err := create.Build("<p>" + strings.Join(linkParagraphs, "</p><p>") + "</p>")
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "links.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	ids, els := paragraphElements(readMarkup(t, path))
	if len(ids) != len(linkParagraphs) {
		t.Fatalf("the fixture reads as %d paragraphs, want %d", len(ids), len(linkParagraphs))
	}
	for i, id := range ids {
		if want := `<p id="` + id + `">` + linkParagraphs[i] + `</p>`; els[id] != want {
			t.Fatalf("paragraph %d reads %s, want %s", i, els[id], want)
		}
	}
	return path, ids
}

// linkOpen matches the start tag of a link in read's markup.
var linkOpen = regexp.MustCompile(`<a href="[^"]*">`)

// TestReplaceLinkLaws runs paragraph.replace's value laws (direct mode)
// on the link fixture with a change inside a link: read's markup sent
// back writes nothing, a word put at the start of a paragraph's first
// link reads back as that one link holding it (never as a link of the
// new word beside the old link), the other paragraphs stay, and the plan
// is atomic and sequences.
func TestReplaceLinkLaws(t *testing.T) {
	path, _ := linkDoc(t)
	s := replaceValueSuite()
	s.Name = "paragraph.replace in a link"
	s.Vary = func(_ *rand.Rand, _ laws.Target, cur string) string {
		loc := linkOpen.FindStringIndex(cur)
		if loc == nil {
			return strings.Replace(cur, ">", ">Q", 1)
		}
		return cur[:loc[1]] + "new " + cur[loc[1]:]
	}
	var rep laws.Report
	s.Check(t, path, 1, &rep)
	if rep.IdentityPlans != 1 || rep.InverseOK < len(linkParagraphs) || rep.SequencePairs == 0 {
		t.Errorf("laws exercised too little: %s", rep)
	}
	t.Logf("paragraph.replace in a link: %s", rep)
}

// bodyParagraph matches paragraph id's element in a document part.
func bodyParagraph(doc, id string) string {
	return regexp.MustCompile(`<w:p w14:paraId="` + id + `".*?</w:p>`).FindString(doc)
}

// emptyLink matches a w:hyperlink with no content.
var emptyLink = regexp.MustCompile(`<w:hyperlink [^>]*(?:/>|>\s*</w:hyperlink>)`)

// TestReplaceLinkText: text added inside a link the html keeps goes into
// that same w:hyperlink, in either mode. Directly, read shows one link
// holding the new text; tracked, the paragraph holds the one hyperlink
// with the inserted run inside it, accepting reads as the html and
// rejecting as the input, and neither leaves an empty link. A link the
// html drops or adds leaves no empty link after accepting or rejecting,
// and the final and original views show what accepting and rejecting
// leave.
func TestReplaceLinkText(t *testing.T) {
	src, ids := linkDoc(t)
	const h = `<a href="http://h.example/">`
	cases := []struct {
		name string
		at   int
		html string
		// links is how many w:hyperlink elements the tracked paragraph
		// holds.
		links int
	}{
		{"word at the link's start", 0, `Head ` + h + `new link</a>`, 1},
		{"word at the link's end", 0, `Head ` + h + `link more</a>`, 1},
		{"text before into the link", 0, h + `Head link</a>`, 1},
		{"word at the start of a leading link", 1, h + `new link</a> tail`, 1},
		{"text after a kept link", 1, h + `link</a> new tail`, 1},
		{"link text and the text after", 0, `Head ` + h + `link</a> tail`, 1},
		{"link dropped", 0, `Head link`, 1},
		{"link added", 0, `Head ` + h + `link</a> and <a href="http://n.example/">more</a>`, 2},
		{"first of two links", 2, `Before ` + h + `the one</a> mid <a href="http://o.example/">two</a> end`, 2},
	}
	for _, c := range cases {
		id := ids[c.at]
		want := `<p id="` + id + `">` + c.html + `</p>`
		orig := `<p id="` + id + `">` + linkParagraphs[c.at] + `</p>`
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, laws.Direct, replaceOp(id, c.html)))
		if r.Outcome != Committed {
			t.Fatalf("%s direct: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		if _, els := paragraphElements(readMarkup(t, path)); els[id] != want {
			t.Errorf("%s direct: reads\n%s\nwant\n%s\nxml %s", c.name, els[id], want, bodyParagraph(mainXML(t, path), id))
		}

		path = laws.Private(t, src)
		r = commit(t, path, opsText(t, path, laws.Track, replaceOp(id, c.html)))
		if r.Outcome != Committed {
			t.Fatalf("%s track: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		p := bodyParagraph(mainXML(t, path), id)
		if n := strings.Count(p, "<w:hyperlink "); n != c.links {
			t.Errorf("%s track: %d hyperlinks, want %d: %s", c.name, n, c.links, p)
		}
		for _, s := range []struct {
			accept bool
			want   string
		}{{true, want}, {false, orig}} {
			view := map[bool]string{true: "final", false: "original"}[s.accept]
			res, err := read.Read(mustRead(t, path), "document", view, read.Options{Equation: math.OMMLToLaTeX})
			if err != nil {
				t.Fatal(err)
			}
			m, _ := res.Object()["markup"].(string)
			if _, els := paragraphElements(m); els[id] != s.want {
				t.Errorf("%s track, %s view: reads\n%s\nwant\n%s", c.name, view, els[id], s.want)
			}
			out := filepath.Join(t.TempDir(), "settled.docx")
			if err := settleFile(path, out, s.accept); err != nil {
				t.Fatal(err)
			}
			if _, els := paragraphElements(readMarkup(t, out)); els[id] != s.want {
				t.Errorf("%s track, accept %v: reads\n%s\nwant\n%s\nxml %s", c.name, s.accept, els[id], s.want, bodyParagraph(mainXML(t, out), id))
			}
			if x := bodyParagraph(mainXML(t, out), id); emptyLink.MatchString(x) {
				t.Errorf("%s track, accept %v: an empty hyperlink is left: %s", c.name, s.accept, x)
			}
		}
	}
}
