package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestReplaceKeepsNestedMarkers: directly replacing a paragraph keeps the
// bookmark in a wrapper inside a link that goes, start and end in order,
// also when it ends outside the link.
func TestReplaceKeepsNestedMarkers(t *testing.T) {
	const (
		open  = `<w:hyperlink w:anchor="B"><w:smartTag w:element="e">`
		end   = `</w:smartTag></w:hyperlink>`
		start = `<w:bookmarkStart w:id="5" w:name="B"/>`
		stop  = `<w:bookmarkEnd w:id="5"/>`
	)
	for _, c := range []struct{ name, content string }{
		{"in the wrapper", keptRun("aa ") + open + start + keptRun("link") + stop + end + keptRun(" zz")},
		{"ending outside the link", keptRun("aa ") + open + start + keptRun("link") + end + keptRun(" zz") + stop},
		{"starting outside the link", start + keptRun("aa ") + open + keptRun("link") + stop + end + keptRun(" zz")},
	} {
		src := writeDocx(t, `<w:p w14:paraId="00000002">`+c.content+`</w:p>`)
		out := laws.Private(t, src)
		if r := commit(t, out, opsText(t, out, laws.Direct, replaceOp("00000002", "new text"))); r.Outcome != Committed {
			t.Errorf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
			continue
		}
		got := bodyParagraph(mainXML(t, out), "00000002")
		i, j := strings.Index(got, start), strings.Index(got, stop)
		if i < 0 || j < i || strings.Contains(got, "link") {
			t.Errorf("%s: the bookmark is not kept: %s", c.name, got)
		}
	}
}
