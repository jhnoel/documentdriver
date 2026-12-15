package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// hangingZeroBody is a paragraph with a direct hanging indent of zero
// (w:hanging="0"), as ooxmlexport/cell-btlr.docx paragraph 19F859F7
// holds it, and one with a direct first-line indent of zero.
const hangingZeroBody = `<w:p w14:paraId="0000006A"><w:pPr><w:ind w:left="0" w:right="0" w:hanging="0"/></w:pPr><w:r><w:t>rotated by 270 degrees</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000006B"><w:pPr><w:ind w:left="0" w:firstLine="0"/></w:pPr><w:r><w:t>first line</w:t></w:r></w:p>`

// TestReplaceHangingZero: read shows a zero hanging indent as
// text-indent:-0pt and a zero first-line indent as text-indent:0pt, and
// each paragraph's markup sent back writes nothing, in either mode
// (html.ParagraphProperties keeps the sign of -0 as w:hanging).
func TestReplaceHangingZero(t *testing.T) {
	src := runPropsDocx(t, hangingZeroBody, runPropsStyles)
	_, els := paragraphElements(readMarkup(t, src))
	for id, want := range map[string]string{"0000006A": "text-indent:-0pt", "0000006B": "text-indent:0pt"} {
		if !strings.Contains(els[id], want) {
			t.Errorf("%s: read shows %s, want %s in it", id, els[id], want)
		}
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, mode, replaceOp(id, els[id])))
			if r.Outcome != Committed || len(r.Parts) != 0 {
				t.Errorf("%s %s: read's markup sent back: %s %v %+v\n%s", id, mode, r.Outcome, r.Parts, r.Diagnostic, bodyParagraph(mainXML(t, path), id))
			}
		}
	}
}
