package html

import (
	"errors"
	"strings"
	"testing"
)

// TestEmptyParagraphRunCSS (ruling B12): a fragment's paragraph (as
// paragraph.insert's html gives it) with run CSS and no content is
// refused as an AttrError on style naming the property; unset, paragraph
// CSS, and run CSS on a paragraph with a break, a space or an equation
// are accepted.
func TestEmptyParagraphRunCSS(t *testing.T) {
	for in, prop := range map[string]string{
		`<p style="font-size:14pt"></p>`:                                           "font-size",
		`<h1 style="text-decoration:underline"></h1>`:                              "text-decoration",
		`<p style="vertical-align:super"><b><a href="https://e.com/"></a></b></p>`: "vertical-align",
	} {
		_, err := ParseFragment(in, nil)
		var at *AttrError
		if !errors.As(err, &at) || at.Attr != "style" || !strings.Contains(at.Msg, prop) || !strings.Contains(at.Msg, "empty paragraph") {
			t.Errorf("%s: %v, want an AttrError on style naming %s", in, err, prop)
		}
	}
	for _, in := range []string{
		`<p style="font-size:unset"></p>`,
		`<p style="text-align:center;margin-left:12pt"></p>`,
		`<p style="font-weight:bold"><br></p>`,
		`<p style="font-weight:bold"> </p>`,
		`<p style="font-weight:bold"><page-number></page-number></p>`,
	} {
		if _, err := ParseFragment(in, nil); err != nil {
			t.Errorf("%s: %v", in, err)
		}
	}
}
