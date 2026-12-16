package pptxcli

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestWriteErrorWording checks that apply -o into a folder that does not
// exist fails with io and a message that names only the path the caller
// gave and the reason: no package prefix ("plan: commit:") and no
// temporary file name (contract R6).
func TestWriteErrorWording(t *testing.T) {
	deck := testdeck.Diagram(t)
	planPath := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(planPath, []byte(`{"ops":[{"op":"object.delete","at":"slide1/s11"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	dst := filepath.Join(t.TempDir(), "missing", "out.pptx")
	code, errs := runErr(t, "apply", deck, planPath, "-o", dst)
	if want := "cannot write " + dst + ": no such file or directory"; code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeIO || errs[0].Message != want {
		t.Errorf("pptx apply: exit %d, errors %+v; want io %q", code, errs, want)
	}
}
