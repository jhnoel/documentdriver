package apply

import (
	"errors"
	"maps"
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
			direct, settled, err := directTrackAccept(t, name, src, r.spec)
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
			{"a second bare mark", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>` + bareMark + ` x</p><p>` + bareMark + `</p>`}), "html", kind + " n1 in <aside data-notes>: a note has one note mark"},
			{"a deleted bare mark", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p><del>` + bareMark + `</del> x</p>`}), "html", kind + ` n1 in <aside data-notes>: its note mark (<opaque data-kind="note-mark">) is inside <del>`},
			{"an inserted mark", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p><ins>` + noteMark + `</ins> x</p>`}), "html", kind + ` n1 in <aside data-notes>: its note mark (<opaque data-kind="note-mark">) is inside <ins>`},
			{"a bare placeholder of another kind", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>` + bareMark + ` x<opaque data-kind="drawing"></opaque></p>`}), "html", "needs the data-ref read gave it"},
			{"a bare mark outside a note", `<p>a` + bareMark + ref + `</p>` + noteAside(kind, one("n1")), "html", "needs the data-ref read gave it"},
			{"a table, bare mark", `<p>a` + ref + `</p>` + noteAside(kind, [2]string{"n1", `<p>` + bareMark + ` x</p><table><tr><td>y</td></tr></table>`}), "html<aside>", kind + " n1 in <aside data-notes> has a table: a note a plan writes holds paragraphs only"},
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
			if !markRefOf.MatchString(long) {
				t.Fatalf("%s %s: read shows no note mark with data-ref: %s", op, kind, long)
			}
			// Ruling B33: the mark of a new note is sent bare, or with any
			// data-ref (read's, or opaque:1), which is not used.
			for _, form := range []struct{ name, html string }{
				{"long form", long},
				{`long form, data-ref="opaque:1"`, markRefOf.ReplaceAllString(long, `$1 data-ref="opaque:1"$2`)},
				{"long form, bare mark", markRefOf.ReplaceAllString(long, `$1$2`)},
			} {
				for _, mode := range []string{laws.Direct, laws.Track} {
					name := op + " " + kind + " " + mode + ", " + form.name
					a := laws.Private(t, src)
					if err := applySpecs(t, src, a, mode, spec(short)); err != nil {
						t.Fatalf("%s: %v", name, err)
					}
					b := laws.Private(t, src)
					if err := applySpecs(t, src, b, mode, spec(form.html)); err != nil {
						t.Fatalf("%s %s: %v", name, form.html, err)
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
							t.Errorf("%s: %s differs between <%s> and the long form:\n%s\n%s", name, n, kind, pa[n], pb[n])
						}
					}
					if len(pa) != len(pb) {
						t.Errorf("%s: %d parts and %d", name, len(pa), len(pb))
					}
				}
			}
		}
	}
}

// markRefOf matches the data-ref of a note mark in read's markup.
var markRefOf = regexp.MustCompile(`(<opaque) data-ref="[^"]*"( data-kind="note-mark">)`)

// bareMark is the mark of a new note as a plan may send it (ruling
// B33): without data-ref.
const bareMark = `<opaque data-kind="note-mark"></opaque>`

