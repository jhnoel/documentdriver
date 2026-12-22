package apply

import (
	"strings"
	"testing"
)

// TestCommentDeleteKeepsRunContent: comment.delete takes only the comment's
// reference out of a run that holds other content: text, or the
// reference of another comment.
func TestCommentDeleteKeepsRunContent(t *testing.T) {
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>one</w:t></w:r></w:p>`)
	add := `{"op":"comment.add","at":"0000000A","text":"c"}`
	if r := commit(t, path, opsText(t, path, "direct", `[`+add+`,`+add+`]`)); r.Outcome != Committed {
		t.Fatalf("seed: %s %+v", r.Outcome, r.Diagnostic)
	}
	run := func(id string) string {
		return `<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference w:id="` + id + `"/></w:r>`
	}
	for _, c := range []struct{ name, run, want string }{
		{"text", `<w:r><w:t>kept</w:t><w:commentReference w:id="0"/><w:t>too</w:t></w:r>` + run("1"), `<w:t>kept</w:t><w:t>too</w:t>`},
		{"another reference", `<w:r><w:commentReference w:id="0"/><w:commentReference w:id="1"/></w:r>`, `<w:r><w:commentReference w:id="1"/></w:r>`},
	} {
		x := strings.Replace(strings.Replace(mainXML(t, path), run("0"), "", 1), run("1"), c.run, 1)
		at := withPart(t, path, t.TempDir(), "word/document.xml", x)
		r := commit(t, at, opsText(t, at, "direct", `[{"op":"comment.delete","at":"comment:0"}]`))
		if r.Outcome != Committed {
			t.Errorf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
			continue
		}
		x = mainXML(t, at)
		if !strings.Contains(x, c.want) || strings.Contains(x, `<w:commentReference w:id="0"/>`) {
			t.Errorf("%s: %s", c.name, x)
		}
	}
}
