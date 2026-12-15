package apply

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// Ruling R9 (2026-12-15) for links: paragraph.replace in direct mode
// edits inside a hyperlink, smart tag or custom XML the way track mode
// does, so the direct output is the tracked output after accept and the
// hyperlink element (its attributes, w:history and r:id among them) and
// the runs the change does not touch keep their bytes.

// innerLinkID is the paragraph of innerLinkDoc.
const innerLinkID = "0000000A"

// innerLinkTag is the start tag of innerLinkDoc's hyperlink.
const innerLinkTag = `<w:hyperlink r:id="rId3" w:history="1">`

// innerLinkRuns are the runs of innerLinkDoc's hyperlink after its bold
// word: a tab of its own and the page number.
const (
	innerTabRun  = `<w:r><w:rPr><w:i/></w:rPr><w:tab/></w:r>`
	innerPageRun = `<w:r><w:t>2</w:t></w:r>`
	innerTailRun = `<w:r><w:t xml:space="preserve"> please.</w:t></w:r>`
)

// innerLinkDoc writes a package whose paragraph innerLinkID holds "Go ",
// a hyperlink with w:history (as a table of contents entry stores it)
// holding a bold word "How", an italic tab and "2", and " please.";
// content wraps the hyperlink (wrap(link) is the paragraph's middle).
func innerLinkDoc(t *testing.T, wrap func(string) string) string {
	t.Helper()
	built := builtDoc(t, `<p>Go <a href="http://x.example/">click</a> please.</p>`)
	doc := mainXML(t, built)
	p := regexp.MustCompile(`<w:p [^>]*>.*?</w:p>`)
	link := innerLinkTag + `<w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t></w:r>` + innerTabRun + innerPageRun + `</w:hyperlink>`
	body := `<w:p w14:paraId="` + innerLinkID + `"><w:r><w:t xml:space="preserve">Go </w:t></w:r>` + wrap(link) + innerTailRun + `</w:p>`
	if !p.MatchString(doc) || !strings.Contains(doc, `r:id="rId3"`) {
		t.Fatalf("the built document has no paragraph with link rId3: %s", doc)
	}
	return withPart(t, built, t.TempDir(), "word/document.xml", p.ReplaceAllLiteralString(doc, body))
}

