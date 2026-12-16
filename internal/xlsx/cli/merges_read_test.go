package xlsxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestReadSheetShowsEveryMerge checks that read --sheet lists every merge
// the sheet holds, also those outside the cell-used range (contract R1:
// what create's changed listed, read shows): with no value at all, and
// with a value in A1 and merges below and to the right of it. --range
// still lists only the merges that meet the range.
func TestReadSheetShowsEveryMerge(t *testing.T) {
	dir := t.TempDir()
	for _, c := range []struct {
		plan, want string
	}{
		{`{"ops":[{"op":"cell.merge","at":"Sheet1!A1:B1"}]}`, `"merges":["Sheet1!A1:B1"]`},
		{`{"ops":[{"op":"range.set","at":"Sheet1!A1","values":[["x"]]},{"op":"cell.merge","at":"Sheet1!A1:B1"},{"op":"cell.merge","at":"Sheet1!A5:B5"},{"op":"cell.merge","at":"Sheet1!D1:E2"}]}`,
			`"merges":["Sheet1!A1:B1","Sheet1!A5:B5","Sheet1!D1:E2"]`},
	} {
		planPath, book := filepath.Join(dir, "plan.json"), filepath.Join(dir, "m.xlsx")
		if err := os.WriteFile(planPath, []byte(c.plan), 0o600); err != nil {
			t.Fatal(err)
		}
		if code, _, errs := runCLI(t, "create", planPath, "-o", book); code != 0 {
			t.Fatalf("create %s: %+v", c.plan, errs)
		}
		if code, out, errs := runCLI(t, "read", book, "--sheet", "sheet:Sheet1"); code != 0 || !strings.Contains(out, c.want) {
			t.Errorf("read --sheet after %s: exit %d %+v, stdout %s; want %s", c.plan, code, errs, out, c.want)
		}
	}
	book := filepath.Join(dir, "m.xlsx")
	if code, out, errs := runCLI(t, "read", book, "--range", "Sheet1!A1:B2"); code != 0 || !strings.Contains(out, `"merges":["Sheet1!A1:B1"]`) {
		t.Errorf("read --range: exit %d %+v, stdout %s; want only the merge in the range", code, errs, out)
	}
}
