package apply

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Ruling B43: a changed entry's html is what read of its address shows
// in the output, always: a paragraph holding note references carries
// its notes in a trailing <aside data-notes>, as read writes them,
// whether or not a note is why it is listed. Ruling B44: a change is
// listed under every address whose read differs, each once, in
// document order, for every operation.

// asideStart opens read's notes: read writes every <aside data-notes>
// after the sections, each on its own line.
const asideStart = "\n<aside data-notes="

// splitAsides splits markup at its first <aside data-notes>: the
// markup before it, and the asides. Text never holds a raw '<', so
// the first match is read's aside.
func splitAsides(markup string) (body, asides string) {
	if i := strings.Index(markup, asideStart); i >= 0 {
		return markup[:i], markup[i:]
	}
	return markup, ""
}

// noteRefs returns the notes markup references (a sup with data-note
// and data-note-id), by "kind id".
func noteRefs(markup string) map[string]bool {
	out := map[string]bool{}
	for _, m := range reTag.FindAllStringSubmatchIndex(markup, -1) {
		if m[3] > m[2] || markup[m[4]:m[5]] != "sup" {
			continue
		}
		attrs := markup[m[6]:m[7]]
		kind, ok1 := reAttr(attrs, "data-note")
		id, ok2 := reAttr(attrs, "data-note-id")
		if ok1 && ok2 {
			out[kind+" "+id] = true
		}
	}
	return out
}

// notesAside returns read's asides cut to the notes refs names: each
// aside of asides (read's own start tag) holding the note bodies it
// shows of those notes, in read's order, and nothing for an aside none
// of whose notes refs names.
func notesAside(asides string, refs map[string]bool) string {
	var out, kept strings.Builder
	open := "" // the current aside's start tag
	from := -1 // where the current kept note body starts
	depth := 0 // div depth inside a note body
	key := ""  // the current note body's "kind id"
	for _, m := range reTag.FindAllStringSubmatchIndex(asides, -1) {
		closing := m[3] > m[2]
		name := asides[m[4]:m[5]]
		attrs := asides[m[6]:m[7]]
		switch {
		case name == "aside" && !closing:
			open = asides[m[0]:m[1]]
			kept.Reset()
		case name == "aside" && closing:
			if kept.Len() > 0 {
				out.WriteString("\n" + open + kept.String() + "</aside>")
			}
		case name == "div" && !closing:
			if depth == 0 {
				kind, _ := reAttr(attrs, "data-note-body")
				id, _ := reAttr(attrs, "data-note-id")
				key, from = kind+" "+id, m[0]
			}
			depth++
		case name == "div" && closing:
			depth--
			if depth == 0 && from >= 0 {
				if refs[key] {
					kept.WriteString(asides[from:m[1]])
				}
				from = -1
			}
		}
	}
	return out.String()
}

// readOfAddress returns why html, the changed entry of address id, is
// not what read of that address shows in markup, the output's read
// markup, or "" when it is: its markup before any aside is a piece of
// read's markup outside the asides that holds the element with that id
// (the smallest block holding it is the builder's choice, tested on
// its own; for a note paragraph, a piece of the asides), and what follows is exactly read's asides cut to the notes
// that piece references (notesAside): nothing when it references none.
func readOfAddress(markup, id, html string) string {
	body, asides := splitAsides(markup)
	own, aside := splitAsides(html)
	if !strings.Contains(own, `id="`+id+`"`) {
		return fmt.Sprintf("changed html of %s does not hold its element: %.200q", id, own)
	}
	if !strings.Contains(body, own) && (asides == "" || !strings.Contains(asides, own)) {
		return fmt.Sprintf("changed html of %s is not read's markup: %.200q", id, own)
	}
	if want := notesAside(asides, noteRefs(own)); aside != want {
		return fmt.Sprintf("changed html of %s ends with %.300q; read shows its notes as %.300q", id, aside, want)
	}
	return ""
}

// noteDocHTML is the create markup of the B43 fixture: a plain
// paragraph, then one referencing footnote 1 of one paragraph.
const noteDocHTML = `<p>Plain text.</p><p>Body text<sup data-note="footnote" data-note-id="1"><a>1</a></sup> more.</p>` +
	`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p data-style="FootnoteText">` +
	`<opaque data-ref="opaque:1" data-kind="note-mark"></opaque> First.</p></div></aside>`

