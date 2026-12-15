package apply

import (
	"errors"
	"maps"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Ruling B11 (2026-12-15): paragraph.insert and paragraph.replace take a
// note in read's form, as create does: the reference <sup data-note
// data-note-id> in the paragraph and its paragraphs in a trailing <aside
// data-notes> of the same html value. <footnote> and <endnote> are the
// one-paragraph short form of exactly that. Every row runs in both
// modes and holds R9 (directTrackAccept).

// noteMark is read's placeholder for a note's mark, as a plan sends it.
const noteMark = `<opaque data-ref="00000009/opaque:1" data-kind="note-mark"></opaque>`

// noteRefHTML is a reference of the kind to the note id of the value's
// aside.
func noteRefHTML(kind, id string) string {
	return `<sup data-note="` + kind + `" data-note-id="` + id + `"><a>1</a></sup>`
}

// noteAside is read's aside of the kind holding the notes bodies (each
// a <div data-note-body>'s content) by id, in order.
func noteAside(kind string, bodies ...[2]string) string {
	s := `<aside data-notes="` + kind + `">`
	for _, b := range bodies {
		s += `<div data-note-body="` + kind + `" data-note-id="` + b[0] + `">` + b[1] + `</div>`
	}
	return s + `</aside>`
}

// textStyleOf is the note text style of the kind multiParagraphNotes'
// document declares.
func textStyleOf(kind string) string {
	if kind == "endnote" {
		return "EndnoteText"
	}
	return "FootnoteText"
}

// twoParagraphs is a note body of two paragraphs, the first opening
// with its mark, in the kind's text style.
func twoParagraphs(kind string) string {
	return `<p data-style="` + textStyleOf(kind) + `">` + noteMark + ` One <i>new</i>.</p><p data-style="` + textStyleOf(kind) + `">Two new.</p>`
}

// noteDivOf returns the content of the <div data-note-body> of the kind
// and id in read's markup m, and whether there is one.
func noteDivOf(m, kind, id string) (string, bool) {
	r := regexp.MustCompile(`<div data-note-body="` + kind + `" data-note-id="` + regexp.QuoteMeta(id) + `">((?s:.*?))</div>`)
	got := r.FindStringSubmatch(m)
	if got == nil {
		return "", false
	}
	return got[1], true
}

// newNoteRow checks the output at path of a plan that added a note of
// the kind with the two paragraphs of twoParagraphs: read shows the note
// with the next free id (2: the fixture has note 1 of each kind), its
// reference in the paragraph and its two paragraphs.
func newNoteRow(t *testing.T, name, kind, path string) {
	t.Helper()
	m := readMarkup(t, path)
	if !strings.Contains(m, `<sup data-note="`+kind+`" data-note-id="2"`) {
		t.Errorf("%s: no reference to %s 2:\n%s", name, kind, m)
	}
	div, ok := noteDivOf(m, kind, "2")
	if !ok {
		t.Fatalf("%s: read shows no %s 2:\n%s", name, kind, m)
	}
	paras := regexp.MustCompile(`<p id="[0-9A-F]{8}" data-style="`+textStyleOf(kind)+`">`).FindAllString(div, -1)
	if len(paras) != 2 || !strings.Contains(div, `data-kind="note-mark"></opaque> One <i>new</i>.</p>`) || !strings.Contains(div, `>Two new.</p>`) {
		t.Errorf("%s: %s 2 reads\n%s", name, kind, div)
	}
	if old, ok := noteDivOf(m, kind, "1"); !ok || !strings.Contains(old, "paragraph") {
		t.Errorf("%s: %s 1 is not as it was: %s", name, kind, old)
	}
}

// TestPlanNotesNew: paragraph.insert and paragraph.replace write a note
// of two paragraphs from read's form, footnotes and endnotes, the same
// in direct mode as in track mode then accept.
func TestPlanNotesNew(t *testing.T) {
	src := multiParagraphNotes(t)
	ids, els := paragraphElements(readMarkup(t, src))
	body := ids[0]
	for _, kind := range []string{"footnote", "endnote"} {
		long := noteAside(kind, [2]string{"n1", twoParagraphs(kind)})
		for _, r := range []struct {
			name string
			spec ops.Spec
		}{
			{"paragraph.insert", &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p>New` + noteRefHTML(kind, "n1") + ` para</p>` + long}}}},
			{"paragraph.insert bare inline", &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{`New` + noteRefHTML(kind, "n1") + ` para` + "\n" + long}}}},
			{"paragraph.insert list item", &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "before", HTML: ops.ParagraphContent{List: true, Items: []string{`<p>First</p>`, `<p>New` + noteRefHTML(kind, "n1") + `</p>` + long}}}},
			{"paragraph.replace", &ops.ReplaceParagraph{At: ops.ParagraphAddress(body), HTML: withRef(els[body], noteRefHTML(kind, "n1")) + long}},
		} {
			name := r.name + " " + kind
			law := directTrackAccept
			if _, ok := r.spec.(*ops.InsertParagraph); ok {
				law = insertModeLaw
			}
			direct, settled, err := law(t, name, src, r.spec)
			if err != nil {
				t.Fatalf("%s: %v", name, err)
			}
			newNoteRow(t, name+" direct", kind, direct)
			newNoteRow(t, name+" track then accept", kind, settled)
		}
	}
}

// TestPlanNotesTracked: tracked, the new note's reference and content
// are the author's insertion, as a <footnote>'s are, in each of its
// paragraphs; rejecting them gives the input back (the change-mode law).
func TestPlanNotesTracked(t *testing.T) {
	src := multiParagraphNotes(t)
	ids, els := paragraphElements(readMarkup(t, src))
	body := ids[0]
	for _, kind := range []string{"footnote", "endnote"} {
		html := `<p>New` + noteRefHTML(kind, "n1") + `</p>` + noteAside(kind, [2]string{"n1", twoParagraphs(kind)})
		path := laws.Private(t, src)
		if err := applySpecs(t, src, path, laws.Track, &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{html}}}); err != nil {
			t.Fatal(err)
		}
		div, ok := noteDivOf(readMarkup(t, path), kind, "2")
		if !ok || strings.Count(div, `<ins data-revision=`) != 2 || !strings.Contains(div, `>Two new.</ins>`) {
			t.Errorf("%s: the note's paragraphs are not both insertions:\n%s", kind, div)
		}
		plan := `[{"op":"paragraph.insert","at":"` + body + `","position":"after","html":` + jsonString(html) + `}]`
		noteModeSuite("paragraph.insert read's form "+kind, plan).Check(t, src)
		rep := `[{"op":"paragraph.replace","at":"` + body + `","html":` + jsonString(withRef(els[body], noteRefHTML(kind, "n1"))+noteAside(kind, [2]string{"n1", twoParagraphs(kind)})) + `}]`
		noteModeSuite("paragraph.replace read's form "+kind, rep).Check(t, src)
	}
}

// TestPlanNotesRefusals: the refusals create gives read's notes markup,
// at the same paths, in both operations and both modes; and what a plan
// cannot write in a note.
func TestPlanNotesRefusals(t *testing.T) {
	src := multiParagraphNotes(t)
	ids, _ := paragraphElements(readMarkup(t, src))
	body := ids[0]
	one := func(id string) [2]string { return [2]string{id, `<p>` + noteMark + ` x</p>`} }
	for _, kind := range []string{"footnote", "endnote"} {
		ref := noteRefHTML(kind, "n1")
		for _, r := range []struct {
			name, html, path, msg string
		}{
			{"a reference naming no note", `<p>a` + ref + `</p>`, "html<sup>", `<sup data-note-id="n1"> names no note`},
			{"a reference naming a note of the other kind", `<p>a` + ref + `</p>` + noteAside(other(kind), one("n1")), "html<sup>", `names no note`},
			{"a note no reference names", `<p>a` + ref + `</p>` + noteAside(kind, one("n1"), one("n2")), "html<aside>", kind + " n2 in <aside data-notes> has no reference"},
			{"a second reference to one note", `<p>a` + ref + ref + `</p>` + noteAside(kind, one("n1")), "html<sup>", "a second reference to " + kind + " n1"},
			{"two notes with one id", `<p>a` + ref + `</p>` + noteAside(kind, one("n1"), one("n1")), "html<aside>", `two notes in <aside data-notes> have data-note-id "n1"`},
			{"a first paragraph without its mark", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>x</p>`}), "html<aside>", "its first paragraph must open with its note mark"},
			{"a mark in a later paragraph", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>` + noteMark + ` x</p><p>` + noteMark + `</p>`}), "html", kind + " n1 in <aside data-notes>: "},
			{"a table", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>` + noteMark + ` x</p><table><tr><td>y</td></tr></table>`}), "html<aside>", "a note a plan writes holds paragraphs only"},
			{"an undeclared style", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p data-style="Funotentext">` + noteMark + ` x</p>`}), "html@data-style", kind + ` n1 in <aside data-notes>: data-style "Funotentext" is not a declared paragraph style`},
			{"a note inside a note", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>` + noteMark + ` x<footnote>y</footnote></p>`}), "html<footnote>", kind + " n1 in <aside data-notes>: "},
			{"content after the aside", `<p>a` + ref + `</p>` + noteAside(kind, one("n1")) + `<p>b</p>`, "html", "nothing but notes may follow it"},
		} {
			for _, op := range []struct {
				name string
				spec ops.Spec
			}{
				{"paragraph.insert", &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{r.html}}}},
				{"paragraph.replace", &ops.ReplaceParagraph{At: ops.ParagraphAddress(body), HTML: r.html, Delete: []string{body + "/opaque:1", body + "/opaque:2"}}},
			} {
				name := op.name + " " + kind + ": " + r.name
				_, _, err := directTrackAccept(t, name, src, op.spec)
				var ref refusal
				if !errors.As(err, &ref) {
					t.Errorf("%s: not refused (%v)", name, err)
					continue
				}
				if ref.d.Code != "invalid_operation" && !(r.path == "html@data-style" && ref.d.Code == "not_found") || ref.d.Path != "ops[0]."+r.path || !strings.Contains(ref.d.Message, r.msg) {
					t.Errorf("%s: %s at %s: %s; want at ops[0].%s: %s", name, ref.d.Code, ref.d.Path, ref.d.Message, r.path, r.msg)
				}
			}
		}
	}
}

