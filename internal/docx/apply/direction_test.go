package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// directionRun is a run of text s with properties rPr.
func directionRun(rPr, s string) string {
	if rPr != "" {
		rPr = "<w:rPr>" + rPr + "</w:rPr>"
	}
	return `<w:r>` + rPr + `<w:t xml:space="preserve">` + s + `</w:t></w:r>`
}

// joinedRuns is content without xml:space, each run joined to an equal
// one before it (the modes split runs differently).
func joinedRuns(content string) string {
	const end = "</w:t></w:r>"
	content = strings.ReplaceAll(content, ` xml:space="preserve"`, "")
	out, last := "", "-"
	for i, piece := range strings.Split(content, "<w:r>") {
		props, text, ok := strings.Cut(piece, "<w:t>")
		if !ok {
			props = "-"
		}
		switch {
		case i > 0 && ok && props == last && strings.HasSuffix(out, end):
			out = strings.TrimSuffix(out, end) + text
		case i > 0:
			out += "<w:r>" + piece
		default:
			out = piece
		}
		last = props
	}
	return out
}

// TestDirectionIsKept: a run's w:rtl goes to the text that takes its
// place, and text in w:bdo or w:dir is rewritten inside it, by
// paragraph.replace and text.replace, and so is text text.insert places
// beside it, directly and as a tracked change
// accepted; rejected, the paragraph is as it was. New text for text
// inside and outside a wrapper in one piece is refused.
func TestDirectionIsKept(t *testing.T) {
	const rtl, boldRTL, off = "<w:rtl/>", "<w:b/><w:rtl/>", `<w:rtl w:val="0"/>`
	run := directionRun
	bdo := func(s string) string { return `<w:bdo w:val="rtl">` + run("", s) + `</w:bdo>` }
	dir := func(s string) string { return `<w:dir w:val="rtl">` + run("", s) + `</w:dir>` }
	part := func(s string) string { return run("", "a ") + bdo(s) + run("", " z") }
	html := func(s string) string {
		return `{"op":"paragraph.replace","at":"0000000A","html":"` + s + `"}`
	}
	text := func(sel, with string) string {
		return `{"op":"text.replace","at":"0000000A","select":"` + sel + `","with":"` + with + `"}`
	}
	insert := func(position, sel, with string) string {
		if sel != "" {
			sel = `"select":"` + sel + `",`
		}
		return `{"op":"text.insert","at":"0000000A",` + sel + `"position":"` + position + `","with":"` + with + `"}`
	}
	linked := `<w:hyperlink w:anchor="x">` + bdo("one") + `</w:hyperlink>`
	hebrew := run(rtl, "שלום עולם")
	mixed := run("", "one ") + run(boldRTL, "שלום") + run("", " two")
	paragraph := func(content string) string { return `<w:p w14:paraId="0000000A">` + content + `</w:p>` }
	for _, c := range []struct{ name, content, op, want string }{
		{"rtl, new text", hebrew, html("חדש"), run(rtl, "חדש")},
		{"rtl, a word", hebrew, html("<p>שלום לך</p>"), run(rtl, "שלום לך")},
		{"rtl, text added", hebrew, html("שלום עולם more"), run(rtl, "שלום עולם more")},
		{"rtl off", run(off, "one two"), html("one three"), run(off, "one three")},
		{"rtl of text whose bold goes", mixed, html("pre one שלום two"), run("", "pre one ") + run(rtl, "שלום") + run("", " two")},
		{"rtl, text added before it", mixed, text("שלום", "XX שלום"), run("", "one ") + run(boldRTL, "XX שלום") + run("", " two")},
		{"bdo, new text", bdo("one two"), html("new"), bdo("new")},
		{"dir, a word", dir("one two"), html("one three"), dir("one three")},
		{"bdo, text added", bdo("one two"), html("one two three"), bdo("one two three")},
		{"bdo, a word in it", part("one two"), html("a one three z"), part("one three")},
		{"bdo, all its text", part("one two"), text("one two", "new"), part("new")},
		{"bdo, its text grown", part("one"), text("one", "one two"), part("one two")},
		{"inserted after bdo's text", part("one"), insert("after", "one", " two"), part("one two")},
		{"inserted before bdo's text", part("one"), insert("before", "one", "two "), part("two one")},
		{"inserted after the text before bdo", part("one"), insert("after", "a ", "b "), run("", "a b ") + bdo("one") + run("", " z")},
		{"inserted at the end, in dir", dir("one"), insert("after", "", " two"), dir("one two")},
		{"inserted at the start, in bdo", bdo("one"), insert("before", "", "two "), bdo("two one")},
		{"inserted beside bdo in a link", linked, insert("after", "one", " two"), linked + run("", " two")},
		{"bdo and text around it", part("one"), html("new"), ""},
		{"bdo and text before it", part("one"), text("a one", "new"), ""},
	} {
		src := writeDocx(t, paragraph(c.content))
		for _, mode := range []string{laws.Direct, laws.Track} {
			if c.want == "" {
				r, err := runText(src, opsText(t, src, mode, "["+c.op+"]"), Options{View: viewOpt})
				if err != nil || r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" {
					t.Errorf("%s %s: %+v, %v, want operation_failed", c.name, mode, r, err)
				}
				continue
			}
			out := filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(src, out, mode, "["+c.op+"]"); err != nil {
				t.Errorf("%s %s: %v", c.name, mode, err)
				continue
			}
			if mode == laws.Track {
				back := filepath.Join(t.TempDir(), "back.docx")
				if err := settleFile(out, back, false); err != nil {
					t.Fatal(err)
				}
				if got := joinedRuns(mainXML(t, back)); !strings.Contains(got, joinedRuns(paragraph(c.content))) {
					t.Errorf("%s rejected: %s", c.name, got)
				}
				out = settled(t, out)
			}
			if got := joinedRuns(mainXML(t, out)); !strings.Contains(got, joinedRuns(paragraph(c.want))) {
				t.Errorf("%s %s: %s", c.name, mode, got)
			}
		}
	}
}

