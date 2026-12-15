package create

import (
	"errors"
	"maps"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
)

// Ruling B33 (2026-12-15): <opaque data-kind="note-mark"> without
// data-ref is the mark of a new note; a data-ref on it, as read shows
// it, is accepted and not used.

// markRef matches the data-ref of a note mark in read's markup.
var markRef = regexp.MustCompile(`(<opaque) data-ref="[^"]*"( data-kind="note-mark">)`)

// partsModuloIDs returns every part of the package out by name, its
// paragraph ids (w14:paraId, which create derives from its input)
// blanked.
func partsModuloIDs(t *testing.T, out []byte) map[string]string {
	t.Helper()
	pkg, err := opc.OpenBytes(out, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	parts := map[string]string{}
	for _, n := range pkg.Names() {
		pt, err := pkg.Part(n)
		if err != nil {
			t.Fatal(err)
		}
		b, err := pt.Bytes()
		if err != nil {
			t.Fatal(err)
		}
		parts[n] = paraID.ReplaceAllString(string(b), `w14:paraId=""`)
	}
	return parts
}

// sameCreated reports the first part that differs between packages a
// and b, paragraph ids aside, and "" when none does.
func sameCreated(t *testing.T, a, b []byte) string {
	t.Helper()
	pa, pb := partsModuloIDs(t, a), partsModuloIDs(t, b)
	for _, n := range slices.Sorted(maps.Keys(pa)) {
		if pa[n] != pb[n] {
			return n + ":\n" + pa[n] + "\n" + pb[n]
		}
	}
	if len(pa) != len(pb) {
		return "the part lists"
	}
	return ""
}

// TestCreateBareNoteMark: the long form with a bare mark writes the
// bytes of the same markup with read's data-ref on the mark, and of the
// short form <footnote> (<endnote>) for a note of one paragraph
// (paragraph ids aside: create derives them from its input).
func TestCreateBareNoteMark(t *testing.T) {
	for _, kind := range []string{"footnote", "endnote"} {
		short := `<p>Claim<` + kind + `>Source, <i>2024</i>.</` + kind + `> goes on.</p>`
		want := created(t, short)
		long := markupOf(t, want)
		if !markRef.MatchString(long) {
			t.Fatalf("%s: read shows no note mark with data-ref:\n%s", kind, long)
		}
		withRef := markRef.ReplaceAllString(long, `$1 data-ref="opaque:1"$2`)
		bare := markRef.ReplaceAllString(long, `$1$2`)
		for _, c := range []struct{ name, in string }{
			{"read's markup", long},
			{`data-ref="opaque:1"`, withRef},
			{"bare mark", bare},
		} {
			if d := sameCreated(t, want, created(t, c.in)); d != "" {
				t.Errorf("%s, %s: create writes other bytes than <%s>: %s", kind, c.name, kind, d)
			}
		}
	}
}

// TestCreateBareNoteMarks: two notes, both marks bare, are two notes,
// each with its one mark.
func TestCreateBareNoteMarks(t *testing.T) {
	mark := `<opaque data-kind="note-mark"></opaque>`
	out := created(t, `<p>a<sup data-note="footnote" data-note-id="x"><a>1</a></sup> b<sup data-note="footnote" data-note-id="y"><a>2</a></sup></p>`+
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="x"><p>`+mark+` One.</p></div>`+
		`<div data-note-body="footnote" data-note-id="y"><p>`+mark+` Two.</p><p>More.</p></div></aside>`)
	notes := createdPart(t, out, "/word/footnotes.xml")
	if n := strings.Count(notes, "<w:footnoteRef/>"); n != 2 {
		t.Errorf("%d note marks, want 2:\n%s", n, notes)
	}
	for _, w := range []string{`<w:footnote w:id="1">`, `>One.</w:t>`, `<w:footnote w:id="2">`, `>Two.</w:t>`, `>More.</w:t>`} {
		if !strings.Contains(notes, w) {
			t.Errorf("footnotes part has no %s:\n%s", w, notes)
		}
	}
}

// TestCreateBareNoteMarkRefusals: a second mark in one note, bare, is
// refused as one with data-ref is; a mark inside <del> or <ins>, bare or
// not, is refused (a new note's mark carries no revision markup, and
// dropping it would drop the revision); a bare placeholder of another kind is
// refused as before (it needs read's data-ref); a bare mark outside a
// note is too.
func TestCreateBareNoteMarkRefusals(t *testing.T) {
	ref := `<sup data-note="footnote" data-note-id="1"><a>1</a></sup>`
	mark := `<opaque data-kind="note-mark"></opaque>`
	aside := func(p string) string {
		return `<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1">` + p + `</div></aside>`
	}
	for _, c := range []struct{ name, in, path, msg string }{
		{"a second mark", `<p>a` + ref + `</p>` + aside(`<p>`+mark+` x</p><p>`+mark+` y</p>`), "html", "footnote 1 in <aside data-notes>: a note has one note mark"},
		{"a second mark in the first paragraph", `<p>a` + ref + `</p>` + aside(`<p>`+mark+` x`+mark+`</p>`), "html", "footnote 1 in <aside data-notes>: a note has one note mark"},
		{"a deleted bare mark", `<p>a` + ref + `</p>` + aside(`<p><del>`+mark+`</del> x</p>`), "html", "footnote 1 in <aside data-notes>: its note mark (<opaque data-kind=\"note-mark\">) is inside <del>"},
		{"an inserted bare mark", `<p>a` + ref + `</p>` + aside(`<p><ins>`+mark+`</ins> x</p>`), "html", "footnote 1 in <aside data-notes>: its note mark (<opaque data-kind=\"note-mark\">) is inside <ins>"},
		{"a deleted mark with data-ref", `<p>a` + ref + `</p>` + aside(`<p><del><opaque data-ref="opaque:1" data-kind="note-mark"></opaque></del> x</p>`), "html", "footnote 1 in <aside data-notes>: its note mark (<opaque data-kind=\"note-mark\">) is inside <del>"},
		{"another kind", `<p>a` + ref + `</p>` + aside(`<p>`+mark+` x<opaque data-kind="drawing"></opaque></p>`), "html", "needs the data-ref read gave it"},
		{"a mark outside a note", `<p>a` + mark + `</p>`, "html", "needs the data-ref read gave it"},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != c.path || !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%s: %v (%+v), want invalid_operation at %s (%s)", c.name, err, e, c.path, c.msg)
		}
	}
}