// noteDoc writes the B43 fixture (noteDocHTML), with the parts edit
// returns for "word/document.xml" and "word/footnotes.xml" (each given
// the part as create wrote it), and returns its path and its two body
// paragraphs' addresses: the plain one, then the one with the note.
func noteDoc(t *testing.T, edit func(name, xml string) string) (path, plain, noted string) {
	t.Helper()
	b, err := create.Build(noteDocHTML)
	if err != nil {
		t.Fatal(err)
	}
	path = filepath.Join(t.TempDir(), "notes.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, b)
	for _, name := range []string{"word/document.xml", "word/footnotes.xml"} {
		was := string(entries[name])
		if now := edit(name, was); now != was {
			path = withPart(t, path, t.TempDir(), name, now)
		}
	}
	ids := bodyParagraphIDs(t, path)
	if len(ids) != 2 {
		t.Fatalf("fixture paragraphs %v, want 2", ids)
	}
	return path, ids[0], ids[1]
}

// keepParts is the noteDoc edit that changes nothing.
func keepParts(_, xml string) string { return xml }

// entryHTML returns the html of changed's entry for id, and whether
// there is one.
func entryHTML(full []any, id string) (string, bool) {
	for _, e := range full {
		if o, ok := e.(read.Object); ok && o["id"] == id {
			html, ok := o["html"].(string)
			return html, ok
		}
	}
	return "", false
}

// outputMarkup commits opsJSON in mode on a private copy of in and
// returns read's markup of the output and the copy's path.
func outputMarkup(t *testing.T, in, mode, opsJSON string) (markup, path string) {
	t.Helper()
	path = laws.Private(t, in)
	if r := commit(t, path, opsText(t, path, mode, opsJSON)); r.Outcome != Committed {
		t.Fatalf("%s %s: %s %+v", mode, opsJSON, r.Outcome, r.Diagnostic)
	}
	return readMarkup(t, path), path
}

// TestChangedNoteAside (B43): paragraph.format on the paragraph holding
// a footnote lists it with read's element of it followed by read's
// aside of that note, byte for byte; on the plain paragraph, with read's
// element alone (the bytes changed had before B43); and the plain
// paragraph's html sent back to paragraph.replace on the output writes
// nothing. Both modes.
func TestChangedNoteAside(t *testing.T) {
	in, plain, noted := noteDoc(t, keepParts)
	format := func(id string) string {
		return `[{"op":"paragraph.format","at":"` + id + `","alignment":"center"}]`
	}
	for _, mode := range []string{"direct", "track"} {
		// The paragraph with the note: its element, then its aside.
		full, _, bad := changedOf(t, laws.Private(t, in), mode, format(noted))
		for _, b := range bad {
			t.Errorf("%s noted: %s", mode, b)
		}
		got, ok := entryHTML(full, noted)
		markup, _ := outputMarkup(t, in, mode, format(noted))
		_, asides := splitAsides(markup)
		want := shownParagraphs(markup)[noted] + asides
		if !ok || got != want {
			t.Errorf("%s noted: html\n%q\nwant\n%q", mode, got, want)
		}
		if !strings.HasSuffix(got, `</div></aside>`) || !strings.Contains(got, "\n"+`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1">`) {
			t.Errorf("%s noted: html %q does not end with its note's aside", mode, got)
		}

		// The plain paragraph: its element alone.
		full, _, bad = changedOf(t, laws.Private(t, in), mode, format(plain))
		for _, b := range bad {
			t.Errorf("%s plain: %s", mode, b)
		}
		got, ok = entryHTML(full, plain)
		markup, out := outputMarkup(t, in, mode, format(plain))
		if want := shownParagraphs(markup)[plain]; !ok || got != want || strings.Contains(got, "<aside") {
			t.Errorf("%s plain: html %q, want %q", mode, got, want)
		}

		// Sent back on the output, it writes nothing.
		r := commit(t, out, opsText(t, out, mode, `[{"op":"paragraph.replace","at":"`+plain+`","html":`+quoteJSON(got)+`}]`))
		if r.Outcome != Committed || len(r.Parts) != 0 {
			t.Errorf("%s plain: paragraph.replace of its changed html: %s, parts %v", mode, r.Outcome, r.Parts)
		}
	}
}

// TestChangedNoteAsideCorpus (B43, DOCX_CORPUS): accept all on
// tdf141660 lists 64DE79F8, which holds the references of footnotes 2
// and 4, with html ending in read's aside of exactly those notes (the
// settled note 3 gone with its reference), and every entry's html is
// read of its address (resultMismatches). Both modes.
func TestChangedNoteAsideCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	in := filepath.Join(dir, "ooxmlexport/tdf141660.docx")
	for _, mode := range []string{"direct", "track"} {
		full, _, bad := changedOf(t, laws.Private(t, in), mode, revisionOps["accept"])
		for _, b := range bad {
			t.Errorf("%s: %s", mode, b)
		}
		got, ok := entryHTML(full, "64DE79F8")
		if !ok {
			t.Fatalf("%s: changed %v leaves out 64DE79F8", mode, entryKeys(full))
		}
		_, aside := splitAsides(got)
		var notes []string
		for _, m := range reTag.FindAllStringSubmatch(aside, -1) {
			if id, ok := reAttr(m[3], "data-note-id"); ok && m[2] == "div" && m[1] == "" {
				notes = append(notes, id)
			}
		}
		if !strings.HasPrefix(aside, "\n"+`<aside data-notes="footnote">`) || !strings.HasSuffix(got, "</aside>") || !slices.Equal(notes, []string{"2", "4"}) {
			t.Errorf("%s: html of 64DE79F8 ends with %q (notes %v), want read's aside of footnotes 2 and 4", mode, aside, notes)
		}
	}
}

