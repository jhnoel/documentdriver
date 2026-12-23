package pptxcli

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestPlace: a slide after the deck is short for --slide in read and
// render, and a mistake in it is reported at --slide.
func TestPlace(t *testing.T) {
	deck := testdeck.SlidesLayouts(t)
	if got, want := runOK(t, "read", deck, "slide1"), runOK(t, "read", deck, "--slide", "slide1"); got != want {
		t.Errorf("read slide1 = %s, want %s", got, want)
	}
	for _, tc := range []struct {
		args       []string
		code, path string
	}{
		{[]string{"read", deck, "slide9"}, cli.CodeNotFound, "--slide"},
		{[]string{"read", deck, "slide1", "--slide", "slide1"}, cli.CodeUsage, "--slide"},
		{[]string{"read", deck, "slide1", "slide2"}, cli.CodeUsage, ""},
		{[]string{"render", deck, "slide1"}, cli.CodeUsage, "--out"},
	} {
		if _, errs := runErr(t, tc.args...); len(errs) != 1 || errs[0].Code != tc.code || errs[0].Path != tc.path {
			t.Errorf("pptx %q: errors %+v, want %s at %q", tc.args, errs, tc.code, tc.path)
		}
	}
}
