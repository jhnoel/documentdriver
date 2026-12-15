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
// footnotes or endnotes, create from that markup, read again, and the second read's
// markup is the first's, but for what the contract lists as create's
// differences (sameNotesContent): addresses (paragraph ids and data-ref,
// fresh in a new document), note ids (a new note takes the next free id,
// so notes are numbered in reference order, and the aside lists them in
// that order) and the section's page (a section keeps the new document's
// page).

// noteRef matches a note reference's kind and id in read's markup.
var noteRef = regexp.MustCompile(`<sup data-note="(footnote|endnote)" data-note-id="([^"]*)"`)

// noteDiv matches one note body of read's <aside data-notes> of either
// kind (a note body holds no <div>: its paragraphs and tables only).
var noteDiv = regexp.MustCompile(`<div data-note-body="(footnote|endnote)" data-note-id="([^"]*)">((?s:.*?))</div>(?:<div data-note-body|</aside>)`)

// addresses are what read writes to address content: ids and data-ref.
var addresses = regexp.MustCompile(` id="[^"]*"| data-ref="[^"]*"`)

// sectionPage are the derived page attributes of read's <section>.
var sectionPage = regexp.MustCompile(` data-(?:page-width-twips|page-height-twips|orientation|columns|column-spacing-twips|column-separator|break-type|page-number-format|page-number-start)="[^"]*"`)

// notesAside matches read's footnotes or endnotes aside.
var notesAside = regexp.MustCompile(`(?s)\n?<aside data-notes="(?:footnote|endnote)">.*?</aside>`)

