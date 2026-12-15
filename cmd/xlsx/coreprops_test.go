package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestMalformedCoreProps (contract section 10): a workbook whose
// docProps/core.xml is not well formed, or has another root, is read
// with its sheets and a note that says what is wrong, and
// document.set_properties is unreadable_target saying it, with no
// internal error chain (apache-poi 54764-2.xlsx has such a part).
func TestMalformedCoreProps(t *testing.T) {
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	base := filepath.Join(dir, "base.xlsx")
	if code, _, errs := runCLI(t, "create", plan, "-o", base); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	for _, out := range laws.MalformedCoreProps(t, run, base, plan) {
		if !strings.Contains(out, `"Sheet1"`) {
			t.Errorf("read does not show the sheet: %s", out)
		}
	}
}
