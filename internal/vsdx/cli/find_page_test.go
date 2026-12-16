package vsdxcli

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestFindPageUsage checks that find --page takes a page address as read
// does: a value that is not one (a bare number, a master, a shape) is
// usage at --page, exit 2, with read's message and hint and no package
// prefix, while a well-formed page the drawing lacks stays not_found.
func TestFindPageUsage(t *testing.T) {
	file := drawingFile(t)
	for _, value := range []string{"1", "master2", "page0/s1", "slide1", ""} {
		args := []string{"find", file, "Hello", "--page", value}
		code, _, errs := runCLI(t, args...)
		want := `vsdx find: "` + value + `" is not a page address`
		if code != cli.ExitUsage || len(errs) != 1 || errs[0].Code != cli.CodeUsage || errs[0].Path != "--page" ||
			errs[0].Message != want || errs[0].Hint != "want page<id>, as read lists them" {
			t.Errorf("vsdx %q: exit %d, errors %+v; want usage at --page %q", args, code, errs, want)
		}
		// read says the same, under its own name.
		_, _, readErrs := runCLI(t, "read", file, "--page", value)
		for i := range readErrs {
			readErrs[i].Message = strings.Replace(readErrs[i].Message, "vsdx read: ", "vsdx find: ", 1)
		}
		if len(readErrs) != 1 || len(errs) != 1 || readErrs[0] != errs[0] {
			t.Errorf("vsdx find/read --page %q disagree: find %+v, read %+v", value, errs, readErrs)
		}
	}
	code, _, errs := runCLI(t, "find", file, "Hello", "--page", "page7")
	if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeNotFound || strings.HasPrefix(errs[0].Message, "vsdx:") {
		t.Errorf("find --page page7: exit %d, errors %+v; want not_found without a prefix", code, errs)
	}
}
