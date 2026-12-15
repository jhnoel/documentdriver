package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// shyBody is a paragraph with a soft (optional) hyphen and a
// non-breaking hyphen, each as Word stores it.
const shyBody = `<w:p w14:paraId="0000000A"><w:r><w:t>Hello wor</w:t><w:softHyphen/><w:t>ld, non</w:t><w:noBreakHyphen/>` +
	`<w:t>break.</w:t></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:t>plain</w:t></w:r></w:p>`

// TestSoftHyphen: read shows a w:softHyphen as U+00AD, the character
// find counts; read's paragraph sent back keeps it, and U+00AD in new
// html (&shy;) is written as w:softHyphen, never as text.
func TestSoftHyphen(t *testing.T) {
	checkSentBack(t, shyBody, "0000000A", "Hello wor\u00adld, non\u2011break.", "wor\u00adld", `<w:softHyphen/>`)
	in := writeDocx(t, shyBody)
	out := filepath.Join(t.TempDir(), "out.docx")
	op := `[{"op":"paragraph.insert","at":"0000000B","position":"after","html":"hy&shy;phen<b>at&shy;ed</b>"}]`
	if err := runPlan(in, out, laws.Direct, op); err != nil {
		t.Fatal(err)
	}
	got := mainXML(t, out)
	if strings.Count(got, `<w:softHyphen/>`) != 3 || strings.Contains(got, "\u00ad") {
		t.Errorf("&shy; not written as w:softHyphen:\n%s", got)
	}
	if !strings.Contains(got, `<w:t>hy</w:t><w:softHyphen/><w:t>phen</w:t></w:r>`) {
		t.Errorf("&shy; not in its run:\n%s", got)
	}
	// The plain text of the text ops, likewise.
	op = `[{"op":"text.replace","at":"0000000B","select":"plain","with":"pl\u00adain"}]`
	if err := runPlan(in, out, laws.Direct, op); err != nil {
		t.Fatal(err)
	}
	if got := mainXML(t, out); !strings.Contains(got, `<w:t>pl</w:t><w:softHyphen/><w:t>ain</w:t>`) || strings.Contains(got, "\u00ad") {
		t.Errorf("text.replace: U+00AD not written as w:softHyphen:\n%s", got)
	}
	if got := findText(t, out, "0000000B"); got != "pl\u00adain" {
		t.Errorf("text.replace: find %q", got)
	}
}
