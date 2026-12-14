package create

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/integrity"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// read's notes markup round-trips through create: read a document with
// footnotes, create from that markup, read again, and the second read's
// markup is the first's, but for what the contract lists as create's
// differences (sameNotesContent): addresses (paragraph ids and data-ref,
// fresh in a new document), note ids (a new note takes the next free id,
// so notes are numbered in reference order, and the aside lists them in
// that order) and the section's page (a section keeps the new document's
// page).

// noteRef matches a note reference's id in read's markup.
var noteRef = regexp.MustCompile(`<sup data-note="footnote" data-note-id="([^"]*)"`)

// noteDiv matches one note body of read's <aside data-notes="footnote">
// (a note body holds no <div>: its paragraphs and tables only).
var noteDiv = regexp.MustCompile(`<div data-note-body="footnote" data-note-id="([^"]*)">((?s:.*?))</div>(?:<div data-note-body|</aside>)`)

// addresses are what read writes to address content: ids and data-ref.
var addresses = regexp.MustCompile(` id="[^"]*"| data-ref="[^"]*"`)

// sectionPage are the derived page attributes of read's <section>.
var sectionPage = regexp.MustCompile(` data-(?:page-width-twips|page-height-twips|orientation|columns|column-spacing-twips|column-separator|break-type|page-number-format|page-number-start)="[^"]*"`)

// footnoteAside matches read's footnotes aside.
var footnoteAside = regexp.MustCompile(`(?s)\n?<aside data-notes="footnote">.*?</aside>`)

// sameNotesContent is markup m with create's listed differences taken
// out: footnote ids renumbered in order of first reference, the aside's
// notes in that order, addresses removed and section pages dropped.
func sameNotesContent(m string) string {
	ids := map[string]string{}
	for _, r := range noteRef.FindAllStringSubmatch(m, -1) {
		if _, ok := ids[r[1]]; !ok {
			ids[r[1]] = strconv.Itoa(len(ids) + 1)
		}
	}
	renumber := func(id string) string {
		if n, ok := ids[id]; ok {
			return n
		}
		return "unreferenced:" + id
	}
	var notes []string
	if a := footnoteAside.FindString(m); a != "" {
		for _, d := range noteDiv.FindAllStringSubmatch(a, -1) {
			notes = append(notes, renumber(d[1])+": "+d[2])
		}
		slices.SortFunc(notes, func(x, y string) int {
			nx, _ := strconv.Atoi(x[:strings.Index(x, ":")])
			ny, _ := strconv.Atoi(y[:strings.Index(y, ":")])
			return nx - ny
		})
	}
	body := footnoteAside.ReplaceAllString(m, "")
	body = noteRef.ReplaceAllStringFunc(body, func(s string) string {
		return `<sup data-note="footnote" data-note-id="` + renumber(noteRef.FindStringSubmatch(s)[1]) + `"`
	})
	return sameNotesParts(body, strings.Join(notes, "\n"))
}

// sameNotesParts is sameNotesContent's last step, on the body and the
// notes: addresses removed, section pages dropped.
func sameNotesParts(body, notes string) string {
	out := body + "\nnotes:\n" + notes
	return sectionPage.ReplaceAllString(addresses.ReplaceAllString(out, ""), "")
}

// TestCreateReadNotesRoundTrip: read's markup of documents with
// footnotes (in body paragraphs and a table cell, with formatting, links
// and equations, over two sections) is create's input, and the document
// create makes reads the same, ids aside.
func TestCreateReadNotesRoundTrip(t *testing.T) {
	for _, in := range []string{
		`<p>Claim<footnote>Source, <i>2024</i>, <a href="https://example.com/s">site</a>.</footnote> goes on.</p>`,
		`<h1>T<footnote>Heading note.</footnote></h1><table><tr><td>Cell<footnote>Cell <b>note</b>.</footnote></td></tr></table>` +
			`<p>x<footnote>E <equation display="inline">x^{2}</equation></footnote> and<footnote>Two</footnote></p>` +
			`<section/><header><p>H</p></header><p>Second section<footnote>Last.</footnote></p>`,
	} {
		m := markupOf(t, created(t, in))
		if !strings.Contains(m, `<aside data-notes="footnote">`) {
			t.Fatalf("no notes in\n%s", m)
		}
		again := markupOf(t, created(t, m))
		if a, b := sameNotesContent(m), sameNotesContent(again); a != b {
			t.Errorf("read's notes markup does not read the same when created again:\n%s\n%s", a, b)
		}
	}
}

