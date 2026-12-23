package apply

import (
	"regexp"
	"testing"
)

// TestCommentInFormatChange: comment.add on a part of a run with a tracked
// format change splits the run, and each part's record has its own id.
func TestCommentInFormatChange(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:rPr><w:b/><w:rPrChange w:id="7" w:author="Bob" w:date="2024-01-01T00:00:00Z"><w:rPr/></w:rPrChange></w:rPr><w:t>one two three</w:t></w:r></w:p>`)
	r := commit(t, path, opsText(t, path, "direct", `[{"op":"comment.add","at":"0000000A","select":"two","text":"c"}]`))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	ids := map[string]bool{}
	marks := regexp.MustCompile(`<w:rPrChange w:id="(\d+)"`).FindAllStringSubmatch(mainXML(t, path), -1)
	for _, m := range marks {
		ids[m[1]] = true
	}
	if len(marks) != 3 || len(ids) != 3 || !ids["7"] {
		t.Errorf("format records %v, want 3 with distinct ids, 7 among them", marks)
	}
}
