package xlsxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestReadSheetShowsAllLinksAndHidden checks that read --sheet lists every
// hyperlink and every hidden row and column run the sheet holds, also
// those outside the cell-used range (R3: read shows what the sheet
// holds), with no value at all and with a value in A1; --range still
// lists only what meets the range, hidden runs clipped to it.
func TestReadSheetShowsAllLinksAndHidden(t *testing.T) {
	dir := t.TempDir()
	const units = `{"op":"range.set_hyperlink","at":"Sheet1!C3","url":"https://example.com/"},` +
		`{"op":"row.format","at":"Sheet1!5:6","hidden":true},` +
		`{"op":"column.format","at":"Sheet1!D:E","hidden":true}`
	const want = `"hyperlinks":[{"at":"Sheet1!C3","url":"https://example.com/"}],` +
		`"validations":[],"conditional_formats":[],"hidden":["Sheet1!5:6","Sheet1!D:E"]`
	book := filepath.Join(dir, "h.xlsx")
	for _, plan := range []string{
		`{"ops":[` + units + `]}`,
		`{"ops":[{"op":"range.set","at":"Sheet1!A1","values":[["x"]]},` + units + `]}`,
	} {
		planPath := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(planPath, []byte(plan), 0o600); err != nil {
			t.Fatal(err)
		}
		if code, _, errs := runCLI(t, "create", planPath, "-o", book); code != 0 {
			t.Fatalf("create %s: %+v", plan, errs)
		}
		if code, out, errs := runCLI(t, "read", book, "--sheet", "sheet:Sheet1"); code != 0 || !strings.Contains(out, want) {
			t.Errorf("read --sheet after %s: exit %d %+v, stdout %s; want %s", plan, code, errs, out, want)
		}
	}
	code, out, errs := runCLI(t, "read", book, "--range", "Sheet1!A1:D5")
	if wantRange := `"hyperlinks":[{"at":"Sheet1!C3","url":"https://example.com/"}],"validations":[],"conditional_formats":[],"hidden":["Sheet1!5:5","Sheet1!D:D"]`; code != 0 || !strings.Contains(out, wantRange) {
		t.Errorf("read --range: exit %d %+v, stdout %s; want %s", code, errs, out, wantRange)
	}
	code, out, errs = runCLI(t, "read", book, "--range", "Sheet1!A1:B2")
	if wantNone := `"hyperlinks":[],"validations":[],"conditional_formats":[],"hidden":[]`; code != 0 || !strings.Contains(out, wantNone) {
		t.Errorf("read --range A1:B2: exit %d %+v, stdout %s; want %s", code, errs, out, wantNone)
	}
}
