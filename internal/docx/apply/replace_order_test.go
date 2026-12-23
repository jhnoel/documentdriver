package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// symbolRun is a run holding one symbol, which read shows as a
// placeholder.
const symbolRun = `<w:r><w:sym w:font="Wingdings" w:char="F0E0"/></w:r>`

// keptRun returns a run of text s.
func keptRun(s string) string {
	return `<w:r><w:t xml:space="preserve">` + s + `</w:t></w:r>`
}

// symbolRef is read's markup of the n-th placeholder, a symbol, of
// paragraph 00000002.
func symbolRef(n string) string {
	return `<opaque data-ref="00000002/opaque:` + n + `" data-kind="symbol"></opaque>`
}

// readsAsSent replaces a paragraph of content by html, directly and as a
// tracked change that is then accepted, and checks that read shows the
// paragraph as html.
func readsAsSent(t *testing.T, name, content, html string) {
	t.Helper()
	src := writeDocx(t, `<w:p w14:paraId="00000001">`+keptRun("first")+`</w:p><w:p w14:paraId="00000002">`+content+`</w:p>`)
	want := `<p id="00000002">` + html + `</p>`
	for _, mode := range []string{laws.Direct, laws.Track} {
		out := laws.Private(t, src)
		r := commit(t, out, opsText(t, out, mode, replaceOp("00000002", html)))
		if r.Outcome != Committed {
			t.Errorf("%s %s: %s %+v", name, mode, r.Outcome, r.Diagnostic)
			continue
		}
		if mode == laws.Track {
			accepted := laws.Private(t, src)
			if err := settleFile(out, accepted, true); err != nil {
				t.Errorf("%s: accept: %v", name, err)
				continue
			}
			out = accepted
		}
		if _, els := paragraphElements(readMarkup(t, out)); els["00000002"] != want {
			t.Errorf("%s %s: reads\n%s\nwant\n%s\nxml %s", name, mode, els["00000002"], want, bodyParagraph(mainXML(t, out), "00000002"))
		}
	}
}

// TestReplaceOrderInWrapper: new text keeps its place in the html when
// the content before and after it stays inside one wrapper (a smart tag
// or a link): it goes between the two, not before or after the wrapper.
func TestReplaceOrderInWrapper(t *testing.T) {
	const tag, link, end = `<w:smartTag w:element="e">`, `<w:hyperlink w:anchor="B">`, `</w:hyperlink>`
	for _, c := range []struct{ name, content, html string }{
		{
			"between kept content and a placeholder",
			tag + keptRun("keep ") + symbolRun + keptRun("old ") + symbolRun + `</w:smartTag>`,
			`keep ` + symbolRef("1") + `new ` + symbolRef("2"),
		},
		{
			"after the last placeholder, before kept text",
			keptRun("aa") + tag + symbolRun + keptRun("be ") + `<w:r><w:rPr><w:b/></w:rPr><w:t>keep</w:t></w:r></w:smartTag>` + keptRun(" tail"),
			`N1` + symbolRef("1") + `N12 <b>keep</b> tail`,
		},
		{
			"before a placeholder, after kept text",
			tag + `<w:r><w:rPr><w:b/></w:rPr><w:t>keep</w:t></w:r>` + keptRun(" be ") + symbolRun + keptRun("aa") + `</w:smartTag>`,
			`<b>keep</b> N12 ` + symbolRef("1") + `N1`,
		},
		{
			"in a link in a wrapper",
			keptRun("aa") + tag + link + symbolRun + keptRun("be") + `<w:r><w:br/></w:r>` + end + `</w:smartTag>` + keptRun(" tail"),
			`N1<a href="#B">` + symbolRef("1") + `N12<br></a> tail`,
		},
	} {
		readsAsSent(t, c.name, c.content, c.html)
	}
}
