package create

import (
	"regexp"
	"testing"
)

// unsetProps are the CSS properties read can show as unset on a
// paragraph or a span: the run declarations a style's catalog entry
// gives (view's cssDelta and declDelta) and the paragraph ones.
var unsetProps = []string{
	"font-family", "font-size", "font-weight", "font-style", "text-decoration",
	"color", "background-color", "vertical-align",
	"text-align", "margin-left", "margin-right", "margin-top", "margin-bottom",
	"text-indent", "line-height",
}

// w14IDs are the paragraph and text ids create writes, which depend on
// the input text.
var w14IDs = regexp.MustCompile(` w14:(?:paraId|textId)="[0-9A-F]{8}"`)

// firstBlock is the line of read's markup with its first paragraph.
var firstBlock = regexp.MustCompile(`(?m)^<(?:p|h1) .*$`)

// TestCreateUnsetWritesNothing: unset in read's CSS says only that a
// value the style gives is not the paragraph's or the span's own, so
// create writes nothing for it: a paragraph or span with P:unset is the
// same document as one without it, ids aside, for every property read
// can show unset, on an empty paragraph, a paragraph with text and a
// span.
func TestCreateUnsetWritesNothing(t *testing.T) {
	for _, p := range unsetProps {
		for _, c := range []struct{ with, without string }{
			{`<p style="` + p + `:unset"></p>`, `<p></p>`},
			{`<p style="` + p + `:unset;">x</p>`, `<p>x</p>`},
			{`<h1 style="` + p + `:unset"></h1>`, `<h1></h1>`},
			{`<p><span style="` + p + `:unset">x</span></p>`, `<p>x</p>`},
		} {
			a := w14IDs.ReplaceAllString(createdPart(t, created(t, c.with), "/word/document.xml"), "")
			b := w14IDs.ReplaceAllString(createdPart(t, created(t, c.without), "/word/document.xml"), "")
			if a != b {
				t.Errorf("%s writes more than %s:\n%s\n%s", c.with, c.without, a, b)
			}
		}
	}
}

// TestCreateReadUnset: read shows only formatting a paragraph or span
// sets itself, so what create wrote reads back with nothing its style
// gives: an empty paragraph, a heading or a styled paragraph read bare
// (with its data-style), and a run that inherits Normal's size shows no
// size of its own. A span's own value still shows. Before projection
// version 5 read showed every inherited run declaration as unset on an
// empty paragraph (the corpus difference of tdf169986_bottomSpacing.docx);
// that copy of the style was what turned inherited formatting into direct
// formatting on a round trip. Read's markup of the created document,
// created again, reads the same.
func TestCreateReadUnset(t *testing.T) {
	for _, c := range []struct{ in, want string }{
		{`<p style="font-size:unset"></p>`, `<p id="X"></p>`},
		{`<p></p>`, `<p id="X"></p>`},
		{`<h1></h1>`, `<h1 id="X" data-style="Heading1"></h1>`},
		{`<p class="Quote"></p>`, `<p id="X" data-style="Quote"></p>`},
		{`<p><span style="font-size:14pt">a</span>b</p>`, `<p id="X"><span style="font-size:14pt;">a</span>b</p>`},
		{`<p style="color:unset"><span style="color:#FF0000">a</span><span style="color:#00FF00">b</span></p>`, `<p id="X"><span style="color:#FF0000;">a</span><span style="color:#00FF00;">b</span></p>`},
	} {
		m := paraIDs.ReplaceAllString(roundTrip(t, c.in), ` id="X"`)
		if got := firstBlock.FindString(m); got != c.want {
			t.Errorf("read(create(%s)):\n got %s\nwant %s", c.in, got, c.want)
		}
	}
}
