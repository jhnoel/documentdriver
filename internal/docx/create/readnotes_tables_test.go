package create

import (
	"errors"
	"strings"
	"testing"
)

// TestCreateReadNotesTables: a note of read's markup that holds tables
// between and after its paragraphs (merged cells, a styled cell, a link
// in a cell, a nested table) is one note with those tables built in the
// notes part as the body's are, the note mark opening its first
// paragraph and no other mark; the created document passes the
// created-file gate, reads with the note's tables as written, and reads
// the same when created again from that read, ids aside. Notes without
// a table write what they wrote before (the plain space after the mark
// as Word's space run, ruling B11).
func TestCreateReadNotesTables(t *testing.T) {
	mark := func(n string) string { return `<opaque data-ref="opaque:` + n + `" data-kind="note-mark"></opaque>` }
	table := `<table><tr><td colspan="2" style="background-color:#FFFF00;">Wide <a href="https://example.com/c">cell link</a></td><td rowspan="2">Tall</td></tr>` +
		`<tr><td>A</td><td><p>B</p><table><tr><td>Nested</td></tr></table></td></tr></table>`
	in := `<p>a<sup data-note="footnote" data-note-id="7"><a>1</a></sup> b<sup data-note="endnote" data-note-id="3"><a>i</a></sup> c<sup data-note="footnote" data-note-id="8"><a>2</a></sup></p>` +
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="7"><p data-style="FootnoteText">` + mark("1") + ` Before.</p>` + table +
		`<p data-style="FootnoteText">After.</p><table><tr><td>Last</td></tr></table></div>` +
		`<div data-note-body="footnote" data-note-id="8"><p>` + mark("2") + ` Plain.</p></div></aside>` +
		`<aside data-notes="endnote"><div data-note-body="endnote" data-note-id="3"><p data-style="EndnoteText">` + mark("3") + ` E</p><table><tr><td><p data-style="EndnoteText">x</p></td></tr></table></div></aside>`
	out := created(t, in)
	notes := createdPart(t, out, "/word/footnotes.xml")
	for _, w := range []string{
		`<w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>Before.</w:t></w:r></w:p><w:tbl>`,
		`<w:gridSpan w:val="2"/>`,
		`<w:vMerge w:val="restart"/>`,
		`<w:shd w:val="clear" w:color="auto" w:fill="FFFF00"/>`,
		`<w:hyperlink r:id="`,
		`<w:t>Nested</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p w14:paraId="`,
		`<w:t>After.</w:t></w:r></w:p><w:tbl>`,
		`<w:t>Last</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:footnote><w:footnote w:id="2"><w:p w14:paraId="`,
		`<w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>Plain.</w:t></w:r></w:p></w:footnote>`,
	} {
		if !strings.Contains(notes, w) {
			t.Errorf("footnotes part has no %s:\n%s", w, notes)
		}
	}
	if n := strings.Count(notes, "<w:footnoteRef/>"); n != 2 {
		t.Errorf("footnotes part has %d note marks, want 2:\n%s", n, notes)
	}
	// Every paragraph but the two separators' has an id, the tables'
	// cells included.
	if n, ps := strings.Count(notes, "w14:paraId="), strings.Count(notes, "<w:p ")+strings.Count(notes, "<w:p>")-2; n != ps {
		t.Errorf("footnotes part has %d paragraph ids for %d paragraphs:\n%s", n, ps, notes)
	}
	if rels := createdPart(t, out, "/word/_rels/footnotes.xml.rels"); !strings.Contains(rels, `Target="https://example.com/c" TargetMode="External"`) {
		t.Errorf("the cell's link has no relationship of the footnotes part:\n%s", rels)
	}
	end := createdPart(t, out, "/word/endnotes.xml")
	if !strings.Contains(end, `<w:t xml:space="preserve"> </w:t></w:r><w:r><w:t>E</w:t></w:r></w:p><w:tbl>`) || !strings.Contains(end, `<w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:endnote>`) {
		t.Errorf("endnotes part does not hold the note's paragraph and table:\n%s", end)
	}
	m := markupOf(t, out)
	_, gotNotes, _ := strings.Cut(sameNotesContent(m), "\nnotes:\n")
	for _, w := range []string{
		`<td style="background-color:#FFFF00;" colspan="2">`, `<a href="https://example.com/c">cell link</a>`,
		`<td rowspan="2"`, `>Nested</p>`, `>After.</p>`, `>Last</p>`, `endnote 1: <p data-style="EndnoteText"><opaque data-kind="note-mark"></opaque> E</p>`,
	} {
		if !strings.Contains(gotNotes, w) {
			t.Errorf("read of the created notes has no %s:\n%s", w, gotNotes)
		}
	}
	again := markupOf(t, created(t, m))
	if a, b := sameNotesContent(m), sameNotesContent(again); a != b {
		t.Errorf("read's markup of a note with tables does not read the same when created again:\n%s", firstDifference(a, b))
	}
}

// TestCreateReadNotesTableRefusals: what a note's table cannot hold is
// refused at a path into the HTML, as in the note's own paragraphs, and
// a note opening with a table (its mark in a cell) is refused by name.
func TestCreateReadNotesTableRefusals(t *testing.T) {
	mark := `<opaque data-ref="opaque:1" data-kind="note-mark"></opaque>`
	doc := func(cell string) string {
		return `<p>a<sup data-note="footnote" data-note-id="1"><a>1</a></sup></p><aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p>` +
			mark + ` x</p><table><tr><td>` + cell + `</td></tr></table></div></aside>`
	}
	for _, c := range []struct{ in, path, msg string }{
		{`<p>a<sup data-note="footnote" data-note-id="1"><a>1</a></sup></p><aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><table><tr><td><p>` + mark + ` x</p></td></tr></table><p>y</p></div></aside>`,
			"html<aside>", "footnote 1 in <aside data-notes> has a table before its first paragraph"},
		{doc(`<p>` + mark + ` y</p>`), "html", "footnote 1 in <aside data-notes>: data-ref opaque:1 is a placeholder"},
		{doc(`<p data-style="Funotentext">y</p>`), "html@data-style", `footnote 1 in <aside data-notes>: data-style "Funotentext" names no paragraph style`},
		{doc(`<ol><li>y</li></ol>`), "html<footnote>", "list item"},
		{doc(`<p>y<footnote>z</footnote></p>`), "html<footnote>", "a footnote's body cannot hold"},
		{doc(`<p>y<img src="data:image/png;base64,iVBORw0KGgo="></p>`), "html<img>", "footnote 1 in <aside data-notes>:"},
		{doc(`<table><tr><td><p>` + mark + `</p></td></tr></table>`), "html", "footnote 1 in <aside data-notes>: data-ref opaque:1 is a placeholder"},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != c.path || !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%s: %v, want invalid_operation at %s (%s)", c.in, err, c.path, c.msg)
		}
	}
}