// TestPlanNotesBareMarks: two new notes of one paragraph, both marks
// bare, are two notes, by both operations in both modes (direct the
// same as track then accept).
func TestPlanNotesBareMarks(t *testing.T) {
	src := multiParagraphNotes(t)
	ids, els := paragraphElements(readMarkup(t, src))
	body := ids[0]
	for _, kind := range []string{"footnote", "endnote"} {
		refs := noteRefHTML(kind, "a") + " and" + noteRefHTML(kind, "b")
		aside := noteAside(kind, [2]string{"a", `<p data-style="` + textStyleOf(kind) + `">` + bareMark + ` Alpha.</p>`}, [2]string{"b", `<p data-style="` + textStyleOf(kind) + `">` + bareMark + ` Beta.</p><p data-style="` + textStyleOf(kind) + `">Beta two.</p>`})
		for _, r := range []struct {
			name string
			spec ops.Spec
		}{
			{"paragraph.insert", &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p>New` + refs + `</p>` + aside}}}},
			{"paragraph.replace", &ops.ReplaceParagraph{At: ops.ParagraphAddress(body), HTML: withRef(els[body], refs) + aside}},
		} {
			name := r.name + " " + kind
			direct, settled, err := directTrackAccept(t, name, src, r.spec)
			if err != nil {
				t.Fatalf("%s: %v", name, err)
			}
			for _, out := range []string{direct, settled} {
				m := readMarkup(t, out)
				two, ok2 := noteDivOf(m, kind, "2")
				three, ok3 := noteDivOf(m, kind, "3")
				if !ok2 || !ok3 || !strings.Contains(two, `data-kind="note-mark"></opaque> Alpha.</p>`) || !strings.Contains(three, `data-kind="note-mark"></opaque> Beta.</p>`) || !strings.Contains(three, `>Beta two.</p>`) || strings.Count(two+three, `data-kind="note-mark"`) != 2 {
					t.Errorf("%s: not two new notes, one mark each:\n%s", name, m)
				}
			}
		}
	}
}

// TestPlanNotesInsertKeptReference: paragraph.insert of read's markup of
// a paragraph with notes refuses the kept references (data-ref), saying
// how to ask for a new note (ruling B35); the same markup with data-ref
// left out of the references, and read's asides of their notes, writes
// new notes with the same content, in both modes.
func TestPlanNotesInsertKeptReference(t *testing.T) {
	src := multiParagraphNotes(t)
	m := readMarkup(t, src)
	ids, els := paragraphElements(m)
	body := ids[0]
	asides := m[strings.Index(m, "\n<aside"):]
	for _, mode := range []string{laws.Direct, laws.Track} {
		for _, html := range []string{els[body], els[body] + asides} {
			var ref refusal
			err := applySpecs(t, src, laws.Private(t, src), mode, &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{html}}})
			if !errors.As(err, &ref) || ref.d.Code != "invalid_operation" || ref.d.Path != "ops[0].html" || !strings.Contains(ref.d.Message, "a note reference with data-ref names a note of the document; for a new note leave out data-ref and give the note in an aside") {
				t.Errorf("%s, insert of read's markup: %v; want invalid_operation at ops[0].html saying how to write a new note", mode, err)
			}
		}
	}
	supRef := regexp.MustCompile(`(<sup data-note="(?:footnote|endnote)" data-note-id="[^"]*") data-ref="[^"]*"`)
	fresh := supRef.ReplaceAllString(els[body], `$1`) + asides
	direct, settled, err := directTrackAccept(t, "insert without data-ref", src, &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "after", HTML: ops.ParagraphContent{Items: []string{fresh}}})
	if err != nil {
		t.Fatalf("insert without data-ref: %v", err)
	}
	strip := regexp.MustCompile(` id="[^"]*"| data-ref="[^"]*"`)
	for _, out := range []string{direct, settled} {
		got := readMarkup(t, out)
		for _, kind := range []string{"footnote", "endnote"} {
			old, _ := noteDivOf(m, kind, "1")
			made, ok := noteDivOf(got, kind, "2")
			if !ok || strip.ReplaceAllString(made, "") != strip.ReplaceAllString(old, "") {
				t.Errorf("insert without data-ref: %s 2 is not a copy of %s 1:\n%s\n%s", kind, kind, old, made)
			}
			if one, _ := noteDivOf(got, kind, "1"); one != old {
				t.Errorf("insert without data-ref: %s 1 changed:\n%s\n%s", kind, old, one)
			}
		}
	}
}

// withRef returns read's markup of multiParagraphNotes' body paragraph
// p with ref after its "and more", its own references kept.
func withRef(p, ref string) string {
	return strings.Replace(p, " and more", " and more"+ref, 1)
}
