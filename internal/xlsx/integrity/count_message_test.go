package integrity

import (
	"strings"
	"testing"
)

// TestStylesCountMessage: the styles.count and styles.empty details
// state what is counted, the list's entries (an mc:AlternateContent is
// its Fallback's entries, sml.Entries), not its child elements
// (rulings C4). Rows: a cellXfs of three entries, one of them an
// AlternateContent (four child elements, counting its branches'
// members), with count 2; an empty fonts list.
func TestStylesCountMessage(t *testing.T) {
	const choice = `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>`
	detail := func(f *Findings, kind Kind) string {
		for _, in := range f.Instances() {
			if in.Kind == kind {
				return in.Detail
			}
		}
		return ""
	}
	f := Check(baseParts().set("xl/styles.xml", altXfs("2", choice)).zip(t))
	if got, want := detail(f, StylesCount), "cellXfs count 2, 3 entries"; got != want {
		t.Errorf("styles.count detail %q, want %q (%s)", got, want, f.dump())
	}
	empty := strings.Replace(altXfs("3", choice), `<fonts count="1"><font/></fonts>`, `<fonts count="0"></fonts>`, 1)
	f = Check(baseParts().set("xl/styles.xml", empty).zip(t))
	if got, want := detail(f, StylesEmpty), "fonts has no entries"; got != want {
		t.Errorf("styles.empty detail %q, want %q (%s)", got, want, f.dump())
	}
}
