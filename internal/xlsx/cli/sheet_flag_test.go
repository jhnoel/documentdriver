package xlsxcli

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestSheetFlagUsage checks that read and find take --sheet as a sheet:Name
// address or a bare name (TestReadFindCLI): any other value (an empty
// value, sheet: without a name, a name or cell address) is usage at
// --sheet, exit 2 (contract section 2, a bad flag value), the same for
// both commands and for read --kind comments, while a well-formed sheet
// the workbook lacks stays not_found.
func TestSheetFlagUsage(t *testing.T) {
	book := bookFile(t)
	for _, value := range []string{"", " Budget", "sheet:", "name:Total", "Budget!A1", "table:T"} {
		for _, args := range [][]string{
			{"read", book, "--sheet", value},
			{"find", book, "Item", "--sheet", value},
			{"read", book, "--kind", "comments", "--sheet", value},
		} {
			code, _, errs := runCLI(t, args...)
			if code != cli.ExitUsage || len(errs) != 1 || errs[0].Code != cli.CodeUsage || errs[0].Path != "--sheet" {
				t.Errorf("xlsx %q: exit %d, errors %+v; want usage at --sheet, exit 2", args, code, errs)
			}
		}
	}
	for _, args := range [][]string{
		{"read", book, "--sheet", "sheet:Nope"},
		{"find", book, "Item", "--sheet", "sheet:Nope"},
	} {
		code, _, errs := runCLI(t, args...)
		if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeNotFound || errs[0].Path != "--sheet" {
			t.Errorf("xlsx %q: exit %d, errors %+v; want not_found at --sheet", args, code, errs)
		}
	}
}
