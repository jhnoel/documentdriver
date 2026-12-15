package apply

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// insertBreakBody holds paragraphs whose text meets a break whose run
// formats otherwise: a break of its own size ending a paragraph, as
// FDO73546 paragraph 1A5A8C11 ends (A); a bold column break starting
// one, as FDO77715 paragraph 04B2301A starts (B); a bold break between
// plain and italic text (C); a paragraph of one bold break (D).
const insertBreakBody = `<w:p w14:paraId="0000008A"><w:r><w:rPr><w:i/><w:sz w:val="28"/></w:rPr><w:t>Library</w:t></w:r><w:r><w:rPr><w:sz w:val="30"/></w:rPr><w:br/></w:r></w:p>` +
	`<w:p w14:paraId="0000008B"><w:r><w:rPr><w:b/></w:rPr><w:br w:type="column"/></w:r><w:r><w:t>National</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000008C"><w:r><w:t>one</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:br/></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>two</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000008D"><w:r><w:rPr><w:b/></w:rPr><w:br/></w:r></w:p>`

// wordRun matches the run holding the inserted word, capturing its
// properties ("" for none).
var wordRun = regexp.MustCompile(`<w:r>(?:<w:rPr>((?:<w:[^>]*/>)*)</w:rPr>)?<w:t>Qzxv</w:t></w:r>`)

// TestInsertBesideBreak: text.insert takes the run properties of the
// text before the point, else after it, passing over breaks (whose
// run's properties read does not show beside text); only where the
// paragraph has no text does a break's run give them. Both modes; read
// shows the new word with the formatting of the text it took them from.
func TestInsertBesideBreak(t *testing.T) {
	src := runPropsDocx(t, insertBreakBody, runPropsStyles)
	for _, c := range []struct {
		name, at, where, rpr, shows string
	}{
		{"end after a break", "0000008A", `"position":"after"`, `<w:i/><w:sz w:val="28"/>`, `<i>Library<br>Qzxv</i>`},
		{"start before a break", "0000008B", `"position":"before"`, ``, `<p id="0000008B">Qzxv`},
		{"after a break between text", "0000008C", `"select":"two","position":"before"`, ``, `one<br>Qzxv<i>two`},
		{"a break alone", "0000008D", `"position":"after"`, `<w:b/>`, `<b>Qzxv</b>`},
	} {
		op := `[{"op":"text.insert","at":"` + c.at + `",` + c.where + `,"with":"Qzxv"}]`
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, mode, op))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			p := bodyParagraph(mainXML(t, path), c.at)
			m := wordRun.FindStringSubmatch(p)
			if m == nil {
				t.Errorf("%s %s: no run of the new word: %s", c.name, mode, p)
				continue
			}
			if m[1] != c.rpr {
				t.Errorf("%s %s: the new run's properties are %q, want %q: %s", c.name, mode, m[1], c.rpr, p)
			}
			if mode != laws.Direct {
				continue
			}
			if _, els := paragraphElements(readMarkup(t, path)); !strings.Contains(els[c.at], c.shows) {
				t.Errorf("%s: read shows %s, want %s in it", c.name, els[c.at], c.shows)
			}
		}
	}
}
