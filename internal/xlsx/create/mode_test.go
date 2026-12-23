package create

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestOutputMode: a new workbook has mode 0644, as docx's and vsdx's new
// documents, and not the temporary file's 0600.
func TestOutputMode(t *testing.T) {
	set, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"cell.set","at":"Sheet1!A1","value":1}]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	for name, p := range map[string]*ops.Plan{"blank": nil, "empty": {}, "plan": set} {
		out := filepath.Join(t.TempDir(), "x.xlsx")
		if _, err := Run(p, Options{Out: out}); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		info, err := os.Stat(out)
		if err != nil {
			t.Fatal(err)
		}
		if got := info.Mode().Perm(); got != 0o644 {
			t.Errorf("%s: mode %o, want 644", name, got)
		}
	}
}