// TestHeaderReportsLostDirection: header.set with another number of
// paragraphs than the header has writes it anew, and reports the text
// direction the new text lacks as a new hazard, in both modes; a header
// that pairs with the html keeps its direction, and one without any
// reports nothing.
func TestHeaderReportsLostDirection(t *testing.T) {
	const bidi = `<w:p><w:pPr><w:bidi/></w:pPr>`
	directed := bidi + directionRun("<w:rtl/>", "one") + `</w:p><w:p>` + directionRun("", "two") + `</w:p><w:p><w:bdo w:val="rtl">` + directionRun("", "three") + `</w:bdo></w:p>`
	for _, c := range []struct{ name, header, html, want string }{
		{"another number", directed, "<p>one</p><p>two</p>", "paragraph 1 (w:bidi, w:rtl), paragraph 3 (w:bdo)"},
		{"the same number", directed, "<p>one</p><p>two</p><p>new</p>", ""},
		{"no direction", `<w:p>` + directionRun("", "one") + `</w:p>`, "<p>one</p><p>two</p>", ""},
		{"deleted text", `<w:p>` + directionRun("", "one") + `<w:del w:id="9" w:author="Z" w:date="2020-01-01T00:00:00Z"><w:r><w:rPr><w:rtl/></w:rPr><w:delText>x</w:delText></w:r></w:del></w:p>`, "<p>one</p><p>two</p>", ""},
	} {
		src := headerDoc(t, "default", c.header, "")
		for _, mode := range []string{laws.Direct, laws.Track} {
			r, err := runText(src, opsText(t, src, mode, `[{"op":"header.set","at":"section:1","html":"`+c.html+`"}]`), Options{View: viewOpt})
			if err != nil || r.Outcome != Previewed {
				t.Errorf("%s %s: %+v, %v", c.name, mode, r, err)
				continue
			}
			var got []string
			for _, h := range r.Hazards {
				if h.Kind != "lost-direction" || !h.New || h.ID != "/word/header1.xml" {
					t.Errorf("%s %s: hazard %+v", c.name, mode, h)
				}
				got = append(got, h.Detail)
			}
			if c.want == "" && len(got) != 0 || c.want != "" && (len(got) != 1 || !strings.HasSuffix(got[0], ": "+c.want)) {
				t.Errorf("%s %s: hazards %q, want %q", c.name, mode, got, c.want)
			}
		}
	}
}
