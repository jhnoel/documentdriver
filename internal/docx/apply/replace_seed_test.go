package apply

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// seedBody is the seeding fixture: a run in the character style Link
// between plain runs (A), and a hidden run (w:vanish, which read shows
// as plain text) between plain runs (B).
const seedBody = `<w:p w14:paraId="0000004A"><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Link"/></w:rPr><w:t>bold</w:t></w:r><w:r><w:t xml:space="preserve"> world</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000004B"><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:rPr><w:vanish/></w:rPr><w:t>secret</w:t></w:r><w:r><w:t xml:space="preserve"> world</w:t></w:r></w:p>`

// seedStyles are runPropsStyles with a character style Link.
var seedStyles = strings.Replace(runPropsStyles, `</w:styles>`,
	`<w:style w:type="character" w:styleId="Link"><w:name w:val="Link"/><w:rPr><w:color w:val="0000FF"/><w:u w:val="single"/></w:rPr></w:style></w:styles>`, 1)

// TestReplaceSeedLaws runs paragraph.replace's value laws (direct mode)
// on the seeding fixture.
func TestReplaceSeedLaws(t *testing.T) {
	var rep laws.Report
	replaceValueSuite().Check(t, runPropsDocx(t, seedBody, seedStyles), 1, &rep)
	if rep.IdentityPlans != 1 || rep.InverseOK == 0 {
		t.Errorf("laws exercised too little: %s", rep)
	}
	t.Logf("paragraph.replace: %s", rep)
}

// TestReplaceSeeds: html that leaves a character style out removes it,
// and new text takes neither the character style nor a property read
// does not show (w:vanish) from the old run it lines up with; each edit
// reads back as sent (review batch 2, findings 1 and 2).
func TestReplaceSeeds(t *testing.T) {
	for _, c := range []struct{ at, html, want string }{
		{"0000004A", `<p id="0000004A">Hello bold world</p>`, `<p id="0000004A">Hello bold world</p>`},
		{"0000004A", `<p id="0000004A">Hello plain world</p>`, `<p id="0000004A">Hello plain world</p>`},
		{"0000004A", `<p id="0000004A">Hello <span data-style="Link">blue</span> world</p>`, `<p id="0000004A">Hello <span data-style="Link">blue</span> world</p>`},
		{"0000004B", `<p id="0000004B">Completely different words here</p>`, `<p id="0000004B">Completely different words here</p>`},
		{"0000004B", `<p id="0000004B">Hello public world</p>`, `<p id="0000004B">Hello public world</p>`},
	} {
		path := runPropsDocx(t, seedBody, seedStyles)
		r := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: ops.ParagraphAddress(c.at), HTML: c.html}))
		if r.Outcome != Committed || len(r.Parts) == 0 {
			t.Errorf("%s: %s %v %+v", c.html, r.Outcome, r.Parts, r.Diagnostic)
			continue
		}
		after, err := markupOf(mustRead(t, path))
		if err != nil {
			t.Fatal(err)
		}
		if _, now := paragraphElements(after); now[c.at] != c.want {
			t.Errorf("%s: read after write %s", c.html, now[c.at])
		}
		para := regexp.MustCompile(`<w:p w14:paraId="` + c.at + `".*?</w:p>`).FindString(mainXML(t, path))
		if c.at == "0000004B" && strings.HasPrefix(c.html, `<p id="0000004B">Completely`) && strings.Count(para, "<w:r>") != 1 {
			t.Errorf("%s: wholly new text in more than one run: %s", c.html, para)
		}
		if strings.Contains(para, "<w:vanish/>") || !strings.Contains(c.want, "data-style") && strings.Contains(para, "rStyle") {
			t.Errorf("%s: wrote %s", c.html, para)
		}
	}
}
