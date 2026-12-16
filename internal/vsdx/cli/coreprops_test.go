package vsdxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestMalformedCoreProps (contract section 10): a drawing whose
// docProps/core.xml cannot be read (not well formed, another root, or
// related but missing) or holds a bad date is read
// with its pages and a note that says what is wrong, and
// document.set_properties is unreadable_target saying it (message in
// the agent's terms, detail what is wrong with the part), with no
// internal error chain; an op elsewhere applies and leaves the part's
// bytes alone.
func TestMalformedCoreProps(t *testing.T) {
	dir := t.TempDir()
	plan := filepath.Join(dir, "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	other := filepath.Join(dir, "other.json")
	if err := os.WriteFile(other, []byte(`{"ops":[{"op":"page.add","name":"P2"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	base := filepath.Join(dir, "base.vsdx")
	if code, _, errs := runCLI(t, "create", plan, "-o", base); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	for _, out := range laws.MalformedCoreProps(t, run, base, plan, other) {
		if !strings.Contains(out, `"Page-1"`) {
			t.Errorf("read does not show the page: %s", out)
		}
	}
}