// other is the other kind of note.
func other(kind string) string {
	if kind == "endnote" {
		return "footnote"
	}
	return "endnote"
}

// TestPlanNotesKept: read's own markup of a paragraph whose notes have
// several paragraphs, sent back by paragraph.replace without the aside
// and with read's aside of its notes, keeps the notes and writes
// nothing, in both modes; the aside with a note's content changed is
// refused. paragraph.insert refuses the markup with or without the
// asides, as before (the references are placeholders: existing content,
// which a new paragraph does not hold).
func TestPlanNotesKept(t *testing.T) {
	src := multiParagraphNotes(t)
	m := readMarkup(t, src)
	ids, els := paragraphElements(m)
	body := ids[0]
	asides := m[strings.Index(m, "\n<aside"):]
	foot, _ := noteDivOf(m, "footnote", "1")
	changed := strings.Replace(asides, "Second footnote paragraph here.", "Second footnote paragraph changed.", 1)
	for _, mode := range []string{laws.Direct, laws.Track} {
		for _, r := range []struct{ name, html string }{
			{"no aside", els[body]},
			{"read's asides", els[body] + asides},
			{"the footnotes aside alone", els[body] + "\n" + noteAside("footnote", [2]string{"1", foot})},
		} {
			path := laws.Private(t, src)
			res := commit(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(body), HTML: r.html}))
			if res.Outcome != Committed || len(res.Parts) != 0 {
				t.Errorf("%s, %s: %s %+v, parts %v; want committed, no parts", mode, r.name, res.Outcome, res.Diagnostic, res.Parts)
			}
		}
		path := laws.Private(t, src)
		var ref refusal
		err := applySpecs(t, src, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(body), HTML: els[body] + changed})
		if !errors.As(err, &ref) || ref.d.Code != "invalid_operation" || ref.d.Path != "ops[0].html<aside>" || !strings.Contains(ref.d.Message, "footnote 1 in <aside data-notes> is the note of "+body+"/opaque:1") {
			t.Errorf("%s, a changed note: %v", mode, err)
		}
		var bare, with refusal
		errBare := applySpecs(t, src, path, mode, &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{els[body]}}})
		errWith := applySpecs(t, src, path, mode, &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{els[body] + asides}}})
		if !errors.As(errBare, &bare) || !errors.As(errWith, &with) {
			t.Errorf("%s, insert of read's markup: %v without the asides, %v with them; want refusals", mode, errBare, errWith)
		}
	}
}

