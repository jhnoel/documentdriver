package apply

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// rubyFirstBody is a paragraph that starts with a ruby whose annotation
// run is 5pt (w:sz 10) and whose base text and the text after it are
// 24pt (w:sz 48), as tdf49073.docx holds it.
const rubyFirstBody = `<w:p w14:paraId="0000000C"><w:r><w:rPr><w:sz w:val="48"/></w:rPr><w:ruby><w:rubyPr><w:hps w:val="10"/><w:hpsRaise w:val="46"/>` +
	`<w:hpsBaseText w:val="48"/><w:lid w:val="ja-JP"/></w:rubyPr><w:rt><w:r><w:rPr><w:sz w:val="10"/></w:rPr><w:t>きもん</w:t></w:r></w:rt>` +
	`<w:rubyBase><w:r><w:rPr><w:sz w:val="48"/></w:rPr><w:t>鬼門</w:t></w:r></w:rubyBase></w:ruby></w:r>` +
	`<w:r><w:rPr><w:sz w:val="48"/></w:rPr><w:t>の</w:t></w:r></w:p>`

// insertedRun matches a run of new text X in document XML.
var insertedRun = regexp.MustCompile(`<w:r>(?:<w:rPr>.*?</w:rPr>)?<w:t>X</w:t></w:r>`)

// TestInsertBeforeRuby: text inserted just before a ruby at the start of
// a paragraph takes the formatting of the ruby's base text (24pt), never
// the annotation's (5pt), in both modes, and reads so.
func TestInsertBeforeRuby(t *testing.T) {
	src := writeDocx(t, rubyFirstBody)
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, mode, `[{"op":"text.insert","at":"0000000C","position":"before","with":"X"}]`))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		run := insertedRun.FindString(mainXML(t, path))
		if !strings.Contains(run, `<w:sz w:val="48"/>`) || strings.Contains(run, `<w:sz w:val="10"/>`) {
			t.Errorf("%s: the inserted run is %q, want the base text's size (w:sz 48)", mode, run)
		}
		if m := paragraphMarkup(t, path, []string{"0000000C"})["0000000C"]; !strings.Contains(m, `<span style="font-size:24pt;">X</span>`) {
			t.Errorf("%s: reads %s", mode, m)
		}
	}
}
