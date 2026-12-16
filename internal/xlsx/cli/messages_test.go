package xlsxcli

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestNoInternalPrefixes checks that a refusal the edit layer makes
// reaches the agent without the layer's own "edit:" prefix: a missing
// sheet or name in an address is not_found with a sentence naming what
// the workbook lacks, and an unreadable sheet's detail carries no
// prefix either.
func TestNoInternalPrefixes(t *testing.T) {
	dir := t.TempDir()
	in, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
		{Name: "Bad", Rows: `<row r="1"><c r="$A$1"><v>1</v></c></row>`},
	}}.Write(dir, "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct{ plan, code, msg string }{
		{`{"ops":[{"op":"cell.set","at":"Nope!A1","value":1}]}`, cli.CodeNotFound, "the workbook has no sheet Nope"},
		{`{"ops":[{"op":"range.format","at":"Nope!A1","bold":true}]}`, cli.CodeNotFound, "the workbook has no sheet Nope"},
		{`{"ops":[{"op":"name.delete","at":"name:Nope"}]}`, cli.CodeNotFound, "the workbook has no name Nope"},
		{`{"ops":[{"op":"cell.set","at":"Bad!A1","value":2}]}`, "", ""},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(tc.plan), 0o600); err != nil {
			t.Fatal(err)
		}
		var stdout, stderr bytes.Buffer
		code := run([]string{"apply", in, plan, "--dry-run"}, &stdout, &stderr)
		if code == 0 {
			if tc.code != "" {
				t.Errorf("%s: applied, want %s", tc.plan, tc.code)
			}
			continue
		}
		var v struct{ Errors []cli.Error }
		if err := json.Unmarshal(stderr.Bytes(), &v); err != nil || len(v.Errors) != 1 {
			t.Fatalf("%s: %v %s", tc.plan, err, stderr.String())
		}
		e := v.Errors[0]
		if strings.Contains(e.Message, "edit:") || strings.Contains(e.Detail, "edit:") {
			t.Errorf("%s: internal prefix reaches the agent: %+v", tc.plan, e)
		}
		if tc.code != "" && (e.Code != tc.code || e.Message != tc.msg || e.Path != "ops[0].at") {
			t.Errorf("%s: got %s %s %q, want %s ops[0].at %q", tc.plan, e.Code, e.Path, e.Message, tc.code, tc.msg)
		}
	}
}

// TestOpenRefusalNoInternalPrefix checks that a package with no
// workbook part is invalid_document without the edit layer's prefix.
func TestOpenRefusalNoInternalPrefix(t *testing.T) {
	dir := t.TempDir()
	b, err := opc.BuildZip(opc.ZipMember{Name: "[Content_Types].xml", Body: `<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`})
	if err != nil {
		t.Fatal(err)
	}
	in := filepath.Join(dir, "in.xlsx")
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(in, b, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"cell.set","at":"S!A1","value":1}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	var stdout, stderr bytes.Buffer
	if code := run([]string{"apply", in, plan, "--dry-run"}, &stdout, &stderr); code != cli.ExitFailed {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if !strings.Contains(stderr.String(), cli.CodeInvalidDocument) || strings.Contains(stderr.String(), "edit:") {
		t.Errorf("no workbook part: %s", stderr.String())
	}
}