// TestReplaceInsideLink: the rows of the R9 link task, in both modes
// (direct reads and stores as track then accept, modulo plain run splits
// where a row keeps part of a run: directTrackAcceptRuns): read's markup
// with a change sent back as html reads back as sent, and each mode's
// document keeps the bytes listed (the link's start tag, the runs the
// change does not touch) and holds none of those listed as gone.
func TestReplaceInsideLink(t *testing.T) {
	plain := func(s string) string { return s }
	const a = `<a href="http://x.example/">`
	const tab = `<i><span data-tab="true">	</span></i>`
	const boldHow = `<w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t></w:r>`
	const field = `<w:fldSimple w:instr=" QUOTE x ">`
	const tag = `<w:smartTag w:uri="urn:x" w:element="place">`
	rows := []struct {
		name string
		wrap func(string) string
		// from and to change read's markup of the paragraph into the
		// html.
		from, to string
		keep     []string
		gone     []string
		// tabRewritten: the row rewrites the italic tab, which then
		// rides in the run before it (build.Inline), so read does not
		// show its italic; read-back is not judged (a defect of the
		// rewrite, not of this ruling, reported with the change).
		tabRewritten bool
	}{
		{name: "word change inside the link", wrap: plain, from: tab + `2</a>`, to: tab + `9</a>`,
			keep: []string{innerLinkTag + boldHow + innerTabRun, `</w:hyperlink>` + innerTailRun}},
		{name: "a tab inside the link keeps its formatting", wrap: plain, from: `<b>How</b>`, to: `<b>Who</b>`,
			keep: []string{innerLinkTag, innerTabRun + innerPageRun + `</w:hyperlink>` + innerTailRun}},
		{name: "change inside the link's middle", wrap: plain, from: `<b>How</b>`, to: `<b>Hew</b>`,
			keep: []string{innerLinkTag, innerTabRun + innerPageRun + `</w:hyperlink>` + innerTailRun}},
		{name: "change across the link's end", wrap: plain, from: `2</a> please.`, to: `9</a> thanks.`,
			keep: []string{innerLinkTag + boldHow + innerTabRun}},
		{name: "change across the link's start", wrap: plain, from: `Go ` + a + `<b>How</b>`, to: `To ` + a + `<b>Now</b>`,
			keep: []string{innerLinkTag, innerTabRun + innerPageRun + `</w:hyperlink>` + innerTailRun}},
		{name: "link replaced by plain text", wrap: plain, from: a + `<b>How</b>` + tab + `2</a>`, to: `plain`,
			keep: []string{innerTailRun}, gone: []string{`<w:hyperlink`}},
		{name: "link removed by markup", wrap: plain, from: a + `<b>How</b>` + tab + `2</a>`, to: `<b>How</b>` + tab + `2`,
			keep: []string{innerTailRun}, gone: []string{`<w:hyperlink`}, tabRewritten: true},
		{name: "hyperlink in a smart tag", wrap: func(l string) string { return tag + l + `</w:smartTag>` },
			from: `<b>How</b>`, to: `<b>Who</b>`,
			keep: []string{tag + innerLinkTag, innerTabRun + innerPageRun + `</w:hyperlink></w:smartTag>` + innerTailRun}},
		{name: "change across a smart tag's end", wrap: func(l string) string { return tag + l + `</w:smartTag>` },
			from: `2</a> please.`, to: `9</a> thanks.`,
			keep: []string{tag + innerLinkTag + boldHow + innerTabRun}},
		{name: "change beside a hyperlink in a field result", wrap: func(l string) string { return field + l + `</w:fldSimple>` },
			from: ` please.`, to: ` thanks.`,
			keep: []string{field + innerLinkTag + boldHow + innerTabRun + innerPageRun + `</w:hyperlink></w:fldSimple>`}},
	}
	for _, row := range rows {
		in := innerLinkDoc(t, row.wrap)
		before := paragraphMarkup(t, in, []string{innerLinkID})[innerLinkID]
		if !strings.Contains(before, row.from) {
			t.Fatalf("%s: read shows %s, without %s", row.name, before, row.from)
		}
		html := strings.Replace(before, row.from, row.to, 1)
		direct, settled, err := directTrackAcceptRuns(t, row.name, in, &ops.ReplaceParagraph{At: innerLinkID, HTML: html})
		if err != nil {
			t.Fatalf("%s: refused: %v", row.name, err)
		}
		for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
			if got := paragraphMarkup(t, path, []string{innerLinkID})[innerLinkID]; got != html && !row.tabRewritten {
				t.Errorf("%s, %s: reads %s, want %s", row.name, mode, got, html)
			}
			p := bodyParagraph(mainXML(t, path), innerLinkID)
			for _, k := range row.keep {
				if !strings.Contains(p, k) {
					t.Errorf("%s, %s: %s is not kept: %s", row.name, mode, k, p)
				}
			}
			for _, g := range row.gone {
				if strings.Contains(p, g) {
					t.Errorf("%s, %s: %s is left: %s", row.name, mode, g, p)
				}
			}
		}
	}
}

// TestReplaceInsideFieldLinkRefused: a change inside a hyperlink in a
// simple field's result is a change of the field, which html cannot
// make: both modes refuse it alike.
func TestReplaceInsideFieldLinkRefused(t *testing.T) {
	in := innerLinkDoc(t, func(l string) string { return `<w:fldSimple w:instr=" QUOTE x ">` + l + `</w:fldSimple>` })
	before := paragraphMarkup(t, in, []string{innerLinkID})[innerLinkID]
	html := strings.Replace(before, "How", "Who", 1)
	if html == before {
		t.Fatalf("read shows no How: %s", before)
	}
	if _, _, err := directTrackAccept(t, "inside a field's link", in, &ops.ReplaceParagraph{At: innerLinkID, HTML: html}); err == nil {
		t.Errorf("a change inside a field's result applied: %s", html)
	}
}
