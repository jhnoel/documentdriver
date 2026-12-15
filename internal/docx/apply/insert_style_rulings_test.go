package apply

import (
	"bytes"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Rulings B30 and B27 (2026-12-15) for paragraph.insert. B30: a block
// element states the paragraph: <p>…</p> makes a paragraph with exactly
// the style and paragraph CSS the element gives (none named: the
// default paragraph style); bare inline content is the content alone,
// and only then does the operation choose the style (the anchor's next
// style, or a copy of its properties). B27: when the operation must read
// the styles part to decide the new paragraph's style and cannot, it
// refuses unreadable_target at ops[n]; an insert that needs no lookup is
// not refused. Every applying row also holds R9 (insertModeLaw).

// b30Doc is a centred Heading1 whose next style is BodyText, then a
// plain paragraph; it returns the path and the two addresses.
func b30Doc(t *testing.T) (path, head, body string) {
	t.Helper()
	src := builtDoc(t, `<h1 style="text-align:center">Head</h1><p>Body</p>`)
	styles := partOf(t, src, "word/styles.xml")
	h1 := `<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/>`
	if !strings.Contains(styles, h1) {
		t.Fatalf("the template's Heading1: %s", styles)
	}
	styles = strings.Replace(styles, h1, strings.Replace(h1, `<w:next w:val="Normal"/>`, `<w:next w:val="BodyText"/>`, 1), 1)
	styles = strings.Replace(styles, `</w:styles>`, `<w:style w:type="paragraph" w:styleId="BodyText"><w:name w:val="Body Text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="120"/></w:pPr></w:style></w:styles>`, 1)
	path = withPart(t, src, t.TempDir(), "word/styles.xml", styles)
	ids, els := paragraphElements(readMarkup(t, path))
	if len(ids) != 2 || els[ids[0]] != `<h1 id="`+ids[0]+`" data-style="Heading1" style="text-align:center;">Head</h1>` {
		t.Fatalf("the fixture reads as %v", els)
	}
	return path, ids[0], ids[1]
}

// newParagraphs returns read's elements of the paragraphs of the
// document at path that the document at src does not have, in order.
func newParagraphs(t *testing.T, src, path string) []string {
	t.Helper()
	old, _ := paragraphElements(readMarkup(t, src))
	ids, els := paragraphElements(readMarkup(t, path))
	var out []string
	for _, id := range ids {
		if !slices.Contains(old, id) {
			out = append(out, idAttr.ReplaceAllString(els[id], ""))
		}
	}
	return out
}

// idAttr matches a paragraph element's id attribute as read writes it.
var idAttr = regexp.MustCompile(` id="[^"]*"`)

// TestInsertBlockStatesParagraph runs the B30 rows: each in both modes,
// direct reading and storing as track then accept all.
func TestInsertBlockStatesParagraph(t *testing.T) {
	src, head, _ := b30Doc(t)
	for _, r := range []struct {
		name  string
		items []string
		list  bool
		want  []string
	}{
		{"a <p> after the heading", []string{`<p>x</p>`}, false, []string{`<p>x</p>`}},
		{"bare inline content after the heading", []string{`x`}, false, []string{`<p data-style="BodyText">x</p>`}},
		{"a <p> with CSS", []string{`<p style="text-align:right">x</p>`}, false, []string{`<p style="text-align:right;">x</p>`}},
		{"a heading element", []string{`<h2>x</h2>`}, false, []string{`<h2 data-style="Heading2">x</h2>`}},
		{"the list form", []string{`<p>a</p>`, `b`, `<h2>c</h2>`, `<p data-style="Quote">d</p>`}, true,
			[]string{`<p>a</p>`, `<p data-style="BodyText">b</p>`, `<h2 data-style="Heading2">c</h2>`, `<p data-style="Quote">d</p>`}},
	} {
		spec := &ops.InsertParagraph{At: ops.InsertAnchor(head), Position: "after", HTML: ops.ParagraphContent{List: r.list, Items: r.items}}
		direct, settled := insertModeLaw(t, r.name, src, spec)
		for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
			if got := newParagraphs(t, src, path); !slices.Equal(got, r.want) {
				t.Errorf("%s, %s: the new paragraphs read %q, want %q", r.name, mode, got, r.want)
			}
		}
		// Tracked, each new paragraph is one insertion: its content and
		// mark inserted, and no recorded property change.
		track := filepath.Join(t.TempDir(), "track.docx")
		if err := applySpecs(t, src, track, laws.Track, spec); err != nil {
			t.Fatalf("%s, track: %v", r.name, err)
		}
		doc := mainXML(t, track)
		for _, ins := range insertedParagraphs(doc) {
			if strings.Contains(ins, "pPrChange") || strings.Contains(ins, "<w:del ") || !strings.Contains(ins, "<w:ins ") {
				t.Errorf("%s, track: the new paragraph is not one tracked insertion: %s", r.name, ins)
			}
		}
		if n := len(insertedParagraphs(doc)); n != len(r.items) {
			t.Errorf("%s, track: %d paragraphs with an inserted mark, want %d", r.name, n, len(r.items))
		}
	}
}

// insertedMark matches a w:p element whose mark is a tracked insertion.
var insertedMark = regexp.MustCompile(`<w:p [^>]*>(?:<w:pPr>.*?<w:rPr><w:ins [^>]*/>.*?</w:pPr>).*?</w:p>`)

