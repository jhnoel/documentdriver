package html

import (
	"strings"
	"testing"
)

// TestLineHeightRange checks that line-height takes what read shows, a
// multiple of single spacing or a length in pt from 0 up (contract §7:
// "from 0 up to what a stored line height holds"), and that every value
// it refuses gets the same message, naming that range: a percentage is
// not refused as "not a positive number" while 0 is taken (hunt6 #7).
func TestLineHeightRange(t *testing.T) {
	for css, want := range map[string]string{
		"line-height:0":    `<w:spacing w:line="0"/>`,
		"line-height:0pt":  `<w:spacing w:line="0" w:lineRule="exact"/>`,
		"line-height:1.5":  `<w:spacing w:line="360"/>`,
		"line-height:12pt": `<w:spacing w:line="240" w:lineRule="exact"/>`,
	} {
		got, err := ParagraphProperties(css)
		if err != nil || got != want {
			t.Errorf("ParagraphProperties(%q) = %q, %v; want %q", css, got, err, want)
		}
	}
	const msg = "line-height must be a number of lines or a length in pt, 0 or more"
	for _, css := range []string{
		"line-height:200%", "line-height:-1", "line-height:-1pt", "line-height:pt",
		"line-height:abc", "line-height:1e300", "line-height:2em",
	} {
		_, err := ParagraphProperties(css)
		if err == nil || !strings.HasPrefix(err.Error(), msg) {
			t.Errorf("ParagraphProperties(%q) error = %v; want %q", css, err, msg)
		}
	}
}