// TestCreateReadNotesKeepParagraph: a note written from read's markup
// keeps its paragraph as read shows it (its style or none, its CSS, no
// space added after the mark), unlike <footnote>, whose paragraph is
// Word's new note.
func TestCreateReadNotesKeepParagraph(t *testing.T) {
	out := created(t, `<p>a<sup data-note="footnote" data-note-id="7"><a>1</a></sup> b<sup data-note="footnote" data-note-id="3"><a>2</a></sup></p>`+
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="3"><p data-style="Quote"><opaque data-ref="opaque:1" data-kind="note-mark"></opaque> Second.</p></div>`+
		`<div data-note-body="footnote" data-note-id="7"><p style="text-align:center;"><opaque data-ref="opaque:2" data-kind="note-mark"></opaque>First, no space.</p></div></aside>`)
	notes := createdPart(t, out, "/word/footnotes.xml")
	for _, w := range []string{
		`<w:footnote w:id="1"><w:p w14:paraId="`,
		`<w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t>First, no space.</w:t></w:r>`,
		`<w:footnote w:id="2">`, `<w:pPr><w:pStyle w:val="Quote"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Second.</w:t></w:r>`,
	} {
		if !strings.Contains(notes, w) {
			t.Errorf("footnotes part has no %s:\n%s", w, notes)
		}
	}
	m := markupOf(t, out)
	for _, w := range []string{`data-note-id="1"`, `First, no space.`, `data-style="Quote"`} {
		if !strings.Contains(m, w) {
			t.Errorf("no %s in\n%s", w, m)
		}
	}
}