// sameNotesContent is markup m with create's listed differences taken
// out: each kind's note ids renumbered in order of first reference, the
// asides' notes in that order (footnotes, then endnotes), addresses
// removed and section pages dropped.
func sameNotesContent(m string) string {
	ids := map[string]map[string]string{"footnote": {}, "endnote": {}}
	for _, r := range noteRef.FindAllStringSubmatch(m, -1) {
		if _, ok := ids[r[1]][r[2]]; !ok {
			ids[r[1]][r[2]] = strconv.Itoa(len(ids[r[1]]) + 1)
		}
	}
	renumber := func(kind, id string) string {
		if n, ok := ids[kind][id]; ok {
			return n
		}
		return "unreferenced:" + id
	}
	var notes []string
	for _, a := range notesAside.FindAllString(m, -1) {
		var kind []string
		for _, d := range noteDiv.FindAllStringSubmatch(a, -1) {
			kind = append(kind, d[1]+" "+renumber(d[1], d[2])+": "+d[3])
		}
		slices.SortFunc(kind, func(x, y string) int {
			nx, _ := strconv.Atoi(x[strings.Index(x, " ")+1 : strings.Index(x, ":")])
			ny, _ := strconv.Atoi(y[strings.Index(y, " ")+1 : strings.Index(y, ":")])
			return nx - ny
		})
		notes = append(notes, kind...)
	}
	body := notesAside.ReplaceAllString(m, "")
	body = noteRef.ReplaceAllStringFunc(body, func(s string) string {
		r := noteRef.FindStringSubmatch(s)
		return `<sup data-note="` + r[1] + `" data-note-id="` + renumber(r[1], r[2]) + `"`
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
// footnotes, endnotes or both (in body paragraphs and a table cell, with
// formatting, links and equations, over two sections) is create's
// input, and the document create makes reads the same, ids aside.
func TestCreateReadNotesRoundTrip(t *testing.T) {
	two := `<h1>T<footnote>Heading note.</footnote></h1><table><tr><td>Cell<footnote>Cell <b>note</b>.</footnote></td></tr></table>` +
		`<p>x<footnote>E <equation display="inline">x^{2}</equation></footnote> and<footnote>Two</footnote></p>` +
		`<section/><header><p>H</p></header><p>Second section<footnote>Last.</footnote></p>`
	for _, in := range []string{
		noteTag("endnote", `<p>Claim<footnote>Source, <i>2024</i>, <a href="https://example.com/s">site</a>.</footnote> goes on.</p>`),
		noteTag("endnote", two),
		`<p>a<footnote>F1</footnote> b<endnote>E1 <i>i</i></endnote> c<endnote>E2</endnote></p><table><tr><td>d<footnote>F2</footnote><endnote>E3</endnote></td></tr></table>`,
		`<p>Claim<footnote>Source, <i>2024</i>, <a href="https://example.com/s">site</a>.</footnote> goes on.</p>`,
		two,
	} {
		m := markupOf(t, created(t, in))
		if !strings.Contains(m, `<aside data-notes="`) {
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
// space added after the mark, a plain space read shows there written as
// Word's space run, ruling B11), unlike <footnote>, whose paragraph is
// Word's new note.
func TestCreateReadNotesKeepParagraph(t *testing.T) {
	out := created(t, `<p>a<sup data-note="footnote" data-note-id="7"><a>1</a></sup> b<sup data-note="footnote" data-note-id="3"><a>2</a></sup></p>`+
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="3"><p data-style="Quote"><opaque data-ref="opaque:1" data-kind="note-mark"></opaque> Second.</p></div>`+
		`<div data-note-body="footnote" data-note-id="7"><p style="text-align:center;"><opaque data-ref="opaque:2" data-kind="note-mark"></opaque>First, no space.</p></div></aside>`)
	notes := createdPart(t, out, "/word/footnotes.xml")
	for _, w := range []string{
		`<w:footnote w:id="1"><w:p w14:paraId="`,
		`<w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t>First, no space.</w:t></w:r>`,
		`<w:footnote w:id="2">`, `<w:pPr><w:pStyle w:val="Quote"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>Second.</w:t></w:r>`,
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

// TestCreateReadNotesSeveralParagraphs: a note of several paragraphs in
// read's markup is one note with those paragraphs, each with its own
// style and CSS (an empty one included), the mark opening the first;
// the created document reads the same, ids aside, for footnotes and
// endnotes.
func TestCreateReadNotesSeveralParagraphs(t *testing.T) {
	mark := func(n string) string { return `<opaque data-ref="opaque:` + n + `" data-kind="note-mark"></opaque>` }
	in := `<p>a<sup data-note="footnote" data-note-id="4"><a>1</a></sup> b<sup data-note="endnote" data-note-id="9"><a>i</a></sup> c<sup data-note="footnote" data-note-id="5"><a>2</a></sup></p>` +
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="4"><p data-style="FootnoteText">` + mark("1") + ` First <b>one</b>.</p>` +
		`<p data-style="Quote" style="text-align:right;">Second, <a href="https://example.com/n">linked</a>.</p><p data-style="FootnoteText"></p></div>` +
		`<div data-note-body="footnote" data-note-id="5"><p>` + mark("2") + ` Only.</p></div></aside>` +
		`<aside data-notes="endnote"><div data-note-body="endnote" data-note-id="9"><p data-style="EndnoteText">` + mark("3") + ` E1</p><p data-style="EndnoteText">E2<br>line</p></div></aside>`
	out := created(t, in)
	notes := createdPart(t, out, "/word/footnotes.xml")
	for _, w := range []string{
		`<w:footnote w:id="1"><w:p w14:paraId="`,
		`<w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t xml:space="preserve">First </w:t></w:r>`,
		`</w:p><w:p w14:paraId="`,
		`<w:pPr><w:pStyle w:val="Quote"/><w:jc w:val="right"/></w:pPr><w:r><w:t xml:space="preserve">Second, </w:t></w:r><w:hyperlink`,
		`"><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr></w:p></w:footnote><w:footnote w:id="2">`,
	} {
		if !strings.Contains(notes, w) {
			t.Errorf("footnotes part has no %s:\n%s", w, notes)
		}
	}
	if n := strings.Count(notes, "<w:footnoteRef/>"); n != 2 {
		t.Errorf("footnotes part has %d note marks, want 2:\n%s", n, notes)
	}
	end := createdPart(t, out, "/word/endnotes.xml")
	if !strings.Contains(end, `<w:pPr><w:pStyle w:val="EndnoteText"/></w:pPr><w:r><w:t>E2</w:t><w:br/><w:t>line</w:t></w:r></w:p></w:endnote>`) || strings.Count(end, "<w:endnoteRef/>") != 1 {
		t.Errorf("endnotes part does not hold the note's two paragraphs, one mark:\n%s", end)
	}
	if err := integrity.GateCreated(out); err != nil {
		t.Fatalf("gate: %v", err)
	}
	m := markupOf(t, out)
	_, wantNotes, _ := strings.Cut(sameNotesContent(in), "\nnotes:\n")
	_, gotNotes, _ := strings.Cut(sameNotesContent(m), "\nnotes:\n")
	if gotNotes = strings.ReplaceAll(gotNotes, "</p>\n<p", "</p><p"); gotNotes != wantNotes {
		t.Errorf("a note of several paragraphs does not read the same:\n%s\n%s", wantNotes, gotNotes)
	}
	again := markupOf(t, created(t, m))
	if a, b := sameNotesContent(m), sameNotesContent(again); a != b {
		t.Errorf("read's markup of a note of several paragraphs does not read the same when created again:\n%s\n%s", a, b)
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
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p><p>`+mark+` y</p>`)), "html", "footnote 1 in <aside data-notes>: data-ref opaque:1 is a placeholder"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>x</p><p>`+mark+` y</p>`)), "html<aside>", "its first paragraph must open with its note mark"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p><p data-style="Funotentext">y</p>`)), "html@data-style", `footnote 1 in <aside data-notes>: data-style "Funotentext" names no paragraph style`},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p><ol><li>y</li></ol>`)), "html<footnote>", "list item"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p><table><tr><td><ol><li>y</li></ol></td></tr></table>`)), "html<footnote>", "list item"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p><p>y<img src="data:image/png;base64,iVBORw0KGgo="></p>`)), "html<img>", "footnote 1 in <aside data-notes>:"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", ``)), "html<aside>", "its first paragraph must open with its note mark"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<table><tr><td>x</td></tr></table>`)), "html<aside>", "has a table"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>x</p>`)), "html<aside>", "must open with its note mark"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x<opaque data-ref="opaque:2" data-kind="drawing"></opaque></p>`)), "html", "footnote 1 in <aside data-notes>: data-ref opaque:2 is a placeholder"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x<img src="data:image/png;base64,iVBORw0KGgo=">`+`</p>`)), "html<img>", "footnote 1 in <aside data-notes>:"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x<footnote>y</footnote></p>`)), "html<footnote>", "a footnote's body cannot hold"},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p data-style="Funotentext">`+mark+` x</p>`)), "html@data-style", `data-style "Funotentext" names no paragraph style`},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<ol><li>`+mark+` x</li></ol>`)), "html<footnote>", "list item"},
		{`<p>a<sup data-note="endnote" data-note-id="1"><a>1</a></sup></p>`, "html<sup>", `<sup data-note-id="1"> names no note in <aside data-notes="endnote">`},
		{`<p>a<sup data-note="endnote" data-note-id="1"><a>1</a></sup></p>` + aside(note("1", `<p>`+mark+` x</p>`)), "html<sup>", `<sup data-note-id="1"> names no note in <aside data-notes="endnote">`},
		{`<p>a` + ref("1") + `</p>` + aside(note("1", `<p>`+mark+` x</p>`)) + `<aside data-notes="endnote"><div data-note-body="endnote" data-note-id="1"><p>` + mark + ` x</p></div></aside>`, "html<aside>", "endnote 1 in <aside data-notes> has no reference"},
		{`<p>a<sup data-note="endnote" data-note-id="1"><a>1</a></sup></p><aside data-notes="endnote"><div data-note-body="endnote" data-note-id="1"><p>` + mark + ` x<footnote>y</footnote></p></div></aside>`, "html<footnote>", "an endnote's body cannot hold a footnote"},
		{`<p>a<sup data-note="endnote" data-note-id="1"><a>1</a></sup></p><aside data-notes="endnote"><div data-note-body="endnote" data-note-id="1"><table><tr><td>y</td></tr></table><p>` + mark + ` x</p></div></aside>`, "html<aside>", "endnote 1 in <aside data-notes> has a table before its first paragraph"},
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
	// KnownNotes is set when the notes differ as knownNoteDifferences
	// lists (and the body reads the same).
	KnownNotes bool
	// Refused is create's refusal: its path and the start of its message.
	Refused string
}

// knownBodyDifferences are corpus documents whose notes round-trip but
// whose body reads differently for a reason outside notes, by corpus
// name, with the reason. An entry whose body reads the same fails, so
// the list only shrinks.
var knownBodyDifferences = map[string]string{}

// knownNoteDifferences are corpus documents whose notes read differently
// after the round trip for a reason outside the note writer, by corpus
// name, with the reason. An entry whose notes read the same fails, so
// the list only shrinks.
var knownNoteDifferences = map[string]string{}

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
		knownNotes, isKnownNotes := knownNoteDifferences[f.Name]
		switch {
		case isKnownNotes && an == bn:
			t.Fatalf("listed in knownNoteDifferences (%s), but the notes read the same: remove the entry", knownNotes)
		case isKnownNotes:
			if ab != bb {
				t.Fatalf("created from read's markup, its body reads differently:\n%s", firstDifference(ab, bb))
			}
			o.KnownNotes = true
			return
		case an != bn:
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
	notes, equal, knownBody, knownNotes := 0, 0, 0, 0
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
		if r.Value.KnownNotes {
			knownNotes++
		}
		if r.Value.Refused != "" {
			refused[r.Value.Refused]++
		}
	}
	t.Logf("%d files, %d with notes: %d round-tripped equal, %d with equal notes and a known body difference, %d with a known note difference, %d refused",
		len(results), notes, equal, knownBody, knownNotes, notes-equal-knownBody-knownNotes)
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
