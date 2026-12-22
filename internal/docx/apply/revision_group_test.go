package apply

import (
	"strings"
	"testing"
)

// TestRevisionGroupAlias: a revision operation's paragraph list takes the
// group alias of a list paragraph.insert, as paragraph.delete's does.
func TestRevisionGroupAlias(t *testing.T) {
	for op, want := range map[string]bool{"accept": true, "reject": false} {
		path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r></w:p>`)
		r := commit(t, path, opsText(t, path, "track", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":["new1","new2"],"as":"g"},{"op":"revision.`+op+`","at":["$g"]}]`))
		if r.Outcome != Committed {
			t.Errorf("%s: %s %+v", op, r.Outcome, r.Diagnostic)
			continue
		}
		x := mainXML(t, path)
		if strings.Contains(x, "new1") != want || strings.Contains(x, "new2") != want || strings.Contains(x, "<w:ins ") {
			t.Errorf("%s: %s", op, x)
		}
	}
}
