package docxcli

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestWriteErrorWording checks that create and apply -o into a folder
// that does not exist fail with io and a message that names only the path
// the caller gave and the reason: no package prefix ("plan: commit:")
// and no temporary file name (contract R6).
func TestWriteErrorWording(t *testing.T) {
	doc, clockPlan := clockDoc(t)
	planPath := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(planPath, []byte(clockPlan), 0o644); err != nil {
		t.Fatal(err)
	}
	html := filepath.Join(t.TempDir(), "in.html")
	if err := os.WriteFile(html, []byte("<p>x</p>"), 0o644); err != nil {
		t.Fatal(err)
	}
	dst := filepath.Join(t.TempDir(), "missing", "out.docx")
	for _, args := range [][]string{
		{"create", html, "-o", dst},
		{"apply", doc, planPath, "-o", dst},
	} {
		code, _, errs := runCLI(t, args...)
		if want := "cannot write " + dst + ": no such file or directory"; code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeIO || errs[0].Message != want {
			t.Errorf("docx %s: exit %d, errors %+v; want io %q", args[0], code, errs, want)
		}
	}
}
