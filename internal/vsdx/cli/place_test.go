package vsdxcli

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestPlace: a page or master after the drawing is short for --page or
// --master in read, a page for --page in render, and a mistake in it is
// reported at the flag.
func TestPlace(t *testing.T) {
	file := drawingFile(t)
	_, want, _ := runCLI(t, "read", file, "--page", "page0")
	if code, got, errs := runCLI(t, "read", file, "page0"); code != cli.ExitOK || got != want {
		t.Errorf("read page0: exit %d, %+v, output %s, want %s", code, errs, got, want)
	}
	for _, tc := range []struct {
		args       []string
		code, path string
	}{
		{[]string{"read", file, "page9"}, cli.CodeNotFound, "--page"},
		{[]string{"read", file, "Page-1"}, cli.CodeUsage, "--page"},
		{[]string{"read", file, "master9"}, cli.CodeNotFound, "--master"},
		{[]string{"read", file, "page0", "--page", "page0"}, cli.CodeUsage, "--page"},
		{[]string{"read", file, "page0", "--master", "master1"}, cli.CodeUsage, "--master"},
		{[]string{"render", file, "master1", "-o", "x.png"}, cli.CodeUsage, "--page"},
		{[]string{"render", file, "page0"}, cli.CodeUsage, "--out"},
	} {
		if _, _, errs := runCLI(t, tc.args...); len(errs) != 1 || errs[0].Code != tc.code || errs[0].Path != tc.path {
			t.Errorf("vsdx %q: errors %+v, want %s at %q", tc.args, errs, tc.code, tc.path)
		}
	}
}
