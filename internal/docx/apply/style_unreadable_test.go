package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestStyleWithUnreadableStyles: an operation that names a paragraph
// style refuses unreadable_target, at the field that names the style,
// when the document's styles part cannot be read (rulings R6), not
// not_found as if the style were missing; the detail says what is wrong
// with the part, and the message is in plan terms. An operation that
// names no style and needs no style lookup is not blocked by the defect
// (contract section 10; bare paragraph.insert content after a paragraph
// needs the lookup and is refused, rulings B27).
func TestStyleWithUnreadableStyles(t *testing.T) {
	src := builtDoc(t, `<p>One</p>`)
	ids, _ := paragraphElements(readMarkup(t, src))
	id := ids[0]
	body := partOf(t, src, "word/styles.xml")
	for _, broken := range []struct{ name, body, detail string }{
		{"not well formed", body[:len(body)/2], "word/styles.xml"},
		{"another root", `<x/>`, "word/styles.xml has no w:styles root"},
	} {
		in := withPart(t, src, t.TempDir(), "word/styles.xml", broken.body)
		for _, c := range []struct {
			name string
			op   ops.Spec
			path string // "" when the plan applies
		}{
			{"paragraph.insert style", &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{"x"}}, Style: new("Heading1")}, "ops[0].style"},
			{"paragraph.insert <h1>", &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{"<h1>x</h1>"}}}, "ops[0].html"},
			{"paragraph.format style", &ops.FormatParagraph{At: ops.OneParagraph(ops.ParagraphAddress(id)), Style: new("Heading1")}, "ops[0].style"},
			{"paragraph.replace data-style", &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: `<p data-style="Heading1">One</p>`}, "ops[0].html"},
			{"paragraph.insert of a <p> without a style", &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{"<p>x</p>"}}}, ""},
			{"paragraph.format without a style", &ops.FormatParagraph{At: ops.OneParagraph(ops.ParagraphAddress(id)), Alignment: new("center")}, ""},
			{"paragraph.replace of the text", &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: `<p>Two</p>`}, ""},
		} {
			name := broken.name + ": " + c.name
			for _, mode := range []string{laws.Direct, laws.Track} {
				err := applySpecs(t, in, filepath.Join(t.TempDir(), "out.docx"), mode, c.op)
				if c.path == "" {
					if err != nil {
						t.Errorf("%s, %s: %v", name, mode, err)
					}
					continue
				}
				r, ok := err.(refusal)
				if !ok {
					t.Errorf("%s, %s: %v, want unreadable_target at %s", name, mode, err, c.path)
					continue
				}
				d := r.d
				if d.Code != "unreadable_target" || d.Path != c.path || !strings.Contains(d.Message, `style "Heading1"`) ||
					!strings.Contains(d.Detail, broken.detail) || engineForm(d.Message) != "" {
					t.Errorf("%s, %s: %s at %s: %q (%q)", name, mode, d.Code, d.Path, d.Message, d.Detail)
				}
			}
		}
	}
}