// TestCreateReadNotesRefusals: read's notes markup create cannot turn
// back into notes is refused at a path into the HTML, never dropped.
func TestCreateReadNotesRefusals(t *testing.T) {
	ref := func(id string) string { return `<sup data-note="footnote" data-note-id="` + id + `"><a>1</a></sup>` }
	note := func(id, p string) string {
		return `<div data-note-body="footnote" data-note-id="` + id + `">` + p + `</div>`
	}
	mark := `<opaque data-ref="opaque:1" data-kind="note-mark"></opaque>`
	aside := func(notes ...string) string {
		return `<aside data-notes="footnote">` + strings.Join(notes, "") + `</aside>`
	}
	for _, c := range []struct{ in, path, msg string }{
		{`<p>a` + ref("1") + `</p>`, "html<sup>", `<sup data-note-id="1"> names no note`},
		{`<p>a` + ref("1") + `</p>` + aside(note("2", `<p>`+mark+` x</p>`)), "html<sup>", `<sup data-note-id="1"> names no note`},
		{`<p>a` + ref("1") + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p>`)), "html<sup>", "a second reference to footnote 1"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p>`), note("2", `<p>`+mark+` y</p>`)), "html<aside>", "footnote 2 in <aside data-notes> has no reference"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p>`), note("1", `<p>`+mark+` y</p>`)), "html<aside>", `two notes in <aside data-notes> have data-note-id "1"`},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p><p>y</p>`)), "html<aside>", "has several paragraphs"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<table><tr><td>x</td></tr></table>`)), "html<aside>", "has a table"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>x</p>`)), "html<aside>", "must open with its note mark"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x<opaque data-ref="opaque:2" data-kind="drawing"></opaque></p>`)), "html", "footnote 1 in <aside data-notes>: data-ref opaque:2 is a placeholder"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x<img src="data:image/png;base64,iVBORw0KGgo=">`+`</p>`)), "html<img>", "footnote 1 in <aside data-notes>:"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x<footnote>y</footnote></p>`)), "html<footnote>", "a footnote's body cannot hold"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p data-style="Funotentext">`+mark+` x</p>`)), "html@class", `class "Funotentext" names no paragraph style`},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<ol><li>`+mark+` x</li></ol>`)), "html<footnote>", "list item"},
		{`<p>a<sup data-note="endnote" data-note-id="1"><a>1</a></sup></p>`, "html<endnote>", "endnotes cannot be written"},
		{`<p>a</p><aside data-notes="endnote"><div data-note-body="endnote" data-note-id="1"><p>` + mark + ` x</p></div></aside>`, "html<endnote>", "endnote 1"},
		{`<header><p>h` + ref("1") + `</p></header><p>a</p>` + aside(note("1", `<p>`+mark+` x</p>`)), "html<sup>", "can stand only in a paragraph of the document's body"},
		{`<p>a<sup data-note="footnote"><a>1</a></sup></p>`, "html", "needs the data-note-id"},
		{`<p>a</p><aside data-notes="comment"></aside>`, "html", `data-notes="footnote" or "endnote"`},
		{`<p>a</p><aside data-notes="footnote">x</aside>`, "html", "text directly inside <aside data-notes>"},
		{`<p>a</p><aside data-notes="footnote"><p>x</p></aside>`, "html", "one <div data-note-body"},
		{`<table><tr><td><aside data-notes="footnote"></aside></td></tr></table><p>a</p>`, "html", "<aside> is block content"},
		{`<header><aside data-notes="footnote"></aside></header><p>a</p>`, "html<header>", "stands at the top level of the document"},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != c.path || !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%s: %v (%+v), want invalid_operation at %s (%s)", c.in, err, e, c.path, c.msg)
		}
	}
}

// notesOutcome is what the corpus round trip found for one document.
type notesOutcome struct {
	// Notes is set for a document read shows footnotes or endnotes of.
	Notes bool
	// Equal is set when create took read's markup and the created
	// document reads the same, body and notes.
	Equal bool
	// KnownBody is set when the notes read the same and the body differs
	// as knownBodyDifferences lists.
	KnownBody bool
	// Refused is create's refusal: its path and the start of its message.
	Refused string
}

// knownBodyDifferences are corpus documents whose notes round-trip but
// whose body reads differently for a reason outside notes, by corpus
// name, with the reason. An entry whose body reads the same fails, so
// the list only shrinks.
var knownBodyDifferences = map[string]string{
	// Pre-existing in create (and with no notes at all): read shows an
	// empty paragraph's mark as font-size:unset; create writes it, and
	// read then shows font-family:unset;font-size:unset.
	"ooxmlexport/tdf169986_bottomSpacing.docx": "an empty paragraph's font-size:unset reads back with font-family:unset",
}

// TestCreateReadNotesCorpus is the round trip on every corpus document
// read shows notes of: create refuses its markup at a path into the
// HTML, or makes a document that passes the created-file gate and reads
// the same (sameNotesContent). It logs the counts and the refusals by
// reason. Needs DOCX_CORPUS.
func TestCreateReadNotesCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths, err := filepath.Glob(filepath.Join(dir, "*", "*.docx"))
	if err != nil {
		t.Fatal(err)
	}
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	results := corpustest.Run(t, corpustest.Files(paths, dir, root), func(t *testing.T, f corpustest.File, o *notesOutcome) {
		doc, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		r, err := read.Read(doc, "document", "", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			return // read refuses it: not this test's
		}
		m, _ := r.Object()["markup"].(string) // absent: no markup, no notes
		if !strings.Contains(m, "<aside data-notes=") {
			return
		}
		o.Notes = true
		out, err := Build(m)
		if err != nil {
			var e *Error
			if !errors.As(err, &e) || e.Code != "invalid_operation" || !strings.HasPrefix(e.Path, "html") {
				t.Fatalf("create refused read's markup without a path into the HTML: %v", err)
			}
			o.Refused = e.Path + " " + reason(e.Msg)
			return
		}
		if err := integrity.GateCreated(out); err != nil {
			t.Fatalf("gate: %v", err)
		}
		a, b := sameNotesContent(m), sameNotesContent(markupOf(t, out))
		known, isKnown := knownBodyDifferences[f.Name]
		cut := func(s string) (string, string) {
			body, notes, _ := strings.Cut(s, "\nnotes:\n")
			return body, notes
		}
		ab, an := cut(a)
		bb, bn := cut(b)
		if an != bn {
			t.Fatalf("created from read's markup, its notes read differently:\n%s", firstDifference(an, bn))
		}
		if isKnown {
			if ab == bb {
				t.Fatalf("listed in knownBodyDifferences (%s), but the body reads the same: remove the entry", known)
			}
			o.KnownBody = true
			return
		}
		if ab != bb {
			t.Fatalf("created from read's markup, its body reads differently:\n%s", firstDifference(ab, bb))
		}
		o.Equal = true
	})
	notes, equal, knownBody := 0, 0, 0
	refused := map[string]int{}
	for _, r := range results {
		if r.Value.Notes {
			notes++
		}
		if r.Value.Equal {
			equal++
		}
		if r.Value.KnownBody {
			knownBody++
		}
		if r.Value.Refused != "" {
			refused[r.Value.Refused]++
		}
	}
	t.Logf("%d files, %d with notes: %d round-tripped equal, %d with equal notes and a known body difference, %d refused",
		len(results), notes, equal, knownBody, notes-equal-knownBody)
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %3d %s", refused[k], k)
	}
	if !corpustest.Sharded() && equal == 0 {
		t.Error("no corpus document with notes round-tripped")
	}
}

// reason is the start of a refusal's message, without the note id or
// the data-ref it names, to group refusals.
func reason(msg string) string {
	msg = regexp.MustCompile(`(foot|end)note [^ ]+ in`).ReplaceAllString(msg, "${1}note N in")
	msg = regexp.MustCompile(`data-ref [^ ]+`).ReplaceAllString(msg, "data-ref R")
	msg = regexp.MustCompile(`"[^"]*"`).ReplaceAllString(msg, `"…"`)
	if len(msg) > 90 {
		msg = msg[:90]
	}
	return msg
}

// firstDifference shows a and b around the first byte they differ at.
func firstDifference(a, b string) string {
	i := 0
	for i < len(a) && i < len(b) && a[i] == b[i] {
		i++
	}
	return " first: " + excerpt(a, i) + "\nsecond: " + excerpt(b, i)
}

// excerpt is s around byte i.
func excerpt(s string, i int) string {
	return s[max(0, i-80):min(len(s), i+120)]
}
