package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// headerLinkDoc writes a document whose header paragraph 1A000001 is
// "Head " and a link to http://h.example/ by relationship rId90 of the
// header part, while rId90 of the main document part is a hyperlink to
// http://other.example/ (a link of the body), and returns its path. A
// header link's r:id means what the header's relationships say, never
// the main document's.
func headerLinkDoc(t *testing.T) string {
	t.Helper()
	out, err := create.Build(`<section data-section="1"><header><p>Head <a href="http://h.example/">link</a></p></header>` +
		`<p>Body <a href="http://other.example/">other</a></p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, out)
	rename := func(part, rels, target string) {
		t.Helper()
		x, r := string(entries[part]), string(entries[rels])
		i := strings.Index(r, `Target="`+target+`"`)
		if i < 0 {
			t.Fatalf("%s has no relationship to %s:\n%s", rels, target, r)
		}
		start := strings.LastIndex(r[:i], `Id="`) + len(`Id="`)
		id := r[start : start+strings.IndexByte(r[start:], '"')]
		if !strings.Contains(x, `r:id="`+id+`"`) {
			t.Fatalf("%s does not name %s", part, id)
		}
		entries[rels] = []byte(strings.Replace(r, `Id="`+id+`"`, `Id="rId90"`, 1))
		entries[part] = []byte(strings.Replace(x, `r:id="`+id+`"`, `r:id="rId90"`, 1))
	}
	rename("word/header1.xml", "word/_rels/header1.xml.rels", "http://h.example/")
	rename("word/document.xml", "word/_rels/document.xml.rels", "http://other.example/")
	const w14 = `xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
		` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14" `
	h := strings.Replace(string(entries["word/header1.xml"]), "<w:hdr ", "<w:hdr "+w14, 1)
	entries["word/header1.xml"] = []byte(strings.Replace(h, "<w:p>", `<w:p w14:paraId="1A000001">`, 1))
	names := []string{"[Content_Types].xml"}
	for name := range entries {
		if name != names[0] {
			names = append(names, name)
		}
	}
	slices.Sort(names[1:])
	members := make([]opc.ZipMember, len(names))
	for i, name := range names {
		members[i] = opc.ZipMember{Name: name, Body: string(entries[name])}
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "headerlink.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestReplaceHeaderLinkRels: paragraph.replace on a header paragraph
// resolves its hyperlinks against the header part's relationships
// (review batch 2, finding 3): read's own markup sent back writes
// nothing in either mode, a text change keeps the link to the header's
// target, and a link to the target the same id names in the main
// document's relationships is a new relationship of the header, not
// the header's existing id.
func TestReplaceHeaderLinkRels(t *testing.T) {
	src := headerLinkDoc(t)
	m := readMarkup(t, src)
	const own = `Head <a href="http://h.example/">link</a>`
	if !strings.Contains(m, `<p id="1A000001">`+own+`</p>`) || !strings.Contains(m, `<a href="http://other.example/">other</a>`) {
		t.Fatalf("the fixture does not read as built:\n%s", m)
	}
	orig, err := os.ReadFile(src) //nolint:gosec // G304: the test's own file
	if err != nil {
		t.Fatal(err)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, mode, replaceOp("1A000001", "<p>"+own+"</p>")))
		if r.Outcome != Committed {
			t.Fatalf("identity %s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		got, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		if len(r.Changed) != 0 || !bytes.Equal(got, orig) {
			t.Errorf("identity %s: changed %v, file rewritten %v", mode, r.Changed, !bytes.Equal(got, orig))
		}
	}
	// What is judged is the text and the href of every link with text
	// in the header paragraph: a link split in two around new text
	// (direct) or an empty hyperlink left by accepting the deletion
	// (track) is a pre-existing shape of paragraph.replace in the body
	// too, not this test's concern.
	for _, c := range []struct{ name, html, text, href string }{
		{"text", `<p>Header <a href="http://h.example/">link</a></p>`, "Header link", "http://h.example/"},
		{"link text", `<p>Head <a href="http://h.example/">new link</a></p>`, "Head new link", "http://h.example/"},
		{"other target", `<p>Head <a href="http://other.example/">link</a></p>`, "Head link", "http://other.example/"},
	} {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, mode, replaceOp("1A000001", c.html)))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			final := path
			if mode == laws.Track {
				final = settled(t, path)
			}
			m := readMarkup(t, final)
			p := headerParagraph.FindStringSubmatch(m)
			if p == nil || !strings.Contains(m, `<a href="http://other.example/">other</a>`) {
				t.Errorf("%s %s: read shows no header paragraph or a changed body:\n%s", c.name, mode, m)
				continue
			}
			links := headerLink.FindAllStringSubmatch(p[1], -1)
			text := headerLink.ReplaceAllString(p[1], "$2")
			if text != c.text || len(links) == 0 {
				t.Errorf("%s %s: header paragraph %q, want text %q with a link", c.name, mode, p[1], c.text)
			}
			for _, l := range links {
				if l[2] != "" && l[1] != c.href {
					t.Errorf("%s %s: header paragraph %q links %q to %s, want %s", c.name, mode, p[1], l[2], l[1], c.href)
				}
			}
			if err := laws.SameParts(src, path, "word/header1.xml"); err != nil && !strings.Contains(err.Error(), "header1.xml.rels") {
				t.Errorf("%s %s: a part other than the header changed: %v", c.name, mode, err)
			}
		}
	}
}

// headerParagraph matches the content of the header paragraph 1A000001
// in read's markup; headerLink matches a link with its href and its text.
var (
	headerParagraph = regexp.MustCompile(`<p id="1A000001">(.*?)</p>`)
	headerLink      = regexp.MustCompile(`<a href="([^"]*)">([^<]*)</a>`)
)
