package apply

import (
	"bytes"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Rulings B10 (2026-12-15): replaced, a paragraph takes the block
// element's CSS as its own: a paragraph property read shows on it that
// the html leaves out is removed, and it then inherits. Properties read
// does not show are kept; bare inline content keeps the paragraph's
// properties; paragraph.format sets only the fields it is given. Every
// row also holds R9 (directTrackAccept).

// b10Doc is a heading, a centred and indented paragraph and a centred
// one, as create builds them; it returns the path and their addresses.
func b10Doc(t *testing.T) (path string, ids []string) {
	t.Helper()
	path = builtDoc(t, `<h1>Head</h1><p style="text-align:center;margin-left:36pt;text-indent:18pt">Mid</p><p style="text-align:center">C</p>`)
	ids, els := paragraphElements(readMarkup(t, path))
	if len(ids) != 3 || !strings.Contains(els[ids[1]], `style="margin-left:36pt;text-align:center;text-indent:18pt;"`) || !strings.Contains(els[ids[2]], `style="text-align:center;"`) {
		t.Fatalf("the fixture reads as %v", els)
	}
	return path, ids
}

// pPrOf is the w:pPr of the paragraph with stored id in the document
// part at path, "" for none.
func pPrOf(t *testing.T, path, id string) string {
	t.Helper()
	return regexp.MustCompile(`<w:pPr>.*?</w:pPr>`).FindString(bodyParagraph(mainXML(t, path), id))
}

// TestReplaceTakesBlockCSS runs the ruling's paragraph.replace rows.
func TestReplaceTakesBlockCSS(t *testing.T) {
	src, ids := b10Doc(t)
	head, mid, c := ids[0], ids[1], ids[2]
	keep := writeDocx(t, `<w:p w14:paraId="0000000A"><w:pPr><w:keepNext/><w:jc w:val="center"/></w:pPr><w:r><w:t>k</w:t></w:r></w:p>`+
		`<w:p w14:paraId="0000000B"><w:pPr><w:ind w:leftChars="200" w:left="420"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`)
	for _, r := range []struct {
		name, src, id, html string
		// reads is the paragraph's element read shows after; inPPr and
		// notInPPr are what its w:pPr holds and lacks.
		reads           string
		inPPr, notInPPr []string
		// runs: the change keeps characters of a run (directTrackAcceptRuns).
		runs bool
	}{
		{"a <p> with no CSS on a centred paragraph", src, c, `<p>C</p>`, `<p id="` + c + `">C</p>`, nil, []string{"<w:jc"}, false},
		{"a <p> keeping one of three properties", src, mid, `<p style="margin-left:36pt">Mid</p>`, `<p id="` + mid + `" style="margin-left:36pt;">Mid</p>`,
			[]string{`w:left="720"`}, []string{"<w:jc", "firstLine"}, false},
		{"a <p> changing one property and leaving out the rest", src, mid, `<p style="text-align:right">Mid</p>`, `<p id="` + mid + `" style="text-align:right;">Mid</p>`,
			[]string{`<w:jc w:val="right"/>`}, []string{"<w:ind"}, false},
		{"bare inline content keeps the properties", src, c, `C2`, `<p id="` + c + `" style="text-align:center;">C2</p>`, []string{`<w:jc w:val="center"/>`}, nil, true},
		{"a <p> with CSS on a heading", src, head, `<p style="text-align:center">Head</p>`, `<p id="` + head + `" style="text-align:center;">Head</p>`,
			[]string{`<w:jc w:val="center"/>`}, []string{"<w:pStyle"}, false},
		{"a property the heading only inherits is not written", src, head, `<h1>Head two</h1>`, `<h1 id="` + head + `" data-style="Heading1">Head two</h1>`, nil, []string{"<w:spacing", "<w:keepNext"}, false},
		{"a property read does not show is kept", keep, "0000000A", `<p>k</p>`, `<p id="0000000A">k</p>`, []string{"<w:keepNext/>"}, []string{"<w:jc"}, false},
		{"a character-unit indent goes with its property", keep, "0000000B", `<p>x</p>`, `<p id="0000000B">x</p>`, nil, []string{"<w:ind"}, false},
	} {
		law := directTrackAccept
		if r.runs {
			law = directTrackAcceptRuns
		}
		direct, settled, err := law(t, r.name, r.src, &ops.ReplaceParagraph{At: ops.ParagraphAddress(r.id), HTML: r.html})
		if err != nil {
			t.Fatalf("%s: %v", r.name, err)
		}
		for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
			if _, els := paragraphElements(readMarkup(t, path)); els[r.id] != r.reads {
				t.Errorf("%s, %s: reads\n%s\nwant\n%s", r.name, mode, els[r.id], r.reads)
			}
			ppr := pPrOf(t, path, r.id)
			for _, s := range r.inPPr {
				if !strings.Contains(ppr, s) {
					t.Errorf("%s, %s: w:pPr lacks %s: %s", r.name, mode, s, ppr)
				}
			}
			for _, s := range r.notInPPr {
				if strings.Contains(ppr, s) {
					t.Errorf("%s, %s: w:pPr keeps %s: %s", r.name, mode, s, ppr)
				}
			}
		}
	}
	// Tracked, the removal is a recorded property change whose snapshot
	// holds the removed alignment.
	track := filepath.Join(t.TempDir(), "track.docx")
	if err := applySpecs(t, src, track, laws.Track, &ops.ReplaceParagraph{At: ops.ParagraphAddress(c), HTML: `<p>C</p>`}); err != nil {
		t.Fatal(err)
	}
	if ppr := bodyParagraph(mainXML(t, track), c); !regexp.MustCompile(`<w:pPrChange [^>]*><w:pPr><w:jc w:val="center"/></w:pPr></w:pPrChange>`).MatchString(ppr) {
		t.Errorf("track: no w:pPrChange recording the alignment: %s", ppr)
	}
}

