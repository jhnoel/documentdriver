package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// sentBackIsNoOp sends the markup read shows of each of ids in the file
// at path back with paragraph.replace, in both modes, and fails unless
// each is accepted and writes nothing.
func sentBackIsNoOp(t *testing.T, path string, ids ...string) {
	t.Helper()
	markup := paragraphMarkup(t, path, ids)
	for _, id := range ids {
		m, ok := markup[id]
		if !ok {
			t.Fatalf("%s: read shows no markup", id)
		}
		for _, mode := range []string{laws.Direct, laws.Track} {
			p := laws.Private(t, path)
			r, err := runText(p, opsText(t, p, mode, replaceOp(id, m)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome == Rejected || len(r.Parts) != 0 || len(r.Changed) != 0 {
				t.Errorf("%s %s: read's markup sent back: %s %+v parts %v\n%s", id, mode, r.Outcome, r.Diagnostic, r.Parts, m)
			}
		}
	}
}

// TestReadLineHeightSentBack (hunt finding 9): every line height read
// can show is one paragraph.replace takes. A w:line of 1 under the auto
// rule reads as a multiple of 0.004166666666666667, one of 30000 as 125,
// and an exact one of 2400020 twips as 120001pt, all outside the range
// apply took before; sent back, each writes nothing, and the smallest
// written to another paragraph reads back as itself.
func TestReadLineHeightSentBack(t *testing.T) {
	path := writeDocx(t,
		`<w:p w14:paraId="0000000A"><w:pPr><w:spacing w:line="1" w:lineRule="auto"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>`+
			`<w:p w14:paraId="0000000B"><w:pPr><w:spacing w:line="30000" w:lineRule="auto"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>`+
			`<w:p w14:paraId="0000000C"><w:pPr><w:spacing w:line="2400020" w:lineRule="exact"/></w:pPr><w:r><w:t>c</w:t></w:r></w:p>`+
			`<w:p w14:paraId="0000000D"><w:pPr><w:spacing w:line="0"/></w:pPr><w:r><w:t>d</w:t></w:r></w:p>`+
			`<w:p w14:paraId="0000000E"><w:r><w:t>e</w:t></w:r></w:p>`)
	m := paragraphMarkup(t, path, []string{"0000000A", "0000000B", "0000000C", "0000000D"})
	for id, want := range map[string]string{"0000000A": "line-height:0.004166666666666667;", "0000000B": "line-height:125;", "0000000C": "line-height:120001pt;", "0000000D": "line-height:0;"} {
		if !strings.Contains(m[id], want) {
			t.Fatalf("%s: read shows %s, want %s", id, m[id], want)
		}
	}
	sentBackIsNoOp(t, path, "0000000A", "0000000B", "0000000C", "0000000D")
	c := commit(t, path, opsText(t, path, laws.Direct, replaceOp("0000000E", `<p style="line-height:0.004166666666666667;">e</p>`)))
	if c.Outcome != Committed {
		t.Fatalf("%s %+v", c.Outcome, c.Diagnostic)
	}
	if got := paragraphMarkup(t, path, []string{"0000000E"})["0000000E"]; !strings.Contains(got, "line-height:0.004166666666666667;") {
		t.Errorf("read after write: %s", got)
	}
	if !strings.Contains(documentXML(t, path), `<w:spacing w:line="1"/>`) {
		t.Errorf("the line height is not a 240th of a line under the auto rule: %s", documentXML(t, path))
	}
	// Past what a stored line can hold, and below zero, stays refused.
	for _, css := range []string{"line-height:-1;", "line-height:17895698;", "line-height:-1pt;", "line-height:214748365pt;", "line-height:nan;"} {
		p := laws.Private(t, path)
		r, err := runText(p, opsText(t, p, laws.Direct, replaceOp("0000000E", `<p style="`+css+`">e</p>`)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != "ops[0].html" {
			t.Errorf("%s: %s %+v, want invalid_operation at ops[0].html", css, r.Outcome, r.Diagnostic)
		}
	}
}

// TestReadMissingStyleSentBack (hunt finding 9): a paragraph whose
// w:pStyle names a style styles.xml lacks reads with that data-style;
// sent back, it writes nothing, and other properties change with the
// reference kept. Naming the missing style for a paragraph that does
// not hold it is still refused, as is removing a held one for another
// missing one.
func TestReadMissingStyleSentBack(t *testing.T) {
	path := writeDocx(t,
		`<w:p w14:paraId="0000000A"><w:pPr><w:pStyle w:val="TOCHeading"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>`+
			`<w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>`)
	if m := paragraphMarkup(t, path, []string{"0000000A"})["0000000A"]; !strings.Contains(m, `data-style="TOCHeading"`) {
		t.Fatalf("read shows %s", m)
	}
	sentBackIsNoOp(t, path, "0000000A")
	p := laws.Private(t, path)
	c := commit(t, p, opsText(t, p, laws.Track, replaceOp("0000000A", `<p data-style="TOCHeading" style="text-align:center;">a</p>`)))
	if c.Outcome != Committed {
		t.Fatalf("%s %+v", c.Outcome, c.Diagnostic)
	}
	if doc := documentXML(t, p); !strings.Contains(doc, `<w:pStyle w:val="TOCHeading"/>`) || !strings.Contains(doc, `<w:jc w:val="center"/>`) {
		t.Errorf("the style reference was not kept beside the change: %s", doc)
	}
	for _, c := range []struct{ at, html string }{
		{"0000000B", `<p data-style="TOCHeading">b</p>`},
		{"0000000A", `<p data-style="Other">a</p>`},
	} {
		p := laws.Private(t, path)
		r, err := runText(p, opsText(t, p, laws.Direct, replaceOp(c.at, c.html)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "not_found" || r.Diagnostic.Path != "ops[0].html" {
			t.Errorf("%s %s: %s %+v, want not_found at ops[0].html", c.at, c.html, r.Outcome, r.Diagnostic)
		}
	}
}
