package vsdxcli

import (
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestWriteErrorWording checks that create -o and apply -o into a folder
// that does not exist fail with io and a message that names only the
// path the caller gave and the reason: no package prefix ("plan:
// commit:") and no temporary file name (contract R6).
func TestWriteErrorWording(t *testing.T) {
	file := drawingFile(t)
	planPath := planFile(t, `{"ops":[{"op":"text.set","at":"page0/s1","html":"Bye"}]}`)
	dst := filepath.Join(t.TempDir(), "missing", "out.vsdx")
	for _, args := range [][]string{
		{"create", "-o", dst},
		{"apply", file, planPath, "-o", dst},
	} {
		code, _, errs := runCLI(t, args...)
		if want := "cannot write " + dst + ": no such file or directory"; code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeIO || errs[0].Message != want {
			t.Errorf("vsdx %q: exit %d, errors %+v; want io %q", args, code, errs, want)
		}
	}
}