// twoSectionDoc writes a document create made with a header of one
// paragraph and two sections, both of which reference that header (the
// second through a reference added to its sectPr, as Word writes a
// header two sections share), with headerXML, when set, as the header
// part, and returns its path.
func twoSectionDoc(t *testing.T, headerXML func(string) string) string {
	t.Helper()
	b, err := create.Build(`<header><p>Head</p></header><p>one</p><section/><p>two</p>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "two.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, b)
	doc := string(entries["word/document.xml"])
	ref := doc[strings.Index(doc, "<w:headerReference "):]
	ref = ref[:strings.Index(ref, "/>")+2]
	path = withPart(t, path, t.TempDir(), "word/document.xml", mustReplace(t, doc, `</w:p><w:sectPr>`, `</w:p><w:sectPr>`+ref))
	if headerXML != nil {
		path = withPart(t, path, t.TempDir(), "word/header1.xml", headerXML(string(entries["word/header1.xml"])))
	}
	return path
}

// changedIDs returns the addresses of changed's entries, in order.
func changedIDs(full []any) []string {
	out := []string{}
	for _, e := range full {
		o, _ := e.(read.Object)
		id, _ := o["id"].(string)
		out = append(out, id)
	}
	return out
}

// TestChangedEveryShowingAddress (B44): a change is listed under every
// address whose read differs, each once, in document order, whatever
// the operation. A settled revision in a header without paragraph ids
// that two sections show lists both sections; an edit of its paragraph,
// when that has an id, lists that id and no section; header.set gives
// the named section its own header and lists that section alone; a
// settled revision in a note without ids that
// two paragraphs reference lists both paragraphs, each with the note in
// its aside (B43); a plan that writes nothing (read's own markup of a paragraph sent
// back to paragraph.replace) lists nothing. Each result
// agrees with read (resultMismatches). Both modes.
func TestChangedEveryShowingAddress(t *testing.T) {
	withID := func(xml string) string {
		xml = mustReplace(t, xml, `xmlns:r=`, `xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:r=`)
		return mustReplace(t, xml, `<w:p>`, `<w:p w14:paraId="1A2B3C4D">`)
	}
	inserted := func(xml string) string {
		return mustReplace(t, xml, `<w:r><w:t>Head</w:t></w:r>`, `<w:ins `+nearestRev+`><w:r><w:t>Head</w:t></w:r></w:ins>`)
	}
	twice, first, second := noteDoc(t, func(name, xml string) string {
		switch name {
		case "word/document.xml":
			return mustReplace(t, xml, `<w:r><w:t>Plain text.</w:t></w:r>`,
				`<w:r><w:t>Plain text.</w:t></w:r><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="1"/></w:r>`)
		case "word/footnotes.xml":
			xml = mustReplace(t, xml, ` w14:paraId="00000001"`, "")
			// create writes the space after the mark as Word's own run
			// (ruling B11, 38bf7ec).
			return mustReplace(t, xml, `<w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>First.</w:t></w:r>`,
				`<w:ins `+nearestRev+`><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>First.</w:t></w:r></w:ins>`)
		}
		return xml
	})
	// read's own markup of a paragraph, sent back, writes nothing.
	plainDoc := twoSectionDoc(t, nil)
	plainID := bodyParagraphIDs(t, plainDoc)[1]
	for _, c := range []struct {
		name, path, ops string
		want            []string
	}{
		{"header without ids", twoSectionDoc(t, inserted), revisionOps["accept"], nil}, // filled below: both sections, in order
		{"header with ids", twoSectionDoc(t, withID), `[{"op":"paragraph.replace","at":"1A2B3C4D","html":"<p>New head</p>"}]`,
			[]string{"1A2B3C4D"}},
		{"own header", twoSectionDoc(t, nil), `[{"op":"header.set","at":"section:final","html":"<p>New head</p>"}]`,
			[]string{"section:final"}},
		{"note referenced twice", twice, revisionOps["accept"], []string{first, second}},
		{"writes nothing", plainDoc, `[{"op":"paragraph.replace","at":"` + plainID + `","html":` + quoteJSON(shownParagraphs(readMarkup(t, plainDoc))[plainID]) + `}]`, []string{}},
	} {
		if c.want == nil {
			u := readDocUnits(t, mustRead(t, c.path))
			if len(u.sections) != 2 {
				t.Fatalf("%s: sections %v, want 2", c.name, u.sections)
			}
			c.want = u.sections
		}
		for _, mode := range []string{"direct", "track"} {
			full, _, bad := changedOf(t, laws.Private(t, c.path), mode, c.ops)
			for _, b := range bad {
				t.Errorf("%s %s: %s", c.name, mode, b)
			}
			if got := changedIDs(full); !slices.Equal(got, c.want) {
				t.Errorf("%s %s: changed %v, want %v", c.name, mode, got, c.want)
			}
			if c.name == "note referenced twice" {
				for _, id := range c.want {
					if html, _ := entryHTML(full, id); !strings.HasSuffix(html, `First.</p></div></aside>`) {
						t.Errorf("%s %s: html of %s %q does not end with the note's aside", c.name, mode, id, html)
					}
				}
			}
		}
	}
}

// TestChangedNoteAsideOrder (B43): a paragraph that references footnote
// 2 before footnote 1 carries them in its aside in the order read's
// aside shows them (by id), not in reference order. Both modes.
func TestChangedNoteAsideOrder(t *testing.T) {
	note := func(id, text string) string {
		return `<div data-note-body="footnote" data-note-id="` + id + `"><p data-style="FootnoteText">` +
			`<opaque data-ref="opaque:1" data-kind="note-mark"></opaque> ` + text + `</p></div>`
	}
	b, err := create.Build(`<p>A<sup data-note="footnote" data-note-id="1"><a>1</a></sup> and B<sup data-note="footnote" data-note-id="2"><a>2</a></sup>.</p>` +
		`<aside data-notes="footnote">` + note("1", "One.") + note("2", "Two.") + `</aside>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "order.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	doc := string(zipEntries(t, b)["word/document.xml"])
	doc = mustReplace(t, doc, `<w:footnoteReference w:id="1"/>`, `<w:footnoteReference w:id="X"/>`)
	doc = mustReplace(t, doc, `<w:footnoteReference w:id="2"/>`, `<w:footnoteReference w:id="1"/>`)
	doc = mustReplace(t, doc, `<w:footnoteReference w:id="X"/>`, `<w:footnoteReference w:id="2"/>`)
	path = withPart(t, path, t.TempDir(), "word/document.xml", doc)
	id := bodyParagraphIDs(t, path)[0]
	for _, mode := range []string{"direct", "track"} {
		full, _, bad := changedOf(t, laws.Private(t, path), mode, `[{"op":"paragraph.format","at":"`+id+`","alignment":"center"}]`)
		for _, b := range bad {
			t.Errorf("%s: %s", mode, b)
		}
		got, _ := entryHTML(full, id)
		_, aside := splitAsides(got)
		if one, two := strings.Index(aside, `data-note-id="1"`), strings.Index(aside, `data-note-id="2"`); one < 0 || two < 0 || one > two {
			t.Errorf("%s: aside %q does not show footnote 1 then 2", mode, aside)
		}
	}
}