// TestReplaceOwnMarkupWritesNothing: read's own markup of each paragraph
// of the B10 fixtures, sent back through paragraph.replace, writes
// nothing in either mode, also where a paragraph sets a property to
// the value it inherits (its w:spacing w:after equals Normal's 8pt), which
// read does not show and the html therefore leaves out.
func TestReplaceOwnMarkupWritesNothing(t *testing.T) {
	src, ids := b10Doc(t)
	doc := mainXML(t, src)
	c := bodyParagraph(doc, ids[2])
	if !strings.Contains(c, `<w:jc w:val="center"/>`) {
		t.Fatalf("fixture: %s", c)
	}
	src = withPart(t, src, t.TempDir(), "word/document.xml", strings.Replace(doc, c, strings.Replace(c, `<w:jc w:val="center"/>`, `<w:spacing w:after="160"/><w:jc w:val="center"/>`, 1), 1))
	keep := writeDocx(t, `<w:p w14:paraId="0000000A"><w:pPr><w:keepNext/><w:jc w:val="center"/><w:spacing w:before="0"/></w:pPr><w:r><w:t>k</w:t></w:r></w:p>`)
	for _, in := range []string{src, keep} {
		ids, els := paragraphElements(readMarkup(t, in))
		for _, id := range ids {
			for _, mode := range []string{laws.Direct, laws.Track} {
				out := filepath.Join(t.TempDir(), "out.docx")
				if err := applySpecs(t, in, out, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}); err != nil {
					t.Fatalf("%s %s: %v", id, mode, err)
				}
				if !bytes.Equal(mustRead(t, out), mustRead(t, in)) {
					t.Errorf("%s %s: read's own markup %s wrote %s", id, mode, els[id], pPrOf(t, out, id))
				}
			}
		}
	}
}

// TestFormatKeepsOtherProperties: paragraph.format sets only the fields
// it is given (the B10 ruling leaves it as it is).
func TestFormatKeepsOtherProperties(t *testing.T) {
	src, ids := b10Doc(t)
	direct, _, err := directTrackAccept(t, "paragraph.format space_after", src, &ops.FormatParagraph{At: ops.OneParagraph(ops.ParagraphAddress(ids[1])), SpaceAfter: new(ops.Points(120))})
	if err != nil {
		t.Fatal(err)
	}
	if _, els := paragraphElements(readMarkup(t, direct)); !strings.Contains(els[ids[1]], `margin-left:36pt;`) || !strings.Contains(els[ids[1]], `text-align:center;`) || !strings.Contains(els[ids[1]], `text-indent:18pt;`) {
		t.Errorf("paragraph.format dropped a property: %s", els[ids[1]])
	}
}
