package xlsxcli

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestRangeFlagUsage checks that read --range takes the address grammar
// of read --range (model.ParseRef): a value outside it (a bare sheet
// name, a bad A1 part, sheet: without a name, a $ the grammar refuses,
// an unsheeted cell, name: without a name) is usage at --range, exit 2,
// with the grammar's reason as detail; a well-formed address of a sheet,
// name or table the workbook lacks stays not_found.
func TestRangeFlagUsage(t *testing.T) {
	book := bookFile(t)
	for _, value := range []string{"Budget", "Budget!ZZZ", "sheet:", "Budget!$A$1", "A1", "name:", ""} {
		code, _, errs := runCLI(t, "read", book, "--range", value)
		if code != cli.ExitUsage || len(errs) != 1 || errs[0].Code != cli.CodeUsage || errs[0].Path != "--range" || errs[0].Detail == "" {
			t.Errorf("xlsx read --range %q: exit %d, errors %+v; want usage at --range with a detail, exit 2", value, code, errs)
		}
	}
	for _, value := range []string{"Nope!A1", "name:Nope", "table:Nope", "sheet:Nope"} {
		code, _, errs := runCLI(t, "read", book, "--range", value)
		if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeNotFound || errs[0].Path != "--range" {
			t.Errorf("xlsx read --range %q: exit %d, errors %+v; want not_found at --range", value, code, errs)
		}
	}
}
