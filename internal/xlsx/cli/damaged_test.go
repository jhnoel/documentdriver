package xlsxcli

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestDamagedMemberSave (contract sections 2 and 10): a zip member no
// operation reads is copied through when only its checksum is wrong,
// and a save that cannot copy it is invalid_document naming it, not io.
func TestDamagedMemberSave(t *testing.T) {
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	base := filepath.Join(dir, "base.xlsx")
	if code, _, errs := runCLI(t, "create", plan, "-o", base); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"U"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	laws.DamagedMemberSave(t, run, base, plan, "xl/worksheets/sheet1.xml")
}