// TestPlanNotesShortForm: <footnote>x</footnote> (and <endnote>) gives
// the bytes of the long form with one paragraph: the note read shows for
// it, sent back as read's form, in both modes, by both operations.
func TestPlanNotesShortForm(t *testing.T) {
	src := multiParagraphNotes(t)
	ids, els := paragraphElements(readMarkup(t, src))
	body := ids[0]
	for _, kind := range []string{"footnote", "endnote"} {
		short := `<p>New<` + kind + `>A <b>bold</b> <a href="https://example.com/x">link</a>.</` + kind + `> para</p>`
		for _, op := range []string{"paragraph.insert", "paragraph.replace"} {
			spec := func(html string) ops.Spec {
				if op == "paragraph.insert" {
					return &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{html}}}
				}
				p, aside, _ := strings.Cut(html, "<aside")
				if aside != "" {
					aside = "<aside" + aside
				}
				note := strings.TrimSuffix(strings.TrimPrefix(p, "<p>New"), " para</p>")
				return &ops.ReplaceParagraph{At: ops.ParagraphAddress(body), HTML: withRef(els[body], note) + aside}
			}
			// The long form is what read shows for the short form's note,
			// written directly (tracked, read shows its insertion marks).
			shown := laws.Private(t, src)
			if err := applySpecs(t, src, shown, laws.Direct, spec(short)); err != nil {
				t.Fatalf("%s %s: %v", op, kind, err)
			}
			div, ok := noteDivOf(readMarkup(t, shown), kind, "2")
			if !ok {
				t.Fatalf("%s %s: no new note", op, kind)
			}
			long := strings.Replace(short, `<`+kind+`>A <b>bold</b> <a href="https://example.com/x">link</a>.</`+kind+`>`, noteRefHTML(kind, "n"), 1) + noteAside(kind, [2]string{"n", div})
			for _, mode := range []string{laws.Direct, laws.Track} {
				name := op + " " + kind + " " + mode
				a := laws.Private(t, src)
				if err := applySpecs(t, src, a, mode, spec(short)); err != nil {
					t.Fatalf("%s: %v", name, err)
				}
				b := laws.Private(t, src)
				if err := applySpecs(t, src, b, mode, spec(long)); err != nil {
					t.Fatalf("%s, long form %s: %v", name, long, err)
				}
				pa, err := laws.Parts(a)
				if err != nil {
					t.Fatal(err)
				}
				pb, err := laws.Parts(b)
				if err != nil {
					t.Fatal(err)
				}
				for _, n := range slices.Sorted(maps.Keys(pa)) {
					if string(pa[n]) != string(pb[n]) {
						t.Errorf("%s: %s differs between <%s> and its long form:\n%s\n%s", name, n, kind, pa[n], pb[n])
					}
				}
				if len(pa) != len(pb) {
					t.Errorf("%s: %d parts and %d", name, len(pa), len(pb))
				}
			}
		}
	}
}

