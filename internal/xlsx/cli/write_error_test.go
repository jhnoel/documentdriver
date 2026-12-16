package xlsxcli

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestWriteErrorWording checks that create -o and apply -o into a folder
// that does not exist fail with io and a message that names only the
// path the caller gave and the reason: no package prefix ("plan:
// commit:") and no temporary file name (contract R6).
func TestWriteErrorWording(t *testing.T) {
	book := bookFile(t)
	dir := t.TempDir()
	planPath, createPlan := filepath.Join(dir, "plan.json"), filepath.Join(dir, "create.json")
	for path, sheet := range map[string]string{planPath: "Budget", createPlan: "Sheet1"} {
		if err := os.WriteFile(path, []byte(`{"ops":[{"op":"range.set","at":"`+sheet+`!A1","values":[["x"]]}]}`), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	dst := filepath.Join(t.TempDir(), "missing", "out.xlsx")
	for _, args := range [][]string{
		{"create", "-o", dst},
		{"create", createPlan, "-o", dst},
		{"apply", book, planPath, "-o", dst},
	} {
		code, _, errs := runCLI(t, args...)
		if want := "cannot write " + dst + ": no such file or directory"; code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeIO || errs[0].Message != want {
			t.Errorf("xlsx %q: exit %d, errors %+v; want io %q", args, code, errs, want)
		}
	}
}
