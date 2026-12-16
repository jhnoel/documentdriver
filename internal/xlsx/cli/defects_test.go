package xlsxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// corpusFile returns the path of the corpus workbook rel (relative to
// XLSX_CORPUS, the directory that holds repos/). The test skips when
// XLSX_CORPUS is unset; with it set, a missing file fails it.
func corpusFile(t *testing.T, rel string) string {
	t.Helper()
	dir := os.Getenv("XLSX_CORPUS")
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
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

// TestContentTypesDefectCorpus: apache-poi 54764-2.xlsx's content types
// stream does not parse (an entity the tool never expands): ops that
// would register a part are unreadable_target at the op, with what is
// wrong in detail; an edit that registers none still applies.
func TestContentTypesDefectCorpus(t *testing.T) {
	in := corpusFile(t, "repos/apache-poi/test-data/spreadsheet/54764-2.xlsx")
	for _, op := range []string{
		`{"op":"sheet.add","name":"N"}`,
		`{"op":"comment.add","at":"Sheet1!A1","text":"t","author":"a"}`,
		`{"op":"range.set_hyperlink","at":"Sheet1!A1","url":"https://example.com/"}`,
		`{"op":"sheet.delete","at":"sheet:Sheet3"}`,
	} {
		code, _, errs := applyPlan(t, in, `{"ops":[`+op+`]}`, "")
		if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeUnreadableTarget || !strings.HasPrefix(errs[0].Path, "ops[0]") ||
			!strings.Contains(errs[0].Detail, "[Content_Types].xml") || strings.Contains(errs[0].Message+errs[0].Detail, "opc:") {
			t.Errorf("%s: exit %d %+v", op, code, errs)
		}
	}
	if code, _, errs := applyPlan(t, in, `{"ops":[{"op":"cell.set","at":"Sheet1!B1","value":2}]}`, filepath.Join(t.TempDir(), "out.xlsx")); code != 0 {
		t.Errorf("cell.set: exit %d %+v", code, errs)
	}
}

// TestContentTypesDefectReadAndApplyAgree (contract section 10): with
// [Content_Types].xml missing, not well formed or under another root,
// read shows the workbook with a note saying what is wrong, cell.set
// applies and reports the changed cell, and an op that must register a
// part (comment.add) is unreadable_target at the op, all without an
// internal error chain.
func TestContentTypesDefectReadAndApplyAgree(t *testing.T) {
	base := filepath.Join(t.TempDir(), "base.xlsx")
	if code, _, errs := runCLI(t, "create", "-o", base); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	for name, in := range map[string]string{
		"missing":         laws.WithoutParts(t, base, "[Content_Types].xml"),
		"not well formed": laws.WithParts(t, base, map[string]string{"[Content_Types].xml": "<Types>&bad;</Types>"}),
		"another root":    laws.WithParts(t, base, map[string]string{"[Content_Types].xml": `<x xmlns="y"/>`}),
	} {
		code, stdout, errs := runCLI(t, "read", in)
		if code != 0 || !strings.Contains(stdout, `"Sheet1"`) || !strings.Contains(stdout, "[Content_Types].xml") || laws.Unexplained(stdout) != "" {
			t.Errorf("%s: read: exit %d %+v %s", name, code, errs, stdout)
		}
		code, stdout, errs = applyPlan(t, in, `{"ops":[{"op":"cell.set","at":"Sheet1!B1","value":5}]}`, "")
		if code != 0 || !strings.Contains(stdout, `"Sheet1!B1"`) {
			t.Errorf("%s: cell.set: exit %d %+v %s", name, code, errs, stdout)
		}
		code, _, errs = applyPlan(t, in, `{"ops":[{"op":"comment.add","at":"Sheet1!A2","text":"x","author":"a"}]}`, "")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeUnreadableTarget || laws.Unexplained(errs[0].Message+" "+errs[0].Detail) != "" {
			t.Errorf("%s: comment.add: exit %d %+v", name, code, errs)
		}
	}
}