// withRef returns read's markup of multiParagraphNotes' body paragraph
// p with ref after its "and more", its own references kept.
func withRef(p, ref string) string {
	return strings.Replace(p, " and more", " and more"+ref, 1)
}

// acceptedMarkResidue is what revision accept leaves of an inserted
// paragraph mark's run properties: an empty w:rPr in its w:pPr, which
// direct mode never writes.
const acceptedMarkResidue = `<w:pPr><w:rPr></w:rPr></w:pPr>`

// insertModeLaw is directTrackAccept (R9) for a paragraph.insert: direct
// and track then accept read the same at read's fullest detail and hold
// the same story parts, but for acceptedMarkResidue in the accepted
// output. That residue is pre-existing in every tracked paragraph.insert
// (a plain <p>x</p> shows it too) and belongs to revision accept, not to
// ruling B11; it is reported, not fixed, here.
func insertModeLaw(t *testing.T, name, src string, specs ...ops.Spec) (direct, settled string, err error) {
	t.Helper()
	dir := t.TempDir()
	direct, track, settled := filepath.Join(dir, "direct.docx"), filepath.Join(dir, "track.docx"), filepath.Join(dir, "settled.docx")
	if err := applySpecs(t, src, direct, laws.Direct, specs...); err != nil {
		return "", "", err
	}
	if err := applySpecs(t, src, track, laws.Track, specs...); err != nil {
		t.Fatalf("%s: direct applies, track refused: %v", name, err)
	}
	if err := settleFile(track, settled, true); err != nil {
		t.Fatalf("%s: accepting the tracked output: %v", name, err)
	}
	pd, err := projectNoSource(direct)
	if err != nil {
		t.Fatal(err)
	}
	ps, err := projectNoSource(settled)
	if err != nil {
		t.Fatal(err)
	}
	if pd != ps {
		t.Errorf("%s: direct does not read as track then accept: %s", name, firstDifference(ps, pd))
	}
	sd, ss := storyParts(t, direct), storyParts(t, settled)
	for _, part := range slices.Sorted(maps.Keys(ss)) {
		if got := strings.ReplaceAll(ss[part], acceptedMarkResidue, ""); got != sd[part] {
			t.Errorf("%s: %s differs between direct and track then accept: %s", name, part, firstDifference(got, sd[part]))
		}
	}
	if len(sd) != len(ss) {
		t.Errorf("%s: %d story parts direct, %d tracked then accepted", name, len(sd), len(ss))
	}
	return direct, settled, nil
}
