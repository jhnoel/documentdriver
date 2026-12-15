package create

import (
	"errors"
	"strings"
	"testing"
)

// TestCreateStyleRefusalNamesAttribute: a paragraph style a new document
// lacks is refused at the attribute the input used and named by it
// (hunt6 #10): data-style, as read writes it, or class. Body paragraphs,
// table cells and note paragraphs alike.
func TestCreateStyleRefusalNamesAttribute(t *testing.T) {
	mark := `<opaque data-ref="opaque:1" data-kind="note-mark"></opaque>`
	note := func(p string) string {
		return `<p>a<sup data-note="footnote" data-note-id="1"><a>1</a></sup></p><aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1">` + p + `</div></aside>`
	}
	for _, c := range []struct{ in, path, msg string }{
		{`<p data-style="NoSuchStyle">x</p>`, "html@data-style", `data-style "NoSuchStyle" names no paragraph style`},
		{`<p class="NoSuchStyle">x</p>`, "html@class", `class "NoSuchStyle" names no paragraph style`},
		{`<h2 data-style="NoSuchStyle">x</h2>`, "html@data-style", `<h2> takes its style from the tag; data-style is only for <p>`},
		{`<h2 class="NoSuchStyle">x</h2>`, "html@class", `<h2> takes its style from the tag; class is only for <p>`},
		{`<table><tr><td><p data-style="NoSuchStyle">x</p></td></tr></table>`, "html@data-style", `data-style "NoSuchStyle"`},
		{note(`<p data-style="Funotentext">` + mark + ` x</p>`), "html@data-style", `footnote 1 in <aside data-notes>: data-style "Funotentext" names no paragraph style`},
		{note(`<p class="Funotentext">` + mark + ` x</p>`), "html@class", `footnote 1 in <aside data-notes>: class "Funotentext" names no paragraph style`},
	} {
		_, err := Build(c.in)
		var e *Error
		if !errors.As(err, &e) || e.Code != "invalid_operation" || e.Path != c.path || !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%s: %v (%+v), want invalid_operation at %s (%s)", c.in, err, e, c.path, c.msg)
		}
	}
}
