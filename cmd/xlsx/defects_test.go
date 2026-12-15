package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// corpusFile returns the path of the corpus workbook rel (relative to
// the directory that holds repos/): XLSX_CORPUS, else the repository's
// corpus/xlsx. The test skips when neither is there; with a corpus, a
// missing file fails it.
func corpusFile(t *testing.T, rel string) string {
	t.Helper()
	dir := os.Getenv("XLSX_CORPUS")
	if dir == "" {
		root, err := repo.Corpus()
		if err != nil {
			t.Skip("no xlsx corpus (set XLSX_CORPUS)")
		}
		dir = filepath.Join(root, "xlsx")
		if _, err := os.Stat(dir); err != nil {
			t.Skip("no xlsx corpus (set XLSX_CORPUS)")
		}
	}
	p := filepath.Join(dir, filepath.FromSlash(rel))
	if _, err := os.Stat(p); err != nil {
		t.Fatalf("corpus file: %v", err)
	}
	return p
}

// applyPlan runs xlsx apply on in with the plan text, writing out (""
// for --dry-run), and returns the exit code, stdout and errors.
func applyPlan(t *testing.T, in, plan, out string) (int, string, []cli.Error) {
	t.Helper()
	pf := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(pf, []byte(plan), 0o600); err != nil {
		t.Fatal(err)
	}
	if out == "" {
		return runCLI(t, "apply", in, pf, "--dry-run")
	}
	return runCLI(t, "apply", in, pf, "-o", out)
}

// TestSheetAddRelNamespaceOnEntries: apache-poi workbooks whose root
// does not declare the relationships namespace (each <sheet> entry
// declares its own) take sheet.add through the command, and read shows
// the new sheet (contract section 10: the defect never blocks an edit).
func TestSheetAddRelNamespaceOnEntries(t *testing.T) {
	for _, rel := range []string{
		"repos/apache-poi/test-data/spreadsheet/59021.xlsx",
		"repos/apache-poi/test-data/spreadsheet/59746_NoRowNums.xlsx",
	} {
		t.Run(filepath.Base(rel), func(t *testing.T) {
			in := corpusFile(t, rel)
			out := filepath.Join(t.TempDir(), "out.xlsx")
			if code, _, errs := applyPlan(t, in, `{"ops":[{"op":"sheet.add","name":"DD added"},{"op":"cell.set","at":"'DD added'!A1","value":1}]}`, out); code != 0 {
				t.Fatalf("sheet.add: exit %d %+v", code, errs)
			}
			code, stdout, errs := runCLI(t, "read", out)
			if code != 0 || !strings.Contains(stdout, `"DD added"`) {
				t.Errorf("read back: exit %d %+v %s", code, errs, stdout)
			}
		})
	}
}
