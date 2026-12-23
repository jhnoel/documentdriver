package html

import "testing"

// TestColorWithoutHash: six hex digits are the CSS colour with a #; words
// and other lengths are refused.
func TestColorWithoutHash(t *testing.T) {
	for _, css := range []string{"color:7F7F7f", "background-color:ffff00"} {
		got, err := ApplyInlineCSS(Fmt{}, css)
		if err != nil {
			t.Fatal(err)
		}
		if want, _ := ApplyInlineCSS(Fmt{}, "color:#7F7F7F"); css[0] == 'c' && got != want { //nolint:errcheck // a valid style
			t.Errorf("%s: %+v, want %+v", css, got, want)
		}
	}
	for _, css := range []string{"color:gray", "color:7F7", "color:+7F7F7", "background-color:ransparent", "background-color:f0"} {
		if _, err := ApplyInlineCSS(Fmt{}, css); err == nil {
			t.Errorf("%s: accepted", css)
		}
	}
}
