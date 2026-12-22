package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSharedOnOtherSheet: row.insert between the cells a shared group on
// another sheet reads writes each member as a plain formula, keeping the
// <f>'s other attributes; an insert before all of them keeps the group.
func TestSharedOnOtherSheet(t *testing.T) {
	in, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Data", Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row>`},
		{Name: "Use", Rows: `<row r="1"><c r="A1"><f t="shared" ca="1" ref="A1:A2" si="0">Data!A1</f><v>1</v></c></row>` +
			`<row r="2"><c r="A2"><f t="shared" si="0"/><v>2</v></c></row>`},
	}}.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	for at, want := range map[string][]string{
		"Data!2:2": {`<c r="A1"><f ca="1">Data!A1</f><v>1</v></c>`, `<c r="A2"><f>Data!A3</f><v>2</v></c>`},
		"Data!1:1": {`<c r="A1"><f t="shared" ca="1" ref="A1:A2" si="0">Data!A2</f><v>1</v></c>`, `<c r="A2"><f t="shared" si="0"/><v>2</v></c>`},
	} {
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(&ops.RowInsert{At: ops.AtRows(at), Position: ops.Before}), Options{Out: out}); err != nil {
			t.Fatalf("%s: %v", at, err)
		}
		data, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		parts, err := xlsxtest.Parts(data)
		if err != nil {
			t.Fatal(err)
		}
		for _, w := range want {
			if got := string(parts["xl/worksheets/sheet2.xml"]); !strings.Contains(got, w) {
				t.Errorf("%s: %s lacks %s", at, got, w)
			}
		}
	}
}
