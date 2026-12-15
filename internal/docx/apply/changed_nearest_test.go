package apply

import (
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Ruling B38: a change inside something read shows without an address
// of its own is listed in changed under the nearest enclosing address
// read shows it under: a note paragraph with no stored w14:paraId under
// the body paragraph holding the note's reference, a header or footer
// paragraph with no stored id under the section whose markup shows the
// header or footer. A note nothing references is not shown by read, so
// a change in it lists nothing (its part is still in parts).

// nearestRev is the attribute text of the tracked insertions the
// fixtures below add.
const nearestRev = `w:id="101" w:author="X" w:date="2020-01-01T00:00:00Z"`

// nearestDoc writes a document create made with a header of one
// paragraph (no stored id, as create writes headers) and one body
// paragraph referencing a footnote of one paragraph (stored id 00000001),
// then gives it the parts edit returns for "word/footnotes.xml" and
// "word/header1.xml" (each given the part as create wrote it), and
// returns its path and the body paragraph's address.
func nearestDoc(t *testing.T, edit func(name, xml string) string) (string, string) {
	t.Helper()
	mark := `<opaque data-ref="opaque:1" data-kind="note-mark"></opaque>`
	b, err := create.Build(`<section data-section="1"><header><p>Head one</p></header><p>Body text<sup data-note="footnote" data-note-id="1"><a>1</a></sup> more.</p>` +
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p data-style="FootnoteText">` + mark + ` First.</p></div></aside></section>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "nearest.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, b)
	for _, name := range []string{"word/footnotes.xml", "word/header1.xml"} {
		was := string(entries[name])
		if was == "" {
			t.Fatalf("create wrote no %s", name)
		}
		if now := edit(name, was); now != was {
			path = withPart(t, path, t.TempDir(), name, now)
		}
	}
	return path, bodyParagraphIDs(t, path)[0]
}

// mustReplace is strings.Replace of the one occurrence of old in s; the
// test fails when s does not hold old.
func mustReplace(t *testing.T, s, old, repl string) string {
	t.Helper()
	if !strings.Contains(s, old) {
		t.Fatalf("%q not in %s", old, s)
	}
	return strings.Replace(s, old, repl, 1)
}

// nearestCase is one B38 fixture: the edit of its parts and what the
// three revision operations with all must list.
type nearestCase struct {
	name string
	edit func(t *testing.T, name, xml string) string
	// changed are the addresses changed must hold, in order; "body"
	// stands for the body paragraph's.
	changed []string
	// part is the part parts must list.
	part string
}

// nearestCases are the B38 rows on built fixtures.
func nearestCases() []nearestCase {
	insertFirst := func(t *testing.T, xml string) string {
		// create writes the space after the mark as Word's own run
		// (ruling B11, 38bf7ec).
		return mustReplace(t, xml, `<w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>First.</w:t></w:r>`,
			`<w:ins `+nearestRev+`><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>First.</w:t></w:r></w:ins>`)
	}
	return []nearestCase{
		{
			// A note paragraph with no stored id: under the body
			// paragraph holding its reference, once.
			name: "note without id",
			edit: func(t *testing.T, name, xml string) string {
				if name != "word/footnotes.xml" {
					return xml
				}
				return insertFirst(t, mustReplace(t, xml, ` w14:paraId="00000001"`, ""))
			},
			changed: []string{"body"}, part: "word/footnotes.xml",
		},
		{
			// A note paragraph with a stored id: by that id, and the
			// referencing paragraph not, since its own content is the
			// same.
			name: "note with id",
			edit: func(t *testing.T, name, xml string) string {
				if name != "word/footnotes.xml" {
					return xml
				}
				return insertFirst(t, xml)
			},
			changed: []string{"00000001"}, part: "word/footnotes.xml",
		},
		{
			// A header paragraph with no stored id: under the section
			// whose markup shows the header.
			name: "header without id",
			edit: func(t *testing.T, name, xml string) string {
				if name != "word/header1.xml" {
					return xml
				}
				return mustReplace(t, xml, `<w:r><w:t>Head one</w:t></w:r>`, `<w:ins `+nearestRev+`><w:r><w:t>Head one</w:t></w:r></w:ins>`)
			},
			changed: []string{"section:final"}, part: "word/header1.xml",
		},
		{
			// A note nothing references: read does not show it, so
			// changed is empty; its part is still in parts.
			name: "unreferenced note",
			edit: func(t *testing.T, name, xml string) string {
				if name != "word/footnotes.xml" {
					return xml
				}
				return mustReplace(t, xml, `</w:footnotes>`, `<w:footnote w:id="9"><w:p><w:r><w:t>Orphan</w:t></w:r>`+
					`<w:ins `+nearestRev+`><w:r><w:t> note</w:t></w:r></w:ins></w:p></w:footnote></w:footnotes>`)
			},
			changed: nil, part: "word/footnotes.xml",
		},
	}
}

// TestChangedNearestAddress (B38): accept, reject and convert all, in
// both modes, on each built fixture list exactly the expected addresses
// (each with read's entry: a paragraph with its html, a section as
// read's sections entry), write the part, agree with read
// (resultMismatches), and store no id in a note paragraph that had
// none.
func TestChangedNearestAddress(t *testing.T) {
	for _, c := range nearestCases() {
		in, body := nearestDoc(t, func(name, xml string) string { return c.edit(t, name, xml) })
		want := []string{}
		for _, id := range c.changed {
			if id == "body" {
				id = body
			}
			want = append(want, id)
		}
		for _, action := range slices.Sorted(maps.Keys(revisionOps)) {
			for _, mode := range []string{"direct", "track"} {
				label := c.name + " " + mode + " " + action
				path := laws.Private(t, in)
				full, _, bad := changedOf(t, path, mode, revisionOps[action])
				for _, b := range bad {
					t.Errorf("%s: %s", label, b)
				}
				got := []string{}
				for _, e := range full {
					o, _ := e.(read.Object)
					id, _ := o["id"].(string)
					got = append(got, id)
					if strings.HasPrefix(id, "section:") {
						if _, ok := o["index"]; !ok {
							t.Errorf("%s: section entry %v is not read's", label, o)
						}
					} else if _, ok := o["html"]; !ok {
						t.Errorf("%s: entry %v has no html", label, o)
					}
				}
				if !slices.Equal(got, want) {
					t.Errorf("%s: changed %v, want %v", label, got, want)
				}
				r := commit(t, path, opsText(t, path, mode, revisionOps[action]))
				if r.Outcome != Committed {
					t.Fatalf("%s: %s %+v", label, r.Outcome, r.Diagnostic)
				}
				if !slices.ContainsFunc(r.Parts, func(p string) bool { return strings.HasSuffix(p, c.part) }) {
					t.Errorf("%s: parts %v leave out %s", label, r.Parts, c.part)
				}
				if c.name == "note without id" && strings.Contains(partXML(t, path, "word/footnotes.xml"), "paraId") {
					t.Errorf("%s: the save stored an id in the notes", label)
				}
			}
		}
	}
}

// TestChangedNearestCorpus (B38, DOCX_CORPUS): on tdf141660 and
// tdf121784, whose note paragraphs have no stored id, accept, reject and
// convert all in both modes list each body paragraph holding the
// reference of a note whose revisions were settled once, in document
// order, agree with read (resultMismatches), and name the notes parts
// in parts.
func TestChangedNearestCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	for _, c := range []struct {
		name string
		// holders are the body paragraphs holding the reference of a
		// note with revisions, by operation; parts the notes parts.
		holders map[string][]string
		parts   []string
	}{
		{"ooxmlexport/tdf141660.docx", map[string][]string{
			// accept deletes note 3's reference (and joins the first
			// paragraphs into 64DE79F8); reject and convert keep it.
			"accept": {"64DE79F8"}, "reject": {"64DE79F8"}, "convert": {"64DE79F8"},
		}, []string{"word/footnotes.xml"}},
		{"ooxmlexport/tdf121784.docx", map[string][]string{
			"accept": {"692ABC33", "687FCC21"}, "reject": {"692ABC33", "687FCC21"}, "convert": {"692ABC33", "687FCC21"},
		}, []string{"word/footnotes.xml", "word/endnotes.xml"}},
	} {
		in := filepath.Join(dir, c.name)
		for _, action := range slices.Sorted(maps.Keys(revisionOps)) {
			for _, mode := range []string{"direct", "track"} {
				label := c.name + " " + mode + " " + action
				path := laws.Private(t, in)
				full, _, bad := changedOf(t, path, mode, revisionOps[action])
				for _, b := range bad {
					t.Errorf("%s: %s", label, b)
				}
				var paras []string
				seen := map[string]bool{}
				for _, e := range full {
					o, _ := e.(read.Object)
					id, _ := o["id"].(string)
					if seen[id] {
						t.Errorf("%s: %s listed twice", label, id)
					}
					seen[id] = true
					if !strings.HasPrefix(id, "section:") {
						paras = append(paras, id)
					}
				}
				var holders []string
				for _, id := range paras {
					if slices.Contains(c.holders[action], id) {
						holders = append(holders, id)
					}
				}
				if !slices.Equal(holders, c.holders[action]) {
					t.Errorf("%s: changed paragraphs %v, want %v among them in that order", label, paras, c.holders[action])
				}
				r := commit(t, path, opsText(t, path, mode, revisionOps[action]))
				if r.Outcome != Committed {
					t.Fatalf("%s: %s %+v", label, r.Outcome, r.Diagnostic)
				}
				for _, part := range c.parts {
					if !slices.ContainsFunc(r.Parts, func(p string) bool { return strings.HasSuffix(p, part) }) {
						t.Errorf("%s: parts %v leave out %s", label, r.Parts, part)
					}
				}
				if n := noteRevisions(t, path); n != 0 {
					t.Errorf("%s: %d revisions left in the notes", label, n)
				}
				for _, part := range c.parts {
					if strings.Contains(partXML(t, path, part), "paraId") {
						t.Errorf("%s: the save stored an id in %s", label, part)
					}
				}
			}
		}
	}
}