// insertedParagraphs are the paragraphs of a document part whose mark
// is a tracked insertion.
func insertedParagraphs(doc string) []string {
	return insertedMark.FindAllString(doc, -1)
}

// TestInsertUnreadableStyles runs the B27 rows on the B30 fixture with
// word/styles.xml cut in half: an insert that must look the next style
// up refuses at ops[0] and writes nothing; one whose style is named
// refuses at the field naming it; one that needs no lookup applies.
func TestInsertUnreadableStyles(t *testing.T) {
	good, head, body := b30Doc(t)
	styles := partOf(t, good, "word/styles.xml")
	src := withPart(t, good, t.TempDir(), "word/styles.xml", styles[:len(styles)/2])
	at := ops.InsertAnchor(head)
	for _, c := range []struct {
		name string
		op   ops.Spec
		path string // "" when the plan applies
	}{
		{"bare inline content after a paragraph", &ops.InsertParagraph{At: at, Position: "after", HTML: ops.ParagraphContent{Items: []string{"x"}}}, "ops[0]"},
		{"bare inline content in the list form", &ops.InsertParagraph{At: at, Position: "after", HTML: ops.ParagraphContent{List: true, Items: []string{"<p>a</p>", "b"}}}, "ops[0]"},
		{"an empty paragraph after a paragraph", &ops.InsertParagraph{At: at, Position: "after"}, "ops[0]"},
		{"a <p> naming a style", &ops.InsertParagraph{At: at, Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p data-style="Quote">x</p>`}}}, "ops[0].html"},
		{"a <p> with no style", &ops.InsertParagraph{At: at, Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p>x</p>`}}}, ""},
		{"a <p> with CSS", &ops.InsertParagraph{At: at, Position: "after", HTML: ops.ParagraphContent{Items: []string{`<p style="text-align:right">x</p>`}}}, ""},
		{"bare inline content before a paragraph", &ops.InsertParagraph{At: ops.InsertAnchor(body), Position: "before", HTML: ops.ParagraphContent{Items: []string{"x"}}}, ""},
		{"text.insert into a paragraph", &ops.InsertText{At: ops.ParagraphAddress(body), Position: "after", With: new("x")}, ""},
	} {
		for _, mode := range []string{laws.Direct, laws.Track} {
			out := filepath.Join(t.TempDir(), "out.docx")
			err := applySpecs(t, src, out, mode, c.op)
			if c.path == "" {
				if err != nil {
					t.Errorf("%s, %s: %v", c.name, mode, err)
				}
				continue
			}
			r, ok := err.(refusal)
			if !ok {
				t.Errorf("%s, %s: %v, want unreadable_target at %s", c.name, mode, err, c.path)
				continue
			}
			d := r.d
			if d.Code != "unreadable_target" || d.Path != c.path || !strings.Contains(d.Detail, "word/styles.xml") ||
				!strings.Contains(d.Detail, "line") || engineForm(d.Message) != "" {
				t.Errorf("%s, %s: %s at %s: %q (%q)", c.name, mode, d.Code, d.Path, d.Message, d.Detail)
			}
			if !bytes.Equal(mustRead(t, out), mustRead(t, src)) {
				t.Errorf("%s, %s: a refused plan wrote the document", c.name, mode)
			}
		}
	}
}

// acceptedMarkResidue matches what revision.accept leaves of an inserted
// paragraph mark's record when the plan made the containers for it: an
// emptied w:rPr, and the w:pPr it then leaves empty. Direct mode never
// makes them. read does not show the difference; it is revise.Settle's
// (pre-existing, outside this task: see the T27 report).
var acceptedMarkResidue = regexp.MustCompile(`<w:pPr><w:rPr></w:rPr></w:pPr>|<w:rPr></w:rPr>`)

// insertModeLaw is R9 for a paragraph.insert plan: direct and track then
// accept all read the same at read's fullest detail, and hold the same
// story parts modulo volatileAttr and, in the settled output only,
// acceptedMarkResidue. It returns the two outputs.
func insertModeLaw(t *testing.T, name, src string, spec ops.Spec) (direct, settled string) {
	t.Helper()
	dir := t.TempDir()
	direct, settled = filepath.Join(dir, "direct.docx"), filepath.Join(dir, "settled.docx")
	track := filepath.Join(dir, "track.docx")
	for mode, out := range map[string]string{laws.Direct: direct, laws.Track: track} {
		if err := applySpecs(t, src, out, mode, spec); err != nil {
			t.Fatalf("%s, %s: %v", name, mode, err)
		}
	}
	if err := settleFile(track, settled, true); err != nil {
		t.Fatalf("%s: accepting the tracked output: %v", name, err)
	}
	pd, errD := projectNoSource(direct)
	ps, errS := projectNoSource(settled)
	if errD != nil || errS != nil {
		t.Fatalf("%s: read: %v, %v", name, errD, errS)
	}
	if pd != ps {
		t.Errorf("%s: direct does not read as track then accept: %s", name, firstDifference(ps, pd))
	}
	want := storyParts(t, direct)
	for part, body := range storyParts(t, settled) {
		if got := acceptedMarkResidue.ReplaceAllString(body, ""); got != want[part] {
			t.Errorf("%s: %s differs between direct and track then accept: %s", name, part, firstDifference(got, want[part]))
		}
		delete(want, part)
	}
	for part := range want {
		t.Errorf("%s: %s is only in the direct output", name, part)
	}
	return direct, settled
}
