package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// linkedEquation is a link to B holding "one ", an equation x and a bold
// " z".
const linkedEquation = `<w:hyperlink w:anchor="B">` +
	`<w:r><w:t xml:space="preserve">one </w:t></w:r>` +
	`<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>` +
	`<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve"> z</w:t></w:r></w:hyperlink>`

// equationRef is read's markup of that equation.
const equationRef = `<equation display="inline" data-ref="00000002/equation:1">x</equation>`

// TestReplaceEquationInLink: an equation sent back in the link read shows
// it in stays in it, with the content beside it. An html that takes it
// out of the link does so directly; as a tracked change that is refused,
// as for a placeholder.
func TestReplaceEquationInLink(t *testing.T) {
	readsAsSent(t, "text before changed", keptRun("aa ")+linkedEquation,
		`aa <a href="#B">two `+equationRef+`<b> z</b></a>`)
	readsAsSent(t, "text on both sides changed", keptRun("aa ")+linkedEquation+keptRun(" tail"),
		`aa <a href="#B">two `+equationRef+`<b> y</b></a> tail`)

	src := writeDocx(t, `<w:p w14:paraId="00000002">`+keptRun("aa ")+linkedEquation+`</w:p>`)
	html := `aa <a href="#B">one </a>` + equationRef + `<b> z</b>`
	direct := laws.Private(t, src)
	if r := commit(t, direct, opsText(t, direct, laws.Direct, replaceOp("00000002", html))); r.Outcome != Committed {
		t.Fatalf("out of the link: %s %+v", r.Outcome, r.Diagnostic)
	}
	if _, els := paragraphElements(readMarkup(t, direct)); !strings.Contains(els["00000002"], html) {
		t.Errorf("out of the link: reads %s, want %s", els["00000002"], html)
	}
	track := laws.Private(t, src)
	r, err := runText(track, opsText(t, track, laws.Track, replaceOp("00000002", html)), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome != Rejected || r.Diagnostic.Code != "refused_in_mode" {
		t.Errorf("out of the link, tracked: %s %+v, want refused_in_mode", r.Outcome, r.Diagnostic)
	}
}
