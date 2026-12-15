package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// roundTripBody holds one paragraph per corpus case whose identity
// paragraph.replace read differently: a run underlined and struck
// (fdo76098.docx, read <u><s>) (A).
const roundTripBody = `<w:p w14:paraId="0000003A"><w:r><w:rPr><w:strike/><w:u w:val="single"/></w:rPr><w:t>Both lines</w:t></w:r></w:p>`

// TestReplaceRoundTripLaws runs paragraph.replace's value laws (direct
// mode) on the round-trip fixture: read's markup of each paragraph sent
// back writes nothing, a changed letter reads back as sent, and the plan
// is atomic and sequences.
func TestReplaceRoundTripLaws(t *testing.T) {
	var rep laws.Report
	replaceValueSuite().Check(t, runPropsDocx(t, roundTripBody, runPropsStyles), 1, &rep)
	if rep.IdentityPlans != 1 || rep.InverseOK == 0 {
		t.Errorf("laws exercised too little: %s", rep)
	}
	t.Logf("paragraph.replace: %s", rep)
}

// TestReplaceRoundTrips: each fixture paragraph sent back as read shows
// it writes nothing, and with one letter changed reads back as sent.
func TestReplaceRoundTrips(t *testing.T) {
	path := runPropsDocx(t, roundTripBody, runPropsStyles)
	m, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	ids, els := paragraphElements(m)
	for _, id := range ids {
		c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}))
		if c.Outcome != Committed || len(c.Parts) != 0 {
			t.Errorf("%s identity: %s %v", id, c.Outcome, c.Parts)
		}
		edited := letter.ReplaceAllStringFunc(els[id], func(s string) string { return s[:len(s)-1] + "Q" })
		c = commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: edited}))
		if c.Outcome != Committed {
			t.Fatalf("%s: %s %+v", id, c.Outcome, c.Diagnostic)
		}
		after, err := markupOf(mustRead(t, path))
		if err != nil {
			t.Fatal(err)
		}
		if _, now := paragraphElements(after); now[id] != edited {
			t.Errorf("%s: read after write %s, want %s", id, now[id], edited)
		}
	}
}
