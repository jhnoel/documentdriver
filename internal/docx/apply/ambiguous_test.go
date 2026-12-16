package apply

import (
	"testing"
)

// ambBody has a paragraph whose text holds "ab" three times, a second
// with it once, and the equation paragraphs of eqBody.
const ambBody = `<w:p w14:paraId="0000000C"><w:r><w:t>ab ab ab</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000D"><w:r><w:t>ab</w:t></w:r></w:p>` + eqBody

// TestAmbiguousMatches (contract section 2, the ambiguous row): every
// operation that refuses an ambiguous selection or address gives the
// number of matches in the diagnostic, at the field that is ambiguous,
// in both change modes.
func TestAmbiguousMatches(t *testing.T) {
	for _, mode := range []string{"track", "direct"} {
		for _, c := range []struct {
			ops, path string
			matches   int
		}{
			{`[{"op":"text.replace","at":"0000000C","select":"ab","with":"x"}]`, "ops[0].select", 3},
			{`[{"op":"text.format","at":"0000000C","select":"ab","bold":true}]`, "ops[0].select", 3},
			{`[{"op":"text.insert","at":"0000000C","select":"ab","with":"x","position":"after"}]`, "ops[0].select", 3},
			{`[{"op":"comment.add","at":"0000000C","select":"ab","text":"note"}]`, "ops[0].select", 3},
			{`[{"op":"text.revise","at":"0000000C","edits":[{"select":"ab","with":"x"}]}]`, "ops[0].edits[0].select", 3},
			{`[{"op":"text.revise","all":true,"within":"ab","edits":[{"select":"a","with":"x"}]}]`, "ops[0].within", 4},
			{`[{"op":"equation.delete","at":"0000000B"}]`, "ops[0].at", 2},
		} {
			path := writeDocx(t, ambBody)
			r, err := runText(path, opsText(t, path, mode, c.ops), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			d := r.Diagnostic
			if r.Outcome != Rejected || d == nil || d.Code != "ambiguous" || d.Path != c.path || d.Matches != c.matches {
				t.Errorf("%s %s: want ambiguous at %s with matches %d, got %s %+v", mode, c.ops, c.path, c.matches, r.Outcome, d)
			}
		}
	}
}
