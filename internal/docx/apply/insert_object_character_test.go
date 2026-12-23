package apply

import "testing"

// TestInsertHTMLObjectCharacter: text.insert refuses html whose text holds
// U+FFFC, the character of an equation or other object.
func TestInsertHTMLObjectCharacter(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>`)
	r, err := runText(path, opsText(t, path, "direct", `[{"op":"text.insert","at":"0000000A","position":"after","html":"a\ufffcb"}]`), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if d := r.Diagnostic; d == nil || d.Code != "operation_failed" || d.Path != "ops[0].html" {
		t.Errorf("%s %+v, want operation_failed at ops[0].html", r.Outcome, d)
	}
}
